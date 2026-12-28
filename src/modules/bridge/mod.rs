pub mod recent_store;
pub mod remote_stream;

use crate::core::abr::{AbrEntry, AbrManager, QUALITY_ORDER};
use crate::core::config::Config;
use crate::core::events::EventHub;
use crate::core::http::{json_error, json_response, parse_json_body_bytes};
use crate::core::jobs::{JobLimiter, JobLimits};
use crate::core::net::{assert_safe_url, open_pinned_http_stream};
use crate::core::security::{AccessContext, RateLimiter};
use crate::core::tool_manager::{configure_hidden_command, resolve_js_runtime, resolve_ytdlp_cookie_args, ToolManager};
use axum::body::Body;
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use bytes::Bytes;
use futures_util::TryStreamExt;
use once_cell::sync::Lazy;
use rand::Rng;
use recent_store::RecentStreamStore;
use regex::Regex;
use remote_stream::{
    build_ffmpeg_headers, resolve_remote_media, select_remote_audio, select_remote_streams,
    ResolvedRemote, SelectedStreams,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::AsyncReadExt;
use tokio::process::Command;
use tokio_util::io::ReaderStream;

static ABR_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^/api/bridge/abr/([a-f0-9]+)/segment$").unwrap());
static MEDIA_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^/api/bridge/media/([a-f0-9]+)$").unwrap());
static STREAM_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^/api/bridge/stream/([a-f0-9]+)$").unwrap());

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Clone)]
struct BridgeSession {
    id: String,
    resolved: ResolvedRemote,
    picked: Option<SelectedStreams>,
    direct_target: String,
    direct_headers: HashMap<String, String>,
    audio_only: bool,
    created_at: u64,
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

pub struct BridgeModule {
    base_dir: PathBuf,
    sessions: Mutex<HashMap<String, BridgeSession>>,
    recent_store: RecentStreamStore,
    tool_manager: Arc<ToolManager>,
    job_limiter: Arc<JobLimiter>,
    rate_limit: Arc<RateLimiter>,
    event_hub: Arc<EventHub>,
    abr: Arc<AbrManager>,
}

impl BridgeModule {
    pub fn new(
        base_dir: &Path,
        tool_manager: Arc<ToolManager>,
        job_limiter: Arc<JobLimiter>,
        rate_limit: Arc<RateLimiter>,
        event_hub: Arc<EventHub>,
        abr: Arc<AbrManager>,
    ) -> Self {
        Self {
            base_dir: base_dir.to_path_buf(),
            sessions: Mutex::new(HashMap::new()),
            recent_store: RecentStreamStore::new(Some(base_dir)),
            tool_manager,
            job_limiter,
            rate_limit,
            event_hub,
            abr,
        }
    }

    fn broadcast_recent(&self, cfg: &Config) {
        if cfg.mode != "public" {
            self.event_hub.broadcast(&json!({
                "type": "recent-streams-changed",
                "recent": self.recent_store.get_all(),
            }));
        }
    }

    fn save_session(
        &self,
        resolved: ResolvedRemote,
        picked: Option<SelectedStreams>,
        direct_target: String,
        direct_headers: HashMap<String, String>,
        audio_only: bool,
    ) -> String {
        let mut rng = rand::rngs::OsRng;
        let mut bytes = [0u8; 10];
        rng.fill(&mut bytes);
        let id = hex::encode(bytes);
        let now = now_ms();
        let cutoff = now.saturating_sub(4 * 3600 * 1000);
        let mut sessions = self.sessions.lock().unwrap();
        sessions.insert(
            id.clone(),
            BridgeSession {
                id: id.clone(),
                resolved,
                picked,
                direct_target,
                direct_headers,
                audio_only,
                created_at: now,
            },
        );
        sessions.retain(|_, v| v.created_at >= cutoff);
        id
    }

    fn job_limits(cfg: &Config) -> JobLimits {
        JobLimits {
            streams: cfg.max_streams.max(1),
            downloads: cfg.max_concurrent_downloads.max(1),
            total: cfg.max_total_jobs.max(1),
        }
    }

