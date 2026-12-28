pub mod metadata;
pub mod scanner;
pub mod store;

use crate::core::config::{resolve_relative, Config};
use crate::core::events::EventHub;
use crate::core::http::{ext_with_dot, json_error, json_response, parse_json_body_bytes};
use crate::core::jobs::{JobLimiter, JobLimits};
use crate::core::range::{send_range_file, RangeOptions};
use crate::core::tool_manager::{configure_hidden_command, ToolManager};
use axum::body::Body;
use axum::http::{header, HeaderMap, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use futures_util::stream::{self, StreamExt};
use metadata::MetadataProber;
use scanner::{is_audio_ext, scan_music_root, verify_track_path};
use serde::Serialize;
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use store::{HistoryEntry, MusicStore};
use tokio::process::Command;
use tokio::sync::Mutex;
use tokio_util::io::ReaderStream;

const THUMB_EXTS: &[(&str, &str)] = &[
    (".jpg", "image/jpeg"),
    (".jpeg", "image/jpeg"),
    (".png", "image/png"),
    (".webp", "image/webp"),
];

#[derive(Debug, Clone)]
struct TrackInternal {
    id: String,
    title: String,
    artist: String,
    album: String,
    duration: f64,
    codec: String,
    ext: String,
    mime: &'static str,
    size: u64,
    mtime_ms: f64,
    source: String,
    audio_url: String,
    thumb_url: String,
    file_path: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackView {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
    pub codec: String,
    pub ext: String,
    pub mime: &'static str,
    pub size: u64,
    pub mtime_ms: f64,
    pub source: String,
    pub audio_url: String,
    pub thumb_url: String,
    pub url: String,
    pub favorite: bool,
    pub position: f64,
    pub completed: bool,
}

struct ScanState {
    tracks_by_id: HashMap<String, TrackInternal>,
    track_list: Vec<TrackInternal>,
    last_scan_at: Option<Instant>,
}

pub struct MusicModule {
    base_dir: PathBuf,
    prober: Arc<MetadataProber>,
    store: MusicStore,
    tool_manager: Arc<ToolManager>,
    job_limiter: Arc<JobLimiter>,
    event_hub: Arc<EventHub>,
    state: Mutex<ScanState>,
}

impl MusicModule {
    pub fn new(
        base_dir: &Path,
        tool_manager: Arc<ToolManager>,
        job_limiter: Arc<JobLimiter>,
        event_hub: Arc<EventHub>,
    ) -> Self {
        Self {
            base_dir: base_dir.to_path_buf(),
            prober: Arc::new(MetadataProber::new(tool_manager.clone())),
            store: MusicStore::new(base_dir),
            tool_manager,
            job_limiter,
            event_hub,
            state: Mutex::new(ScanState {
                tracks_by_id: HashMap::new(),
                track_list: Vec::new(),
                last_scan_at: None,
            }),
        }
    }

    fn resolve_folder(&self, f: &str) -> Option<PathBuf> {
        let trimmed = f.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(resolve_relative(&self.base_dir, trimmed))
        }
    }

    fn allowed_roots(&self, cfg: &Config) -> Vec<PathBuf> {
        let mut roots = Vec::new();
        for f in [&cfg.music_folder, &cfg.audio_download_folder, &cfg.download_folder] {
            if let Some(r) = self.resolve_folder(f) {
                if !roots.contains(&r) {
                    roots.push(r);
                }
            }
        }
        roots
    }

    pub async fn scan_all(&self, cfg: &Config, force: bool) -> usize {
        {
            let st = self.state.lock().await;
            if !force {
                if let Some(at) = st.last_scan_at {
                    if at.elapsed() < Duration::from_secs(8) && !st.track_list.is_empty() {
                        return st.track_list.len();
                    }
                }
            }
        }

        let include_subfolders = cfg.include_subfolders;
        let music_dir = self.resolve_folder(&cfg.music_folder);
        let audio_dl_dir = self.resolve_folder(&cfg.audio_download_folder);
        let dl_dir = self.resolve_folder(&cfg.download_folder);

        let raw = tokio::task::spawn_blocking(move || {
            let mut raw = Vec::new();
            let mut seen_ids = HashSet::new();
            let mut add_from = |folder: Option<&PathBuf>, source: &str| {
                if let Some(f) = folder {
                    for item in scan_music_root(f, source, include_subfolders) {
                        if seen_ids.insert(item.id.clone()) {
                            raw.push(item);
                        }
                    }
                }
            };
            add_from(music_dir.as_ref(), "local");
            if audio_dl_dir.is_some() && audio_dl_dir != music_dir {
                add_from(audio_dl_dir.as_ref(), "downloaded");
            }
            if dl_dir.is_some() && dl_dir != music_dir && dl_dir != audio_dl_dir {
                add_from(dl_dir.as_ref(), "downloaded");
            }
            raw
        })
        .await
        .unwrap_or_default();

        let prober = self.prober.clone();
        let cfg_clone = cfg.clone();
        let mut enriched: Vec<TrackInternal> = stream::iter(raw)
            .map(|cur| {
                let prober = prober.clone();
                let cfg_c = cfg_clone.clone();
                async move {
                    let meta = prober
                        .probe_file(&cfg_c, &cur.file_path, &cur.name, cur.mtime_ms, cur.size, &cur.ext)
                        .await;
                    if cur.ext == "webm" && cur.source == "downloaded" && meta.has_video {
                        return None;
                    }
                    if !meta.has_audio {
                        return None;
                    }
                    let codec = if meta.codec.is_empty() {
                        cur.ext.to_ascii_uppercase()
                    } else {
                        meta.codec
                    };
                    Some(TrackInternal {
                        audio_url: format!("/api/music/audio/{}", cur.id),
                        thumb_url: format!("/api/music/thumb/{}", cur.id),
                        id: cur.id,
                        title: meta.title,
                        artist: meta.artist,
                        album: meta.album,
                        duration: meta.duration,
                        codec,
                        ext: cur.ext,
                        mime: cur.mime,
                        size: cur.size,
                        mtime_ms: cur.mtime_ms,
                        source: cur.source,
                        file_path: cur.file_path,
                    })
                }
            })
            .buffer_unordered(4)
            .filter_map(|x| async move { x })
            .collect()
            .await;

        enriched.sort_by(|a, b| {
            b.mtime_ms
                .partial_cmp(&a.mtime_ms)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let map: HashMap<String, TrackInternal> =
            enriched.iter().map(|t| (t.id.clone(), t.clone())).collect();
        let count = enriched.len();

        let mut st = self.state.lock().await;
        st.tracks_by_id = map;
        st.track_list = enriched;
        st.last_scan_at = Some(Instant::now());
        count
    }

    fn serialize_track(
        t: &TrackInternal,
        fav_set: &HashSet<String>,
        history_map: &HashMap<String, HistoryEntry>,
    ) -> TrackView {
        let hist = history_map.get(&t.id);
        TrackView {
            id: t.id.clone(),
            title: t.title.clone(),
            artist: t.artist.clone(),
            album: t.album.clone(),
            duration: t.duration,
            codec: t.codec.clone(),
            ext: t.ext.clone(),
            mime: t.mime,
            size: t.size,
            mtime_ms: t.mtime_ms,
            source: t.source.clone(),
            audio_url: t.audio_url.clone(),
            thumb_url: t.thumb_url.clone(),
            url: t.audio_url.clone(),
            favorite: fav_set.contains(&t.id),
            position: hist.map(|h| h.position).unwrap_or(0.0),
            completed: hist.map(|h| h.completed).unwrap_or(false),
        }
    }

    pub async fn on_audio_download_completed(&self, cfg: &Config, file_path: &str) -> bool {
        if !file_path.is_empty() {
            let p = Path::new(file_path);
            let ext = ext_with_dot(p);
            if !is_audio_ext(&ext) {
                return false;
            }
            let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            let meta = self
                .prober
                .probe_file(cfg, p, name, 0.0, 0, ext.trim_start_matches('.'))
                .await;
            if !meta.has_audio || (ext == ".webm" && meta.has_video) {
                return false;
            }
        }
        let count = self.scan_all(cfg, true).await;
        self.event_hub.broadcast(&json!({
            "type": "music-library-changed",
            "count": count,
        }));
        true
    }

    pub async fn handle(
        &self,
        method: &Method,
        pathname: &str,
        query: &HashMap<String, String>,
        headers: &HeaderMap,
        body_bytes: &[u8],
        cfg: &Config,
    ) -> Option<Response> {
        // GET /api/music/tracks or /api/lib/music
        if *method == Method::GET && (pathname == "/api/music/tracks" || pathname == "/api/lib/music") {
            let force = query.get("refresh").map(String::as_str) == Some("1");
            self.scan_all(cfg, force).await;

            let favs = self.store.get_favorites();
            let fav_set: HashSet<String> = favs.iter().cloned().collect();
            let history_map = self.store.get_history();

            let q = query
                .get("q")
                .map(|s| s.trim().to_ascii_lowercase())
                .unwrap_or_default();
            let source = query
                .get("source")
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_else(|| "all".to_string());
            let sort = query
                .get("sort")
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_else(|| "newest".to_string());
            let limit: usize = query
                .get("limit")
                .and_then(|s| s.parse().ok())
                .unwrap_or(200)
                .clamp(1, 500);
            let cursor: usize = query.get("cursor").and_then(|s| s.parse().ok()).unwrap_or(0);

            let track_list = self.state.lock().await.track_list.clone();
            let mut items: Vec<TrackView> = track_list
                .iter()
                .map(|t| Self::serialize_track(t, &fav_set, &history_map))
                .collect();

            if source == "local" || source == "downloaded" {
                items.retain(|t| t.source == source);
            } else if source == "favorites" {
                items.retain(|t| t.favorite);
            }
            if !q.is_empty() {
                items.retain(|t| {
                    t.title.to_ascii_lowercase().contains(&q)
                        || t.artist.to_ascii_lowercase().contains(&q)
                        || t.album.to_ascii_lowercase().contains(&q)
                });
            }

            match sort.as_str() {
                "title" => items.sort_by(|a, b| a.title.to_ascii_lowercase().cmp(&b.title.to_ascii_lowercase())),
                "artist" => items.sort_by(|a, b| {
                    a.artist
                        .to_ascii_lowercase()
                        .cmp(&b.artist.to_ascii_lowercase())
                        .then_with(|| a.title.to_ascii_lowercase().cmp(&b.title.to_ascii_lowercase()))
                }),
                "duration" => items.sort_by(|a, b| {
                    b.duration
                        .partial_cmp(&a.duration)
                        .unwrap_or(std::cmp::Ordering::Equal)
                }),
                _ => items.sort_by(|a, b| {
                    b.mtime_ms
                        .partial_cmp(&a.mtime_ms)
                        .unwrap_or(std::cmp::Ordering::Equal)
                }),
            }

            let total = items.len();
            let page: Vec<TrackView> = items.into_iter().skip(cursor).take(limit).collect();
            let next_cursor: Option<usize> = if cursor + limit < total {
                Some(cursor + limit)
            } else {
                None
            };

            return Some(json_response(
                StatusCode::OK,
                &json!({
                    "tracks": page,
                    "total": total,
                    "nextCursor": next_cursor,
                    "favorites": favs,
                    "playlists": self.store.get_playlists(),
                }),
            ));
        }

        // GET /api/music/track/:id
        if *method == Method::GET {
            if let Some(id) = pathname
                .strip_prefix("/api/music/track/")
                .filter(|s| s.len() == 16 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
            {
            let mut found = self.state.lock().await.tracks_by_id.get(id).cloned();
            if found.is_none() {
                self.scan_all(cfg, false).await;
                found = self.state.lock().await.tracks_by_id.get(id).cloned();
            }
            let Some(t) = found else {
                return Some(json_error(StatusCode::NOT_FOUND, "Track not found."));
            };
            if verify_track_path(&t.file_path, &self.allowed_roots(cfg)).is_none() {
                return Some(json_error(StatusCode::NOT_FOUND, "Track unavailable."));
            }
            let fav_set: HashSet<String> = self.store.get_favorites().into_iter().collect();
            let view = Self::serialize_track(&t, &fav_set, &self.store.get_history());
            return Some(json_response(StatusCode::OK, &view));
            }
        }

        // GET/HEAD /api/music/audio/:id
        if *method == Method::GET || *method == Method::HEAD {
            if let Some(id) = pathname
                .strip_prefix("/api/music/audio/")
                .filter(|s| s.len() == 16 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
            {
            let mut found = self.state.lock().await.tracks_by_id.get(id).cloned();
            if found.is_none() {
                self.scan_all(cfg, false).await;
                found = self.state.lock().await.tracks_by_id.get(id).cloned();
            }
            let Some(t) = found else {
                return Some(json_error(StatusCode::NOT_FOUND, "Track not found."));
            };
            let Some(verified) = verify_track_path(&t.file_path, &self.allowed_roots(cfg)) else {
                return Some(json_error(StatusCode::FORBIDDEN, "Track path outside allowed music roots."));
            };

            let limits = JobLimits {
                streams: cfg.max_streams.max(1),
                downloads: cfg.max_concurrent_downloads.max(1),
                total: cfg.max_total_jobs.max(1),
            };
            if !self.job_limiter.acquire_stream(limits) {
                return Some(json_error(StatusCode::TOO_MANY_REQUESTS, "Max concurrent streams reached."));
            }
            let resp = send_range_file(
                method,
                headers,
                &verified.real_path,
                RangeOptions {
                    download: false,
                    explicit_content_type: Some(verified.mime),
                },
            )
            .await;
            self.job_limiter.release_stream();
            return Some(resp);
            }
        }

        // GET/HEAD /api/music/thumb/:id
        if *method == Method::GET || *method == Method::HEAD {
            if let Some(id) = pathname
                .strip_prefix("/api/music/thumb/")
                .filter(|s| s.len() == 16 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
            {
            let mut found_t = self.state.lock().await.tracks_by_id.get(id).cloned();
            if found_t.is_none() {
                self.scan_all(cfg, false).await;
                found_t = self.state.lock().await.tracks_by_id.get(id).cloned();
            }
            let Some(t) = found_t else {
                return Some(json_error(StatusCode::NOT_FOUND, "Track not found."));
            };
            let Some(verified) = verify_track_path(&t.file_path, &self.allowed_roots(cfg)) else {
                return Some(json_error(StatusCode::FORBIDDEN, "Track path outside allowed music roots."));
            };

            let thumb_dir = self
                .resolve_folder(&cfg.thumbnail_folder)
                .unwrap_or_else(|| self.base_dir.join("thumbnails"));
            let base_name = verified
                .real_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("");
            let track_dir = verified.real_path.parent().map(|p| p.to_path_buf());

            let find_existing = || -> Option<(PathBuf, &'static str)> {
                let mut search_dirs = vec![thumb_dir.clone()];
                if let Some(ref td) = track_dir {
                    search_dirs.push(td.clone());
                }
                for dir in search_dirs {
                    for &(ext, mime) in THUMB_EXTS {
                        let p = dir.join(format!("{}{}", base_name, ext));
                        if let Ok(st) = fs::symlink_metadata(&p) {
                            if st.is_file() && !st.file_type().is_symlink() && st.len() > 0 {
                                return Some((p, mime));
                            }
                        }
                    }
                }
                let cached = thumb_dir.join(format!("_music_{}.jpg", t.id));
                if let Ok(st) = fs::symlink_metadata(&cached) {
                    if st.is_file() && !st.file_type().is_symlink() && st.len() > 0 {
                        return Some((cached, "image/jpeg"));
                    }
                }
                None
            };

            let mut found = find_existing();
            if found.is_none() {
                if let Some(ffmpeg_bin) = self.tool_manager.get_paths(cfg).ffmpeg {
                    let _ = fs::create_dir_all(&thumb_dir);
                    let out_path = thumb_dir.join(format!("_music_{}.jpg", t.id));
                    let mut cmd = Command::new(ffmpeg_bin);
                    cmd.args(["-y", "-v", "error", "-i"])
                        .arg(&verified.real_path)
                        .args(["-an", "-vcodec", "mjpeg", "-frames:v", "1"])
                        .arg(&out_path)
                        .stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null());
                    configure_hidden_command(&mut cmd);
                    if let Ok(mut child) = cmd.spawn() {
                        let _ = tokio::time::timeout(Duration::from_secs(4), child.wait()).await;
                        let _ = child.start_kill();
                    }
                    found = find_existing();
                }
            }

            let Some((fp, mime)) = found else {
                return Some(
                    Response::builder()
                        .status(StatusCode::NOT_FOUND)
                        .header(header::CACHE_CONTROL, "private, max-age=300")
                        .body(Body::empty())
                        .unwrap_or_else(|_| StatusCode::NOT_FOUND.into_response()),
                );
            };

            let builder = Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, mime)
                .header(header::CACHE_CONTROL, "private, max-age=86400");
            if *method == Method::HEAD {
                return Some(builder.body(Body::empty()).unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()));
            }
            let Ok(file) = tokio::fs::File::open(&fp).await else {
                return Some(StatusCode::NOT_FOUND.into_response());
            };
            return Some(
                builder
                    .body(Body::from_stream(ReaderStream::with_capacity(file, 64 * 1024)))
                    .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()),
            );
            }
        }

        // Malformed/traversal audio, track, thumb IDs -> 404
        if pathname.starts_with("/api/music/audio/")
            || pathname.starts_with("/api/music/track/")
            || pathname.starts_with("/api/music/thumb/")
        {
            return Some(json_error(StatusCode::NOT_FOUND, "Invalid track identifier."));
        }

        // GET / POST /api/music/playlists
        if pathname == "/api/music/playlists" {
            if *method == Method::GET {
                return Some(json_response(
                    StatusCode::OK,
                    &json!({ "playlists": self.store.get_playlists() }),
                ));
            }
            if *method == Method::POST {
                let body = match parse_json_body_bytes(body_bytes) {
                    Ok(v) => v,
                    Err(e) => return Some(json_error(StatusCode::BAD_REQUEST, e)),
                };
                let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let track_ids: Vec<String> = body
                    .get("trackIds")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
                    .unwrap_or_default();
                match self.store.create_playlist(name, &track_ids) {
                    Ok(pl) => {
                        return Some(json_response(
                            StatusCode::CREATED,
                            &json!({ "playlist": pl, "playlists": self.store.get_playlists() }),
                        ));
                    }
                    Err(e) => return Some(json_error(StatusCode::BAD_REQUEST, e)),
                }
            }
        }

        // PATCH / DELETE /api/music/playlists/:id
        if let Some(id) = pathname
            .strip_prefix("/api/music/playlists/")
            .filter(|s| s.starts_with("pl_") && s.len() == 15 && s[3..].bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
        {
            if *method == Method::PATCH {
                let body = match parse_json_body_bytes(body_bytes) {
                    Ok(v) => v,
                    Err(e) => return Some(json_error(StatusCode::BAD_REQUEST, e)),
                };
                return match self.store.update_playlist(id, &body) {
                    Ok(pl) => Some(json_response(
                        StatusCode::OK,
                        &json!({ "playlist": pl, "playlists": self.store.get_playlists() }),
                    )),
                    Err((st, msg)) => Some(json_error(
                        StatusCode::from_u16(st).unwrap_or(StatusCode::BAD_REQUEST),
                        msg,
                    )),
                };
            }
            if *method == Method::DELETE {
                return match self.store.delete_playlist(id) {
                    Ok(()) => Some(json_response(
                        StatusCode::OK,
                        &json!({ "ok": true, "playlists": self.store.get_playlists() }),
                    )),
                    Err((st, msg)) => Some(json_error(
                        StatusCode::from_u16(st).unwrap_or(StatusCode::NOT_FOUND),
                        msg,
                    )),
                };
            }
        }

        // GET / POST /api/music/favorites
        if pathname == "/api/music/favorites" {
            if *method == Method::GET {
                return Some(json_response(
                    StatusCode::OK,
                    &json!({ "favorites": self.store.get_favorites() }),
                ));
            }
            if *method == Method::POST {
                let body = match parse_json_body_bytes(body_bytes) {
                    Ok(v) => v,
                    Err(e) => return Some(json_error(StatusCode::BAD_REQUEST, e)),
                };
                let tid = body.get("trackId").and_then(|v| v.as_str()).unwrap_or("");
                let action = body.get("action").and_then(|v| v.as_str()).unwrap_or("");
                return match self.store.set_favorite(tid, action) {
                    Ok(favs) => Some(json_response(StatusCode::OK, &json!({ "favorites": favs }))),
                    Err(e) => Some(json_error(StatusCode::BAD_REQUEST, e)),
                };
            }
        }

        // POST /api/music/history
        if *method == Method::POST && pathname == "/api/music/history" {
            let body = match parse_json_body_bytes(body_bytes) {
                Ok(v) => v,
                Err(e) => return Some(json_error(StatusCode::BAD_REQUEST, e)),
            };
            let tid = body.get("trackId").and_then(|v| v.as_str()).unwrap_or("");
            let pos = body.get("position").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let completed = body.get("completed").and_then(|v| v.as_bool()).unwrap_or(false);
            return match self.store.record_history(tid, pos, completed) {
                Ok(entry) => Some(json_response(
                    StatusCode::OK,
                    &json!({ "ok": true, "entry": entry }),
                )),
                Err(e) => Some(json_error(StatusCode::BAD_REQUEST, e)),
            };
        }

        None
    }
}
