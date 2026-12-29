use crate::core::abr::{AbrEntry, AbrManager, QUALITY_ORDER};
use crate::core::config::{atomic_replace, resolve_relative, write_private_file, Config};
use crate::core::http::{
    canonicalize_clean, ext_with_dot, is_strictly_inside, json_error, json_response, mime_for_ext,
    parse_json_body_bytes, relative_posix,
};
use crate::core::jobs::{JobLimiter, JobLimits};
use crate::core::range::{send_range_file, RangeOptions};
use crate::core::security::AccessContext;
use crate::core::tool_manager::{configure_hidden_command, ToolManager};
use axum::body::Body;
use axum::http::{header, HeaderMap, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::process::Command;
use tokio::sync::Mutex;
use tokio_util::io::ReaderStream;

static VIDEO_EXT_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\.(mp4|m4v|webm|ogv|mov|mkv|avi|wmv|flv|ts|m2ts|mpg|mpeg|3gp)$").unwrap()
});

const SCAN_TTL_MS: u64 = 5000;

fn is_valid_media_id(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn format_size(bytes: u64) -> String {
    if bytes == 0 {
        return "0 B".to_string();
    }
    let units = ["B", "KB", "MB", "GB"];
    let mut i = 0usize;
    let mut v = bytes as f64;
    while v >= 1024.0 && i < units.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i >= 2 {
        format!("{:.1} {}", v, units[i])
    } else {
        format!("{:.0} {}", v, units[i])
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoHistoryEntry {
    pub time: f64,
    pub duration: f64,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProbedInfo {
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub codec: String,
}

#[derive(Debug, Clone)]
struct VideoRecord {
    full_path: PathBuf,
    rel_path: String,
    root_dir: PathBuf,
    title: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoItem {
    pub id: String,
    pub title: String,
    pub filename: String,
    pub ext: String,
    pub size: String,
    pub size_bytes: u64,
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub progress: f64,
    pub favorite: bool,
    pub source: String,
    pub mtime_ms: f64,
    pub hue: u32,
    pub media_url: String,
    pub stream_url: String,
    pub abr_url: String,
    pub info_url: String,
    pub thumbnail_url: String,
}

struct StreamReleaseGuard {
    limiter: Arc<JobLimiter>,
    child: Option<tokio::process::Child>,
}

impl Drop for StreamReleaseGuard {
    fn drop(&mut self) {
        self.limiter.release_stream();
        if let Some(mut c) = self.child.take() {
            let _ = c.start_kill();
        }
    }
}

struct ScanCache {
    id_index: HashMap<String, VideoRecord>,
    last_scan_at: Option<Instant>,
    last_scan_result: Vec<VideoItem>,
    last_roots_key: String,
}

pub struct LibraryModule {
    base_dir: PathBuf,
    history_file: PathBuf,
    fav_file: PathBuf,
    history: StdMutex<HashMap<String, VideoHistoryEntry>>,
    favorites: StdMutex<Vec<String>>,
    info_cache: StdMutex<HashMap<String, ProbedInfo>>,
    scan_cache: Mutex<ScanCache>,
    tool_manager: Arc<ToolManager>,
    job_limiter: Arc<JobLimiter>,
    abr: Arc<AbrManager>,
}

impl LibraryModule {
    pub fn new(
        base_dir: &Path,
        tool_manager: Arc<ToolManager>,
        job_limiter: Arc<JobLimiter>,
        abr: Arc<AbrManager>,
    ) -> Self {
        let history_file = base_dir.join("library-history.json");
        let fav_file = base_dir.join("library-favorites.json");
        let history = fs::read_to_string(&history_file)
            .ok()
            .and_then(|s| serde_json::from_str::<HashMap<String, VideoHistoryEntry>>(s.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_default();
        let favorites = fs::read_to_string(&fav_file)
            .ok()
            .and_then(|s| serde_json::from_str::<Vec<String>>(s.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_default();

        Self {
            base_dir: base_dir.to_path_buf(),
            history_file,
            fav_file,
            history: StdMutex::new(history),
            favorites: StdMutex::new(favorites),
            info_cache: StdMutex::new(HashMap::new()),
            scan_cache: Mutex::new(ScanCache {
                id_index: HashMap::new(),
                last_scan_at: None,
                last_scan_result: Vec::new(),
                last_roots_key: String::new(),
            }),
            tool_manager,
            job_limiter,
            abr,
        }
    }

    fn save_json<T: Serialize>(path: &Path, val: &T) {
        if let Ok(text) = serde_json::to_string_pretty(val) {
            let tmp = path.with_extension(format!("json.{}.{}.tmp", std::process::id(), now_ms()));
            if write_private_file(&tmp, text.as_bytes()).is_ok() {
                let _ = atomic_replace(&tmp, path);
            }
        }
    }

    pub fn invalidate_scan(&self) {
        if let Ok(mut c) = self.scan_cache.try_lock() {
            c.last_scan_at = None;
        }
    }

    pub fn flush(&self) {
        let hist = self.history.lock().unwrap().clone();
        let favs = self.favorites.lock().unwrap().clone();
        Self::save_json(&self.history_file, &hist);
        Self::save_json(&self.fav_file, &favs);
    }

    fn get_roots(&self, cfg: &Config) -> (PathBuf, PathBuf) {
        let lib_raw = if cfg.library_folder.trim().is_empty() {
            "../Videos"
        } else {
            &cfg.library_folder
        };
        let lib_root = resolve_relative(&self.base_dir, lib_raw);
        let dl_root = if cfg.download_folder.trim().is_empty() {
            lib_root.clone()
        } else {
            resolve_relative(&self.base_dir, &cfg.download_folder)
        };
        (lib_root, dl_root)
    }

    fn get_thumb_root(&self, cfg: &Config) -> PathBuf {
        let raw = if cfg.thumbnail_folder.trim().is_empty() {
            "./thumbnails"
        } else {
            &cfg.thumbnail_folder
        };
        resolve_relative(&self.base_dir, raw)
    }

    fn safe_realpath_inside(root_dir: &Path, candidate: &Path) -> Option<PathBuf> {
        let real_root = canonicalize_clean(root_dir).ok()?;
        let real_file = canonicalize_clean(candidate).ok()?;
        if is_strictly_inside(&real_root, &real_file) {
            Some(real_file)
        } else {
            None
        }
    }

    pub async fn scan_all(&self, cfg: &Config, force: bool) -> Vec<VideoItem> {
        let (lib_root, dl_root) = self.get_roots(cfg);
        let roots_key = format!(
            "{}|{}|{}",
            lib_root.display(),
            dl_root.display(),
            cfg.include_subfolders
        );
        {
            let sc = self.scan_cache.lock().await;
            if !force && sc.last_roots_key == roots_key {
                if let Some(at) = sc.last_scan_at {
                    if at.elapsed() < Duration::from_millis(SCAN_TTL_MS) {
                        return sc.last_scan_result.clone();
                    }
                }
            }
        }

        let hist_map = self.history.lock().unwrap().clone();
        let fav_list = self.favorites.lock().unwrap().clone();
        let fav_set: HashSet<String> = fav_list.into_iter().collect();
        let info_map = self.info_cache.lock().unwrap().clone();
        let include_subfolders = cfg.include_subfolders;

        let (items, new_index) = tokio::task::spawn_blocking(move || {
            let mut seen_real: HashSet<String> = HashSet::new();
            let mut items: Vec<VideoItem> = Vec::new();
            let mut new_index: HashMap<String, VideoRecord> = HashMap::new();

            #[allow(clippy::too_many_arguments)]
            fn walk_dir(
                dir: &Path,
                root_dir: &Path,
                real_root: &Path,
                source_tag: &str,
                include_subfolders: bool,
                seen_real: &mut HashSet<String>,
                items: &mut Vec<VideoItem>,
                id_index: &mut HashMap<String, VideoRecord>,
                hist_map: &HashMap<String, VideoHistoryEntry>,
                fav_set: &HashSet<String>,
                info_map: &HashMap<String, ProbedInfo>,
            ) {
                let Ok(entries) = fs::read_dir(dir) else {
                    return;
                };
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.starts_with('.') {
                        continue;
                    }
                    let full = entry.path();
                    let Ok(ft) = entry.file_type() else { continue };
                    if ft.is_dir() {
                        if include_subfolders {
                            walk_dir(
                                &full,
                                root_dir,
                                real_root,
                                source_tag,
                                include_subfolders,
                                seen_real,
                                items,
                                id_index,
                                hist_map,
                                fav_set,
                                info_map,
                            );
                        }
                    } else if ft.is_file() && VIDEO_EXT_RE.is_match(&name) {
                        let Some(real) = LibraryModule::safe_realpath_inside(root_dir, &full) else {
                            continue;
                        };
                        let real_key = if cfg!(windows) {
                            real.to_string_lossy().to_ascii_lowercase()
                        } else {
                            real.to_string_lossy().to_string()
                        };
                        if !seen_real.insert(real_key) {
                            continue;
                        }
                        let Ok(st) = fs::metadata(&real) else { continue };
                        let Some(rel) = relative_posix(real_root, &real) else { continue };
                        let mut hasher = Sha1::new();
                        hasher.update(format!("{}:{}", source_tag, rel).as_bytes());
                        let id = hex::encode(hasher.finalize())[..16].to_string();
                        let title = Path::new(&name)
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or(&name)
                            .to_string();
                        id_index.insert(
                            id.clone(),
                            VideoRecord {
                                full_path: real,
                                rel_path: rel,
                                root_dir: root_dir.to_path_buf(),
                                title: title.clone(),
                            },
                        );
                        let hist = hist_map.get(&id);
                        let cached_info = info_map.get(&id);
                        let known_dur = cached_info
                            .map(|i| i.duration)
                            .filter(|&d| d > 0.0)
                            .or_else(|| hist.map(|h| h.duration).filter(|&d| d > 0.0))
                            .unwrap_or(0.0);
                        let progress = if let (Some(h), true) = (hist, known_dur > 0.0) {
                            (h.time / known_dur).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        let mtime_ms = st
                            .modified()
                            .ok()
                            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                            .map(|d| d.as_secs_f64() * 1000.0)
                            .unwrap_or(0.0);
                        let hue = u32::from_str_radix(&id[..4], 16).unwrap_or(0) % 360;
                        let ext = Path::new(&name)
                            .extension()
                            .and_then(|e| e.to_str())
                            .unwrap_or("")
                            .to_ascii_uppercase();
                        let is_fav = fav_set.contains(&id);
                        items.push(VideoItem {
                            media_url: format!("/api/lib/media/{}", id),
                            stream_url: format!("/api/lib/stream/{}", id),
                            abr_url: format!("/api/lib/abr/{}/segment", id),
                            info_url: format!("/api/lib/info/{}", id),
                            thumbnail_url: format!("/api/lib/thumbnail/{}", id),
                            id,
                            title,
                            filename: name,
                            ext,
                            size: format_size(st.len()),
                            size_bytes: st.len(),
                            duration: known_dur,
                            width: cached_info.map(|i| i.width).unwrap_or(0),
                            height: cached_info.map(|i| i.height).unwrap_or(0),
                            progress,
                            favorite: is_fav,
                            source: source_tag.to_string(),
                            mtime_ms,
                            hue,
                        });
                    }
                }
            }

            let walk_root = |root: &Path,
                             tag: &str,
                             seen_real: &mut HashSet<String>,
                             items: &mut Vec<VideoItem>,
                             new_index: &mut HashMap<String, VideoRecord>| {
                if let Ok(real_root) = canonicalize_clean(root) {
                    if real_root.is_dir() {
                        walk_dir(
                            &real_root,
                            root,
                            &real_root,
                            tag,
                            include_subfolders,
                            seen_real,
                            items,
                            new_index,
                            &hist_map,
                            &fav_set,
                            &info_map,
                        );
                    }
                }
            };

            let same_folder = lib_root
                .to_string_lossy()
                .eq_ignore_ascii_case(&dl_root.to_string_lossy());
            if same_folder {
                walk_root(&lib_root, "local", &mut seen_real, &mut items, &mut new_index);
            } else {
                walk_root(&dl_root, "downloaded", &mut seen_real, &mut items, &mut new_index);
                walk_root(&lib_root, "local", &mut seen_real, &mut items, &mut new_index);
            }

            items.sort_by(|a, b| {
                b.mtime_ms
                    .partial_cmp(&a.mtime_ms)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            (items, new_index)
        })
        .await
        .unwrap_or_else(|_| (Vec::new(), HashMap::new()));

        let mut sc = self.scan_cache.lock().await;
        sc.id_index = new_index;
        sc.last_scan_result = items.clone();
        sc.last_scan_at = Some(Instant::now());
        sc.last_roots_key = roots_key;
        items
    }

    async fn probe_file_info(&self, cfg: &Config, id: &str, full_path: &Path) -> ProbedInfo {
        if let Some(hit) = self.info_cache.lock().unwrap().get(id).cloned() {
            return hit;
        }
        let empty = ProbedInfo {
            duration: 0.0,
            width: 0,
            height: 0,
            codec: String::new(),
        };
        let Some(ffprobe) = self.tool_manager.get_paths(cfg).ffprobe else {
            return empty;
        };
        let mut cmd = Command::new(ffprobe);
        cmd.args([
            "-v",
            "error",
            "-show_entries",
            "format=duration:stream=codec_name,width,height,codec_type",
            "-of",
            "json",
        ])
        .arg(full_path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());
        configure_hidden_command(&mut cmd);

        let Ok(Ok(output)) = tokio::time::timeout(Duration::from_secs(8), cmd.output()).await else {
            return empty;
        };
        if !output.status.success() {
            return empty;
        }
        let Ok(parsed) = serde_json::from_slice::<Value>(&output.stdout) else {
            return empty;
        };
        let v_stream = parsed
            .get("streams")
            .and_then(|v| v.as_array())
            .and_then(|arr| arr.iter().find(|s| s.get("codec_type").and_then(|v| v.as_str()) == Some("video")));
        let duration = parsed
            .get("format")
            .and_then(|f| f.get("duration"))
            .and_then(|v| v.as_str().and_then(|s| s.parse::<f64>().ok()).or_else(|| v.as_f64()))
            .unwrap_or(0.0);
        let info = ProbedInfo {
            duration,
            width: v_stream.and_then(|s| s.get("width")).and_then(|v| v.as_u64()).unwrap_or(0) as u32,
            height: v_stream.and_then(|s| s.get("height")).and_then(|v| v.as_u64()).unwrap_or(0) as u32,
            codec: v_stream
                .and_then(|s| s.get("codec_name"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
        };
        self.info_cache.lock().unwrap().insert(id.to_string(), info.clone());
        info
    }

    async fn ensure_thumb(&self, cfg: &Config, id: &str, rec: &VideoRecord) -> Option<PathBuf> {
        let thumb_root = self.get_thumb_root(cfg);
        let _ = fs::create_dir_all(&thumb_root);
        let base_no_ext = if let Some(dot) = rec.rel_path.rfind('.') {
            &rec.rel_path[..dot]
        } else {
            &rec.rel_path
        };
        for ext in [".jpg", ".jpeg", ".webp", ".png"] {
            let c1 = thumb_root.join(format!("{}{}", base_no_ext, ext));
            if c1.is_file() {
                return Some(c1);
            }
            let c2 = rec.root_dir.join(format!("{}{}", base_no_ext, ext));
            if c2.is_file() {
                return Some(c2);
            }
        }
        let cached = thumb_root.join(format!("_hub_{}.jpg", id));
        if cached.is_file() {
            return Some(cached);
        }
        let ffmpeg = self.tool_manager.get_paths(cfg).ffmpeg?;
        let mut cmd = Command::new(ffmpeg);
        cmd.args(["-hide_banner", "-loglevel", "error", "-y", "-ss", "00:00:04", "-i"])
            .arg(&rec.full_path)
            .args(["-frames:v", "1", "-vf", "scale=480:-2", "-q:v", "5"])
            .arg(&cached)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        configure_hidden_command(&mut cmd);
        if let Ok(mut child) = cmd.spawn() {
            let _ = tokio::time::timeout(Duration::from_secs(10), child.wait()).await;
            let _ = child.start_kill();
        }
        if cached.is_file() {
            Some(cached)
        } else {
            None
        }
    }

    async fn lookup_record(&self, cfg: &Config, id: &str) -> Option<VideoRecord> {
        if let Some(rec) = self.scan_cache.lock().await.id_index.get(id).cloned() {
            return Some(rec);
        }
        self.scan_all(cfg, false).await;
        self.scan_cache.lock().await.id_index.get(id).cloned()
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn handle(
        &self,
        method: &Method,
        pathname: &str,
        query: &HashMap<String, String>,
        headers: &HeaderMap,
        body_bytes: &[u8],
        cfg: &Config,
        ctx: &AccessContext,
    ) -> Option<Response> {
        if *method == Method::GET && pathname == "/api/lib/videos" {
            let force = query.get("refresh").map(String::as_str) == Some("1");
            let videos = self.scan_all(cfg, force).await;
            return Some(json_response(StatusCode::OK, &videos));
        }

        if let Some(id) = pathname.strip_prefix("/api/lib/info/").filter(|s| !s.is_empty() && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))) {
            if *method == Method::GET {
                let Some(rec) = self.lookup_record(cfg, id).await else {
                    return Some(json_error(StatusCode::NOT_FOUND, "Video not found."));
                };
                let info = self.probe_file_info(cfg, id, &rec.full_path).await;
                return Some(json_response(
                    StatusCode::OK,
                    &json!({
                        "id": id,
                        "title": rec.title,
                        "duration": info.duration,
                        "width": info.width,
                        "height": info.height,
                        "codec": info.codec,
                    }),
                ));
            }
        }

        if (*method == Method::GET || *method == Method::HEAD)
            && pathname.starts_with("/api/lib/abr/")
            && pathname.ends_with("/segment")
        {
            let id = &pathname["/api/lib/abr/".len()..pathname.len() - "/segment".len()];
            if !id.is_empty() && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            let Some(rec) = self.lookup_record(cfg, id).await else {
                return Some(json_error(StatusCode::NOT_FOUND, "Video not found."));
            };
            let quality = query.get("q").map(String::as_str).unwrap_or("720");
            if !QUALITY_ORDER.contains(&quality) {
                return Some(json_error(StatusCode::BAD_REQUEST, "Invalid ABR quality."));
            }
            let seg_index: usize = match query.get("seg").map(String::as_str).unwrap_or("0").parse() {
                Ok(v) => v,
                Err(_) => return Some(json_error(StatusCode::BAD_REQUEST, "Invalid segment index.")),
            };
            let sid: String = query
                .get("sid")
                .map(String::as_str)
                .unwrap_or("default")
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                .take(32)
                .collect();
            let sid = if sid.is_empty() { "default".to_string() } else { sid };
            let need_init = query.get("init").map(String::as_str) == Some("1");

            if *method == Method::HEAD {
                return Some(
                    Response::builder()
                        .status(StatusCode::OK)
                        .header(header::CONTENT_TYPE, "video/mp4")
                        .header(header::CACHE_CONTROL, "no-store")
                        .body(Body::empty())
                        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()),
                );
            }

            let ffmpeg = self
                .tool_manager
                .get_paths(cfg)
                .ffmpeg
                .unwrap_or_else(|| "ffmpeg".to_string());
            let limits = JobLimits {
                streams: cfg.max_streams.max(1),
                downloads: cfg.max_concurrent_downloads.max(1),
                total: cfg.max_total_jobs.max(1),
            };
            let stats = self.job_limiter.stats(limits);
            let entry = AbrEntry::File {
                id: id.to_string(),
                local_path: rec.full_path.to_string_lossy().to_string(),
                title: rec.title.clone(),
            };
            let session_key = format!("lib:{}:{}:{}", ctx.peer_ip, id, sid);
            match self
                .abr
                .get_segment(
                    &session_key,
                    &entry,
                    quality,
                    seg_index,
                    need_init,
                    &ffmpeg,
                    cfg.max_streams.max(1),
                    stats.active_streams,
                )
                .await
            {
                Ok(res) => {
                    let status = if res.empty { StatusCode::NO_CONTENT } else { StatusCode::OK };
                    let mut b = Response::builder()
                        .status(status)
                        .header(header::CONTENT_TYPE, "video/mp4")
                        .header(header::CACHE_CONTROL, "no-store")
                        .header("X-ABR-Segment", res.seg_index.to_string())
                        .header("X-ABR-Quality", res.quality)
                        .header("X-ABR-Producer-Start", res.producer_start.to_string())
                        .header("X-ABR-Has-Init", if res.has_init { "1" } else { "0" })
                        .header("X-ABR-Mime", res.mime)
                        .header("X-ABR-EOF", if res.eof { "1" } else { "0" });
                    if res.empty {
                        return Some(b.body(Body::empty()).unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()));
                    }
                    b = b.header(header::CONTENT_LENGTH, res.data.len());
                    return Some(b.body(Body::from(res.data)).unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()));
                }
                Err(e) => {
                    let st = StatusCode::from_u16(e.status_code).unwrap_or(StatusCode::UNPROCESSABLE_ENTITY);
                    return Some(json_error(st, e.message));
                }
            }
            }
        }

        if (*method == Method::GET || *method == Method::HEAD) && pathname.starts_with("/api/lib/media/") {
            let id = &pathname["/api/lib/media/".len()..];
            if !id.is_empty() && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            let Some(rec) = self.lookup_record(cfg, id).await else {
                return Some(json_error(StatusCode::NOT_FOUND, "Video not found."));
            };
            return Some(
                send_range_file(
                    method,
                    headers,
                    &rec.full_path,
                    RangeOptions {
                        download: false,
                        explicit_content_type: None,
                    },
                )
                .await,
            );
            }
        }

        if *method == Method::GET && pathname.starts_with("/api/lib/stream/") {
            let id = &pathname["/api/lib/stream/".len()..];
            if !id.is_empty() && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            let Some(rec) = self.lookup_record(cfg, id).await else {
                return Some(json_error(StatusCode::NOT_FOUND, "Video not found."));
            };
            let Some(ffmpeg) = self.tool_manager.get_paths(cfg).ffmpeg else {
                return Some(json_error(StatusCode::SERVICE_UNAVAILABLE, "FFmpeg not available."));
            };
            let limits = JobLimits {
                streams: cfg.max_streams.max(1),
                downloads: cfg.max_concurrent_downloads.max(1),
                total: cfg.max_total_jobs.max(1),
            };
            if !self.job_limiter.acquire_stream(limits) {
                return Some(json_error(StatusCode::TOO_MANY_REQUESTS, "Max concurrent streams reached."));
            }

            let q_param = query
                .get("q")
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_else(|| "720".to_string());
            let is_original = q_param == "original";
            let q: u32 = q_param.parse::<u32>().unwrap_or(720).clamp(360, 1080);
            let t: f64 = query
                .get("t")
                .and_then(|s| s.parse::<f64>().ok())
                .filter(|&v| v.is_finite() && v > 0.0)
                .unwrap_or(0.0);
            let ahead = cfg.buffer_ahead_sec.clamp(2, 60);

            let mut args: Vec<String> = vec![
                "-hide_banner".into(),
                "-loglevel".into(), "error".into(),
                "-readrate".into(), "1".into(),
                "-readrate_initial_burst".into(), ahead.to_string(),
            ];
            if t > 0.0 {
                args.push("-ss".into());
                args.push(t.to_string());
            }
            args.push("-i".into());
            args.push(rec.full_path.to_string_lossy().to_string());
            if is_original {
                args.extend([
                    "-c:v".into(), "libx264".into(), "-preset".into(), "veryfast".into(),
                    "-tune".into(), "zerolatency".into(), "-crf".into(), "20".into(),
                    "-pix_fmt".into(), "yuv420p".into(),
                ]);
            } else {
                args.extend([
                    "-vf".into(), format!("scale=-2:'min({},ih)'", q),
                    "-c:v".into(), "libx264".into(), "-preset".into(), "veryfast".into(),
                    "-tune".into(), "zerolatency".into(), "-crf".into(), "23".into(),
                    "-pix_fmt".into(), "yuv420p".into(),
                ]);
            }
            args.extend([
                "-c:a".into(), "aac".into(), "-b:a".into(), "128k".into(), "-ac".into(), "2".into(),
                "-movflags".into(), "frag_keyframe+empty_moov+default_base_moof".into(),
                "-f".into(), "mp4".into(), "pipe:1".into(),
            ]);

            let mut cmd = Command::new(ffmpeg);
            cmd.args(&args)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null());
            configure_hidden_command(&mut cmd);

            let Ok(mut child) = cmd.spawn() else {
                self.job_limiter.release_stream();
                return Some(json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to spawn FFmpeg."));
            };
            let Some(stdout) = child.stdout.take() else {
                self.job_limiter.release_stream();
                let _ = child.start_kill();
                return Some(json_error(StatusCode::INTERNAL_SERVER_ERROR, "FFmpeg stdout unavailable."));
            };
            let guard = Arc::new(StdMutex::new(Some(StreamReleaseGuard {
                limiter: self.job_limiter.clone(),
                child: Some(child),
            })));
            let reader = ReaderStream::new(stdout);
            let stream = futures_util::stream::unfold((reader, guard), |(mut r, g)| async move {
                use futures_util::StreamExt;
                match r.next().await {
                    Some(item) => Some((item, (r, g))),
                    None => {
                        let _ = g.lock().unwrap().take();
                        None
                    }
                }
            });
            return Some(
                Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, "video/mp4")
                    .header(header::CACHE_CONTROL, "no-store")
                    .body(Body::from_stream(stream))
                    .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()),
            );
            }
        }

        if *method == Method::GET && pathname.starts_with("/api/lib/thumbnail/") {
            let id = &pathname["/api/lib/thumbnail/".len()..];
            if !id.is_empty() && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            let Some(rec) = self.lookup_record(cfg, id).await else {
                return Some(StatusCode::NOT_FOUND.into_response());
            };
            let Some(tp) = self.ensure_thumb(cfg, id, &rec).await else {
                return Some(StatusCode::NOT_FOUND.into_response());
            };
            let ext = ext_with_dot(&tp);
            let mime = mime_for_ext(&ext);
            let Ok(bytes) = tokio::fs::read(&tp).await else {
                return Some(StatusCode::NOT_FOUND.into_response());
            };
            return Some(
                Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, mime)
                    .header(header::CACHE_CONTROL, "public, max-age=86400")
                    .body(Body::from(bytes))
                    .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()),
            );
            }
        }

        if pathname == "/api/lib/history" {
            if *method == Method::GET {
                let hist = self.history.lock().unwrap().clone();
                return Some(json_response(StatusCode::OK, &hist));
            }
            if *method == Method::POST {
                let body = match parse_json_body_bytes(body_bytes) {
                    Ok(v) => v,
                    Err(e) => return Some(json_error(StatusCode::BAD_REQUEST, e)),
                };
                let id = body.get("id").and_then(|v| v.as_str()).unwrap_or("");
                if !is_valid_media_id(id) {
                    return Some(json_error(StatusCode::BAD_REQUEST, "Missing or invalid id."));
                }
                let entry = VideoHistoryEntry {
                    time: body.get("time").and_then(|v| v.as_f64()).unwrap_or(0.0),
                    duration: body.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0),
                    updated_at: now_ms(),
                };
                let snap = {
                    let mut h = self.history.lock().unwrap();
                    h.insert(id.to_string(), entry);
                    h.clone()
                };
                Self::save_json(&self.history_file, &snap);
                return Some(json_response(StatusCode::OK, &json!({ "ok": true })));
            }
        }

        if pathname == "/api/lib/favorites" {
            if *method == Method::GET {
                let favs = self.favorites.lock().unwrap().clone();
                return Some(json_response(StatusCode::OK, &favs));
            }
            if *method == Method::POST {
                let body = match parse_json_body_bytes(body_bytes) {
                    Ok(v) => v,
                    Err(e) => return Some(json_error(StatusCode::BAD_REQUEST, e)),
                };
                let id = body.get("id").and_then(|v| v.as_str()).unwrap_or("");
                if !is_valid_media_id(id) {
                    return Some(json_error(StatusCode::BAD_REQUEST, "Missing or invalid id."));
                }
                let next = {
                    let mut f = self.favorites.lock().unwrap();
                    if f.iter().any(|x| x == id) {
                        f.retain(|x| x != id);
                    } else {
                        f.push(id.to_string());
                    }
                    f.clone()
                };
                Self::save_json(&self.fav_file, &next);
                return Some(json_response(StatusCode::OK, &json!({ "favorites": next })));
            }
        }

        if *method == Method::POST && pathname == "/api/lib/folders/open" {
            if !ctx.local {
                return Some(json_error(StatusCode::FORBIDDEN, "Localhost only."));
            }
            let (lib_root, _) = self.get_roots(cfg);
            #[cfg(windows)]
            {
                let _ = std::process::Command::new("explorer.exe")
                    .arg(&lib_root)
                    .spawn();
            }
            return Some(json_response(
                StatusCode::OK,
                &json!({ "ok": true, "folder": lib_root.to_string_lossy() }),
            ));
        }

        None
    }
}