    async fn stream_ffmpeg(
        &self,
        cfg: &Config,
        video_url: &str,
        audio_url: Option<&str>,
        quality: &str,
        start_sec: u64,
        is_hls: bool,
        is_live: bool,
        headers: &HashMap<String, String>,
        vcodec: &str,
    ) -> Response {
        let tools = self.tool_manager.get_paths(cfg);
        let Some(ffmpeg) = tools.ffmpeg else {
            return json_error(StatusCode::SERVICE_UNAVAILABLE, "FFmpeg not available.");
        };
        if !self.job_limiter.acquire_stream(Self::job_limits(cfg)) {
            return json_error(StatusCode::TOO_MANY_REQUESTS, "Max concurrent streams reached.");
        }

        let hb = build_ffmpeg_headers(headers);
        let ahead = cfg.buffer_ahead_sec.clamp(2, 60);
        let mut args: Vec<String> = vec![
            "-hide_banner".into(), "-loglevel".into(), "error".into(),
            "-probesize".into(), "1000000".into(), "-analyzeduration".into(), "1500000".into(),
        ];

        let add_input = |url: &str| -> Vec<String> {
            let mut part = vec!["-protocol_whitelist".into(), "http,https,tcp,tls,crypto".into()];
            if !hb.is_empty() {
                part.push("-headers".into());
                part.push(hb.clone());
            }
            if !is_hls {
                part.extend([
                    "-reconnect".into(), "1".into(),
                    "-reconnect_streamed".into(), "1".into(),
                    "-reconnect_on_network_error".into(), "1".into(),
                    "-reconnect_delay_max".into(), "5".into(),
                ]);
            }
            if !is_live {
                part.extend([
                    "-readrate".into(), "1".into(),
                    "-readrate_initial_burst".into(), ahead.to_string(),
                ]);
            }
            if start_sec > 0 && !is_live {
                part.push("-ss".into());
                part.push(start_sec.to_string());
            }
            part.push("-i".into());
            part.push(url.to_string());
            part
        };

        args.extend(add_input(video_url));
        if let Some(au) = audio_url.filter(|u| *u != video_url) {
            args.extend(add_input(au));
            args.extend(["-map".into(), "0:v:0".into(), "-map".into(), "1:a:0?".into()]);
        } else {
            args.extend(["-map".into(), "0:v:0".into(), "-map".into(), "0:a:0?".into()]);
        }
        args.push("-sn".into());

        if quality == "original" {
            let vc_low = vcodec.to_ascii_lowercase();
            if vc_low.starts_with("avc1") || vc_low.starts_with("h264") {
                args.extend(["-c:v".into(), "copy".into()]);
            } else {
                args.extend([
                    "-c:v".into(), "libx264".into(), "-preset".into(), "veryfast".into(),
                    "-tune".into(), "zerolatency".into(), "-g".into(), "48".into(),
                    "-keyint_min".into(), "48".into(), "-crf".into(), "22".into(),
                    "-pix_fmt".into(), "yuv420p".into(),
                ]);
            }
            args.extend(["-c:a".into(), "aac".into(), "-b:a".into(), "160k".into(), "-ac".into(), "2".into()]);
        } else {
            let height = match quality {
                "1080" => 1080,
                "480" => 480,
                "360" => 360,
                _ => 720,
            };
            args.extend([
                "-vf".into(), format!("scale=-2:'min({},ih)'", height),
                "-c:v".into(), "libx264".into(), "-preset".into(), "veryfast".into(),
                "-tune".into(), "zerolatency".into(), "-g".into(), "48".into(),
                "-keyint_min".into(), "48".into(), "-crf".into(), "23".into(),
                "-pix_fmt".into(), "yuv420p".into(),
                "-c:a".into(), "aac".into(), "-b:a".into(), "128k".into(), "-ac".into(), "2".into(),
            ]);
        }
        args.extend([
            "-movflags".into(), "frag_keyframe+empty_moov+default_base_moof".into(),
            "-f".into(), "mp4".into(), "pipe:1".into(),
        ]);

        self.spawn_ffmpeg_response(&ffmpeg, &args, "video/mp4").await
    }

    async fn stream_audio_ffmpeg(
        &self,
        cfg: &Config,
        audio_url: &str,
        start_sec: u64,
        is_hls: bool,
        is_live: bool,
        headers: &HashMap<String, String>,
    ) -> Response {
        let tools = self.tool_manager.get_paths(cfg);
        let Some(ffmpeg) = tools.ffmpeg else {
            return json_error(StatusCode::SERVICE_UNAVAILABLE, "FFmpeg not available.");
        };
        if !self.job_limiter.acquire_stream(Self::job_limits(cfg)) {
            return json_error(StatusCode::TOO_MANY_REQUESTS, "Max concurrent streams reached.");
        }

        let hb = build_ffmpeg_headers(headers);
        let mut args: Vec<String> = vec![
            "-hide_banner".into(), "-loglevel".into(), "error".into(),
            "-protocol_whitelist".into(), "http,https,tcp,tls,crypto".into(),
        ];
        if !hb.is_empty() {
            args.push("-headers".into());
            args.push(hb);
        }
        if !is_hls {
            args.extend([
                "-reconnect".into(), "1".into(),
                "-reconnect_streamed".into(), "1".into(),
                "-reconnect_on_network_error".into(), "1".into(),
                "-reconnect_delay_max".into(), "5".into(),
            ]);
        }
        if start_sec > 0 && !is_live {
            args.push("-ss".into());
            args.push(start_sec.to_string());
        }
        args.extend([
            "-i".into(), audio_url.to_string(),
            "-vn".into(), "-sn".into(),
            "-c:a".into(), "libmp3lame".into(), "-b:a".into(), "192k".into(),
            "-ac".into(), "2".into(), "-f".into(), "mp3".into(), "pipe:1".into(),
        ]);

        self.spawn_ffmpeg_response(&ffmpeg, &args, "audio/mpeg").await
    }

    async fn spawn_ffmpeg_response(&self, ffmpeg: &str, args: &[String], content_type: &'static str) -> Response {
        let mut cmd = Command::new(ffmpeg);
        cmd.args(args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        configure_hidden_command(&mut cmd);

        let Ok(mut child) = cmd.spawn() else {
            self.job_limiter.release_stream();
            return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to spawn FFmpeg.");
        };
        let Some(mut stdout) = child.stdout.take() else {
            self.job_limiter.release_stream();
            let _ = child.start_kill();
            return json_error(StatusCode::INTERNAL_SERVER_ERROR, "FFmpeg stdout unavailable.");
        };

        let stderr_buf: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));
        let stderr_task = child.stderr.take().map(|mut stderr| {
            let buf_ref = stderr_buf.clone();
            tokio::spawn(async move {
                let mut chunk = [0u8; 1024];
                while let Ok(n) = stderr.read(&mut chunk).await {
                    if n == 0 {
                        break;
                    }
                    let text = String::from_utf8_lossy(&chunk[..n]);
                    if let Ok(mut guard) = buf_ref.lock() {
                        if guard.len() < 4096 {
                            let rem = 4096 - guard.len();
                            guard.push_str(&text.chars().take(rem).collect::<String>());
                        }
                    }
                }
            })
        });

        // Probe the first output chunk before returning 200 OK so an immediate upstream 403/error
        // returns a real HTTP 502 instead of leaving the player stuck on "Buffering stream...".
        let mut first_buf = vec![0u8; 16 * 1024];
        let first_read = tokio::time::timeout(Duration::from_secs(15), stdout.read(&mut first_buf)).await;
        let first_bytes = match first_read {
            Ok(Ok(n)) if n > 0 => {
                first_buf.truncate(n);
                Bytes::from(first_buf)
            }
            Ok(Ok(_)) => {
                let _ = child.wait().await;
                if let Some(t) = stderr_task {
                    let _ = tokio::time::timeout(Duration::from_millis(500), t).await;
                }
                self.job_limiter.release_stream();
                let err_txt = stderr_buf.lock().ok().map(|s| s.trim().to_string()).unwrap_or_default();
                let detail = err_txt.lines().last().unwrap_or("Upstream stream returned no data.").trim();
                eprintln!("[ffmpeg] stream failed (0 bytes): {}", detail);
                return json_error(
                    StatusCode::BAD_GATEWAY,
                    format!("Stream failed to start: {}", detail),
                );
            }
            Ok(Err(e)) => {
                let _ = child.start_kill();
                let _ = child.wait().await;
                self.job_limiter.release_stream();
                eprintln!("[ffmpeg] stdout read error: {}", e);
                return json_error(StatusCode::BAD_GATEWAY, format!("Stream read failed: {}", e));
            }
            Err(_) => {
                let _ = child.start_kill();
                let _ = child.wait().await;
                self.job_limiter.release_stream();
                let err_txt = stderr_buf.lock().ok().map(|s| s.trim().to_string()).unwrap_or_default();
                let detail = err_txt.lines().last().unwrap_or("Timed out waiting for stream data.").trim();
                eprintln!("[ffmpeg] stream start timeout: {}", detail);
                return json_error(
                    StatusCode::GATEWAY_TIMEOUT,
                    format!("Stream timed out starting: {}", detail),
                );
            }
        };

        let guard = Arc::new(Mutex::new(Some(StreamReleaseGuard {
            limiter: self.job_limiter.clone(),
            child: Some(child),
        })));
        let reader = ReaderStream::with_capacity(stdout, 32 * 1024);
        let err_ref = stderr_buf.clone();
        let stream = futures_util::stream::unfold(
            (Some(first_bytes), reader, guard, err_ref),
            |(mut first, mut r, g, err_buf)| async move {
                use futures_util::StreamExt;
                if let Some(b) = first.take() {
                    return Some((Ok::<Bytes, std::io::Error>(b), (None, r, g, err_buf)));
                }
                match r.next().await {
                    Some(item) => Some((item, (None, r, g, err_buf))),
                    None => {
                        let _ = g.lock().unwrap().take();
                        if let Ok(s) = err_buf.lock() {
                            let trimmed = s.trim();
                            if !trimmed.is_empty() {
                                if let Some(last) = trimmed.lines().last() {
                                    eprintln!("[ffmpeg] {}", last);
                                }
                            }
                        }
                        None
                    }
                }
            },
        );

        Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, content_type)
            .header(header::CACHE_CONTROL, "no-store")
            .body(Body::from_stream(stream))
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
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
        // /api/bridge/recent
        if pathname == "/api/bridge/recent" {
            if cfg.mode == "public" {
                return Some(json_error(StatusCode::FORBIDDEN, "Disabled in public mode."));
            }
            if *method == Method::GET {
                return Some(json_response(StatusCode::OK, &self.recent_store.get_all()));
            }
            if *method == Method::POST {
                let body = match parse_json_body_bytes(body_bytes) {
                    Ok(v) => v,
                    Err(e) => return Some(json_error(StatusCode::BAD_REQUEST, e)),
                };
                let kind = if body.get("kind").and_then(|v| v.as_str()) == Some("audio") {
                    "audio"
                } else {
                    "video"
                };
                let items: Vec<Value> = if let Some(arr) = body.get("items").and_then(|v| v.as_array()) {
                    arr.clone()
                } else if let Some(item) = body.get("item") {
                    vec![item.clone()]
                } else {
                    Vec::new()
                };
                let snap = self.recent_store.merge(kind, &items);
                self.broadcast_recent(cfg);
                return Some(json_response(
                    StatusCode::OK,
                    &json!({ "ok": true, "video": snap.video, "audio": snap.audio }),
                ));
            }
            if *method == Method::DELETE {
                let q_kind = query.get("kind").map(String::as_str).unwrap_or("");
                let body_kind = parse_json_body_bytes(body_bytes)
                    .ok()
                    .and_then(|b| b.get("kind").and_then(|v| v.as_str()).map(|s| s.to_string()))
                    .unwrap_or_default();
                let kind = if matches!(q_kind, "video" | "audio" | "all") {
                    q_kind
                } else if matches!(body_kind.as_str(), "video" | "audio" | "all") {
                    body_kind.as_str()
                } else {
                    "all"
                };
                let snap = self.recent_store.clear(kind);
                self.broadcast_recent(cfg);
                return Some(json_response(
                    StatusCode::OK,
                    &json!({ "ok": true, "video": snap.video, "audio": snap.audio }),
                ));
            }
            return Some(json_error(StatusCode::METHOD_NOT_ALLOWED, "Method not allowed."));
        }

        // POST /api/bridge/resolve
        if *method == Method::POST && pathname == "/api/bridge/resolve" {
            if !self.rate_limit.check(&format!("resolve:{}", ctx.peer_ip)) {
                return Some(json_error(StatusCode::TOO_MANY_REQUESTS, "Rate limit exceeded. Try again shortly."));
            }
            let body = match parse_json_body_bytes(body_bytes) {
                Ok(v) => v,
                Err(e) => return Some(json_error(StatusCode::BAD_REQUEST, e)),
            };
            let raw_url = body.get("url").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            let audio_only = body.get("audioOnly").and_then(|v| v.as_bool()).unwrap_or(false);
            let validated = match assert_safe_url(&raw_url).await {
                Ok(v) => v,
                Err(e) => return Some(json_error(StatusCode::BAD_REQUEST, e)),
            };

            let tools = self.tool_manager.get_paths(cfg);
            let js_rt = resolve_js_runtime(cfg, &self.base_dir);
            let cookie_args = resolve_ytdlp_cookie_args(cfg, &self.base_dir);
            let resolved = match resolve_remote_media(
                &raw_url,
                tools.ytdlp.as_deref(),
                js_rt.as_deref(),
                &cookie_args,
                HashMap::new(),
                0,
            )
            .await
            {
                Ok(r) => r,
                Err(e) => return Some(json_error(StatusCode::BAD_REQUEST, e)),
            };

            let mut picked = None;
            let mut picked_audio = None;
            let mut direct_target = if !resolved.direct_url.is_empty() {
                resolved.direct_url.clone()
            } else {
                String::new()
            };
            let mut direct_headers = resolved.headers.clone();
            if resolved.mode == "extractor" {
                if audio_only {
                    match select_remote_audio(&resolved) {
                        Some(a) => {
                            direct_target = a.audio_url.clone();
                            if !a.headers.is_empty() {
                                direct_headers = a.headers.clone();
                            }
                            picked_audio = Some(a);
                        }
                        None => return Some(json_error(StatusCode::BAD_REQUEST, "No playable audio stream was found at this URL.")),
                    }
                    if let Ok(p) = select_remote_streams(&resolved, "720") {
                        picked = Some(p);
                    }
                } else {
                    match select_remote_streams(&resolved, "720") {
                        Ok(p) => {
                            if !p.video_url.is_empty() {
                                direct_target = p.video_url.clone();
                            }
                            if !p.headers.is_empty() {
                                direct_headers = p.headers.clone();
                            }
                            picked = Some(p);
                        }
                        Err(e) => return Some(json_error(StatusCode::BAD_REQUEST, e)),
                    }
                }
            }
            if direct_target.is_empty() {
                return Some(json_error(StatusCode::BAD_REQUEST, "No playable stream was found at this URL."));
            }
            if let Err(e) = assert_safe_url(&direct_target).await {
                return Some(json_error(StatusCode::BAD_REQUEST, e));
            }
            if let Some(ref p) = picked {
                if let Some(ref au) = p.audio_url {
                    if let Err(e) = assert_safe_url(au).await {
                        return Some(json_error(StatusCode::BAD_REQUEST, e));
                    }
                }
            }

            let is_direct_audio = audio_only
                && (resolved.mode == "direct"
                    || picked_audio
                        .as_ref()
                        .map(|a| {
                            !a.is_hls
                                && matches!(
                                    a.ext.to_ascii_lowercase().as_str(),
                                    "mp3" | "m4a" | "aac" | "ogg" | "opus" | "wav" | "flac" | "webm"
                                )
                        })
                        .unwrap_or(false));
            let is_direct_playable = if audio_only {
                is_direct_audio
            } else {
                resolved.mode == "direct"
                    || picked
                        .as_ref()
                        .map(|p| p.audio_url.is_none() && !p.is_hls && (p.ext == "mp4" || p.ext == "webm"))
                        .unwrap_or(false)
            };

            let final_title = if !resolved.title.is_empty() {
                resolved.title.clone()
            } else if !resolved.host.is_empty() {
                resolved.host.clone()
            } else if audio_only {
                "Online audio stream".to_string()
            } else {
                "Online stream".to_string()
            };
            let final_artist = if !resolved.uploader.is_empty() {
                resolved.uploader.clone()
            } else if !resolved.host.is_empty() {
                resolved.host.clone()
            } else {
                "Online stream".to_string()
            };

            let resp_thumbnail = resolved.thumbnail.clone();
            let resp_mode = resolved.mode.clone();
            let resp_is_live = resolved.is_live;
            let resp_width = resolved.width;
            let resp_height = resolved.height;
            let resp_duration = resolved.duration;
            let resp_codec = if !resolved.codec.is_empty() {
                resolved.codec.clone()
            } else if audio_only {
                "AUDIO".to_string()
            } else if is_direct_playable {
                "MP4".to_string()
            } else {
                "FFmpeg".to_string()
            };

            let id = self.save_session(resolved, picked, direct_target, direct_headers, audio_only);

            if cfg.mode != "public" {
                self.recent_store.add(
                    if audio_only { "audio" } else { "video" },
                    json!({
                        "url": raw_url,
                        "title": final_title,
                        "artist": if audio_only { final_artist.as_str() } else { "" },
                        "thumbnail": resp_thumbnail,
                        "host": validated.parsed.host_str().unwrap_or(""),
                        "duration": resp_duration,
                    }),
                );
                self.broadcast_recent(cfg);
            }

            let stream_url = if audio_only {
                if is_direct_audio {
                    format!("/api/bridge/media/{}", id)
                } else {
                    format!("/api/bridge/stream/{}?audio=1", id)
                }
            } else if is_direct_playable {
                format!("/api/bridge/media/{}", id)
            } else {
                format!("/api/bridge/stream/{}?q=720", id)
            };
            let compat_url = if audio_only {
                format!("/api/bridge/stream/{}?audio=1", id)
            } else {
                format!("/api/bridge/stream/{}?q=720", id)
            };

            return Some(json_response(
                StatusCode::OK,
                &json!({
                    "id": id,
                    "title": final_title,
                    "artist": final_artist,
                    "thumbnail": resp_thumbnail,
                    "mode": resp_mode,
                    "audioOnly": audio_only,
                    "directPlayable": is_direct_playable,
                    "isLive": resp_is_live,
                    "width": resp_width,
                    "height": resp_height,
                    "duration": resp_duration,
                    "codec": resp_codec,
                    "streamUrl": stream_url,
                    "compatUrl": compat_url,
                }),
            ));
        }

        // GET/HEAD /api/bridge/abr/:id/segment
        if (*method == Method::GET || *method == Method::HEAD) && ABR_RE.is_match(pathname) {
            let id = &ABR_RE.captures(pathname).unwrap()[1];
            let sess = match self.sessions.lock().unwrap().get(id).cloned() {
                Some(s) => s,
                None => return Some(json_error(StatusCode::NOT_FOUND, "Stream session expired.")),
            };
            if sess.resolved.is_live {
                return Some(json_error(StatusCode::BAD_REQUEST, "Live streams do not use segmented ABR."));
            }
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

            let tools = self.tool_manager.get_paths(cfg);
            let ffmpeg = tools.ffmpeg.unwrap_or_else(|| "ffmpeg".to_string());
            let stats = self.job_limiter.stats(Self::job_limits(cfg));
            let entry = AbrEntry::Remote {
                id: sess.id.clone(),
                resolved: sess.resolved.clone(),
            };
            let session_key = format!("bridge:{}:{}:{}", ctx.peer_ip, sess.id, sid);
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

        // GET/HEAD /api/bridge/media/:id
        if (*method == Method::GET || *method == Method::HEAD) && MEDIA_RE.is_match(pathname) {
            let id = &MEDIA_RE.captures(pathname).unwrap()[1];
            let sess = match self.sessions.lock().unwrap().get(id).cloned() {
                Some(s) => s,
                None => return Some(json_error(StatusCode::NOT_FOUND, "Stream session expired.")),
            };
            let mut extra: Vec<(String, String)> = if !sess.direct_headers.is_empty() {
                sess.direct_headers.into_iter().collect()
            } else {
                sess.picked
                    .as_ref()
                    .map(|p| p.headers.clone())
                    .unwrap_or_else(|| sess.resolved.headers.clone())
                    .into_iter()
                    .collect()
            };
            if let Some(r) = headers.get(header::RANGE).and_then(|v| v.to_str().ok()) {
                extra.push(("Range".to_string(), r.to_string()));
            }
            let upstream_method = if *method == Method::HEAD {
                reqwest::Method::HEAD
            } else {
                reqwest::Method::GET
            };
            let upstream = match open_pinned_http_stream(&sess.direct_target, upstream_method, &extra, 6, 15000).await {
                Ok(u) => u,
                Err(e) => return Some(json_error(StatusCode::BAD_GATEWAY, e)),
            };
            let status = StatusCode::from_u16(upstream.response.status().as_u16()).unwrap_or(StatusCode::OK);
            let ct = upstream
                .response
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("video/mp4")
                .to_string();
            let ar = upstream
                .response
                .headers()
                .get(reqwest::header::ACCEPT_RANGES)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("bytes")
                .to_string();
            let cl = upstream
                .response
                .headers()
                .get(reqwest::header::CONTENT_LENGTH)
                .and_then(|v| v.to_str().ok())
                .map(|s| s.to_string());
            let cr = upstream
                .response
                .headers()
                .get(reqwest::header::CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .map(|s| s.to_string());

            let mut builder = Response::builder()
                .status(status)
                .header(header::CONTENT_TYPE, ct)
                .header(header::ACCEPT_RANGES, ar)
                .header(header::CACHE_CONTROL, "no-store");
            if let Some(v) = cl {
                if let Ok(hv) = HeaderValue::from_str(&v) {
                    builder = builder.header(header::CONTENT_LENGTH, hv);
                }
            }
            if let Some(v) = cr {
                if let Ok(hv) = HeaderValue::from_str(&v) {
                    builder = builder.header(header::CONTENT_RANGE, hv);
                }
            }
            if *method == Method::HEAD {
                return Some(
                    builder
                        .body(Body::empty())
                        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()),
                );
            }
            let stream = upstream
                .response
                .bytes_stream()
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e));
            return Some(
                builder
                    .body(Body::from_stream(stream))
                    .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()),
            );
        }

        // GET /api/bridge/stream/:id
        if *method == Method::GET && STREAM_RE.is_match(pathname) {
            let id = &STREAM_RE.captures(pathname).unwrap()[1];
            let sess = match self.sessions.lock().unwrap().get(id).cloned() {
                Some(s) => s,
                None => return Some(json_error(StatusCode::NOT_FOUND, "Stream session expired.")),
            };
            let want_audio = query.get("audio").map(String::as_str) == Some("1") || sess.audio_only;
            let q = query
                .get("q")
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_else(|| "720".to_string());
            let start_sec = query
                .get("t")
                .and_then(|s| s.parse::<f64>().ok())
                .filter(|&v| v.is_finite() && v > 0.0)
                .map(|v| v.floor() as u64)
                .unwrap_or(0);

            let mut video_url = sess.direct_target.clone();
            let mut audio_url = sess.picked.as_ref().and_then(|p| p.audio_url.clone());
            let mut req_headers = sess
                .picked
                .as_ref()
                .map(|p| p.headers.clone())
                .unwrap_or_else(|| sess.resolved.headers.clone());
            let mut is_hls = sess.resolved.mode == "hls" || sess.picked.as_ref().map(|p| p.is_hls).unwrap_or(false);
            let mut vcodec = sess
                .picked
                .as_ref()
                .map(|p| p.vcodec.clone())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| sess.resolved.codec.clone());

            if want_audio {
                let picked_audio = if sess.resolved.mode == "extractor" {
                    select_remote_audio(&sess.resolved)
                } else {
                    None
                };
                let target = picked_audio
                    .as_ref()
                    .map(|p| p.audio_url.clone())
                    .or(audio_url)
                    .unwrap_or(video_url);
                let audio_headers = picked_audio
                    .as_ref()
                    .map(|p| p.headers.clone())
                    .unwrap_or(req_headers);
                let audio_is_hls = picked_audio.as_ref().map(|p| p.is_hls).unwrap_or(is_hls);
                if let Err(e) = assert_safe_url(&target).await {
                    return Some(json_error(StatusCode::BAD_REQUEST, e));
                }
                return Some(
                    self.stream_audio_ffmpeg(
                        cfg,
                        &target,
                        start_sec,
                        audio_is_hls,
                        sess.resolved.is_live,
                        &audio_headers,
                    )
                    .await,
                );
            }

            if sess.resolved.mode == "extractor" {
                if let Ok(chosen) = select_remote_streams(&sess.resolved, if q == "original" { "original" } else { &q }) {
                    if !chosen.video_url.is_empty() {
                        video_url = chosen.video_url;
                        audio_url = chosen.audio_url;
                        if !chosen.headers.is_empty() {
                            req_headers = chosen.headers;
                        }
                        is_hls = chosen.is_hls;
                        if !chosen.vcodec.is_empty() {
                            vcodec = chosen.vcodec;
                        }
                    }
                }
            }

            if let Err(e) = assert_safe_url(&video_url).await {
                return Some(json_error(StatusCode::BAD_REQUEST, e));
            }
            if let Some(ref au) = audio_url {
                if let Err(e) = assert_safe_url(au).await {
                    return Some(json_error(StatusCode::BAD_REQUEST, e));
                }
            }
            return Some(
                self.stream_ffmpeg(
                    cfg,
                    &video_url,
                    audio_url.as_deref(),
                    &q,
                    start_sec,
                    is_hls,
                    sess.resolved.is_live,
                    &req_headers,
                    &vcodec,
                )
                .await,
            );
        }

        None
    }
}
