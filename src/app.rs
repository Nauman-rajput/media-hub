use crate::core::abr::{AbrManager, SEG_DURATION};
use crate::core::audit::AuditLogger;
use crate::core::auth::{generate_pin, AuthManager, UnlockResult};
use crate::core::config::{
    atomic_replace, is_valid_pin, load_config, save_config, write_private_file, Config,
};
use crate::core::events::EventHub;
use crate::core::http::{json_error, json_response, parse_json_body_bytes, send_static};
use crate::core::jobs::{JobLimiter, JobLimits};
use crate::core::net::get_lan_addresses;
use crate::core::security::{
    apply_security_headers, check_access, check_csrf, AccessResult, CsrfResult, RateLimiter,
};
use crate::core::tool_manager::{is_valid_cookie_browser, youtube_cookies_status, ToolManager};
use crate::modules::bridge::BridgeModule;
use crate::modules::downloader::DownloaderModule;
use crate::modules::library::LibraryModule;
use crate::modules::music::MusicModule;
use axum::body::{to_bytes, Body};
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Router;
use chrono::Local;
use percent_encoding::percent_decode_str;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tokio_util::io::ReaderStream;

const MAX_JSON_BODY: usize = 1024 * 1024;
const MAX_COOKIES_BYTES: usize = 512 * 1024;

fn is_valid_netscape_cookies(raw: &str) -> bool {
    if raw.is_empty() || raw.len() > MAX_COOKIES_BYTES || raw.as_bytes().contains(&0) {
        return false;
    }
    let content = raw.trim_start_matches('\u{feff}');
    let mut valid_lines = 0usize;
    for raw_line in content.lines() {
        let line = raw_line.trim_end_matches('\r');
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('#') && !trimmed.starts_with("#HttpOnly_") {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 7 {
            return false;
        }
        let domain = cols[0].trim();
        let domain_val = domain.strip_prefix("#HttpOnly_").unwrap_or(domain);
        let name = cols[5].trim();
        if domain_val.is_empty() || name.is_empty() {
            return false;
        }
        valid_lines += 1;
    }
    valid_lines > 0
}

#[derive(Clone, Default)]
pub struct AppOptions {
    pub base_dir: PathBuf,
    pub config_override: Option<Config>,
    pub quiet: bool,
    pub no_save_config: bool,
}

pub struct AppState {
    pub base_dir: PathBuf,
    pub public_dir: PathBuf,
    pub config: Arc<RwLock<Config>>,
    pub boot_at: Instant,
    pub quiet: bool,
    pub no_save_config: bool,
    pub audit: Arc<AuditLogger>,
    pub auth: Arc<AuthManager>,
    pub tool_manager: Arc<ToolManager>,
    pub event_hub: Arc<EventHub>,
    pub job_limiter: Arc<JobLimiter>,
    pub auth_rate_limit: Arc<RateLimiter>,
    pub api_rate_limit: Arc<RateLimiter>,
    pub abr: Arc<AbrManager>,
    pub library: Arc<LibraryModule>,
    pub music: Arc<MusicModule>,
    pub bridge: Arc<BridgeModule>,
    pub downloader: Arc<DownloaderModule>,
}

impl AppState {
    pub fn new(options: AppOptions) -> Arc<Self> {
        let base_dir = options.base_dir;
        let public_dir = base_dir.join("public");
        let cfg = options.config_override.unwrap_or_else(|| load_config(&base_dir));
        let config = Arc::new(RwLock::new(cfg));

        let audit = Arc::new(AuditLogger::new(&base_dir));
        let auth = Arc::new(AuthManager::new(Some(audit.clone())));
        let tool_manager = Arc::new(ToolManager::new(base_dir.clone()));
        let event_hub = Arc::new(EventHub::new());
        let job_limiter = Arc::new(JobLimiter::new());
        let auth_rate_limit = Arc::new(RateLimiter::new(60_000, 20));
        let api_rate_limit = Arc::new(RateLimiter::new(60_000, 30));
        let abr = Arc::new(AbrManager::new());

        let library = Arc::new(LibraryModule::new(
            &base_dir,
            tool_manager.clone(),
            job_limiter.clone(),
            abr.clone(),
        ));
        let music = Arc::new(MusicModule::new(
            &base_dir,
            tool_manager.clone(),
            job_limiter.clone(),
            event_hub.clone(),
        ));
        let bridge = Arc::new(BridgeModule::new(
            &base_dir,
            tool_manager.clone(),
            job_limiter.clone(),
            api_rate_limit.clone(),
            event_hub.clone(),
            abr.clone(),
        ));

        let cfg_clone = config.clone();
        let downloader = Arc::new(DownloaderModule::new(
            &base_dir,
            Arc::new(move || cfg_clone.read().unwrap().clone()),
            event_hub.clone(),
            job_limiter.clone(),
            audit.clone(),
            api_rate_limit.clone(),
            library.clone(),
            music.clone(),
        ));

        Arc::new(Self {
            base_dir,
            public_dir,
            config,
            boot_at: Instant::now(),
            quiet: options.quiet,
            no_save_config: options.no_save_config,
            audit,
            auth,
            tool_manager,
            event_hub,
            job_limiter,
            auth_rate_limit,
            api_rate_limit,
            abr,
            library,
            music,
            bridge,
            downloader,
        })
    }

    pub fn get_config(&self) -> Config {
        self.config.read().unwrap().clone()
    }

    pub fn log(&self, msg: &str) {
        if !self.quiet && self.get_config().log_requests {
            let ts = Local::now().format("%H:%M:%S");
            println!("[{}] {}", ts, msg);
        }
    }

    pub fn broadcast_lan_devices(&self, pin_rotated: bool) {
        let mut payload = json!({
            "type": "lan-devices",
            "devices": self.auth.list_devices(),
        });
        if pin_rotated {
            payload["pinRotated"] = json!(true);
        }
        self.event_hub.broadcast(&payload);
    }

    pub async fn close(&self) {
        self.abr.close_all().await;
        self.downloader.close_all();
        self.library.flush();
    }
}

pub fn create_router(state: Arc<AppState>) -> Router {
    Router::new()
        .fallback(handle_request)
        .with_state(state)
}

fn is_valid_folder(folder_path: &str) -> bool {
    let p = Path::new(folder_path);
    if folder_path.is_empty() || !p.is_absolute() {
        return false;
    }
    let Ok(lst) = fs::symlink_metadata(p) else {
        return false;
    };
    if lst.file_type().is_symlink() || !lst.is_dir() {
        return false;
    }
    fs::read_dir(p).is_ok()
}

fn resolve_urdu_font_file(public_dir: &Path) -> Option<(PathBuf, u64, &'static str)> {
    let mut candidates = vec![
        public_dir.join("fonts").join("JameelNooriNastaleeq.woff2"),
        public_dir.join("fonts").join("JameelNooriNastaleeq.ttf"),
        public_dir.join("fonts").join("Jameel Noori Nastaleeq.ttf"),
    ];
    if cfg!(windows) {
        let win_dir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".to_string());
        let local_app = std::env::var("LOCALAPPDATA").unwrap_or_default();
        candidates.push(PathBuf::from(&win_dir).join("Fonts").join("Jameel Noori Nastaleeq.ttf"));
        if !local_app.is_empty() {
            candidates.push(
                PathBuf::from(&local_app)
                    .join("Microsoft")
                    .join("Windows")
                    .join("Fonts")
                    .join("Jameel Noori Nastaleeq.ttf"),
            );
        }
    } else {
        let home = std::env::var("HOME").unwrap_or_default();
        candidates.push(PathBuf::from("/usr/share/fonts/truetype/jameel-noori-nastaleeq/Jameel Noori Nastaleeq.ttf"));
        candidates.push(PathBuf::from("/usr/local/share/fonts/Jameel Noori Nastaleeq.ttf"));
        if !home.is_empty() {
            candidates.push(PathBuf::from(&home).join(".local/share/fonts/Jameel Noori Nastaleeq.ttf"));
            candidates.push(PathBuf::from(&home).join("Library/Fonts/Jameel Noori Nastaleeq.ttf"));
        }
    }
    for fp in candidates {
        if let Ok(st) = fs::metadata(&fp) {
            if st.is_file() && st.len() > 0 {
                let is_woff2 = fp
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("woff2"))
                    .unwrap_or(false);
                let mime = if is_woff2 { "font/woff2" } else { "font/ttf" };
                return Some((fp, st.len(), mime));
            }
        }
    }
    None
}

fn parse_query(raw: Option<&str>) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Some(q) = raw else { return map };
    for pair in q.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = match pair.split_once('=') {
            Some((k, v)) => (k, v),
            None => (pair, ""),
        };
        let dk = percent_decode_str(&k.replace('+', " "))
            .decode_utf8()
            .map(|s| s.to_string())
            .unwrap_or_else(|_| k.to_string());
        let dv = percent_decode_str(&v.replace('+', " "))
            .decode_utf8()
            .map(|s| s.to_string())
            .unwrap_or_else(|_| v.to_string());
        map.insert(dk, dv);
    }
    map
}

struct LiveClientGuard {
    auth: Arc<AuthManager>,
    state: Arc<AppState>,
    token: Option<String>,
}

impl Drop for LiveClientGuard {
    fn drop(&mut self) {
        if let Some(ref tok) = self.token {
            self.auth.decrement_live_client(tok);
            self.state.broadcast_lan_devices(false);
        }
    }
}

async fn handle_request(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    req: Request,
) -> Response {
    let started_at = Instant::now();
    let peer_ip_raw = connect_info
        .map(|ci| ci.0.ip().to_string())
        .unwrap_or_else(|| "127.0.0.1".to_string());

    let method = req.method().clone();
    let uri = req.uri().clone();
    let pathname = uri.path().to_string();
    let query = parse_query(uri.query());
    let req_headers = req.headers().clone();

    let mut resp = dispatch(&state, &peer_ip_raw, &method, &pathname, &query, &req_headers, req).await;
    apply_security_headers(resp.headers_mut(), &req_headers);

    let skip_log = pathname.starts_with("/api/lib/thumbnail/")
        || pathname.ends_with("/segment")
        || pathname.starts_with("/css/")
        || pathname.starts_with("/js/")
        || pathname == "/healthz"
        || pathname == "/fonts/jameel-noori-nastaleeq";
    if !skip_log {
        let ms = started_at.elapsed().as_millis();
        let peer = peer_ip_raw.trim_start_matches("::ffff:");
        state.log(&format!(
            "{} {} -> {} ({}ms) [{}]",
            method,
            pathname,
            resp.status().as_u16(),
            ms,
            peer
        ));
    }

    resp
}

async fn dispatch(
    state: &Arc<AppState>,
    peer_ip_raw: &str,
    method: &Method,
    pathname: &str,
    query: &HashMap<String, String>,
    headers: &HeaderMap,
    req: Request,
) -> Response {
    // Healthcheck
    if (*method == Method::GET || *method == Method::HEAD) && pathname == "/healthz" {
        if *method == Method::HEAD {
            return StatusCode::OK.into_response();
        }
        return json_response(StatusCode::OK, &json!({ "ok": true }));
    }

    // Optional Urdu Nastaleeq font endpoint
    if (*method == Method::GET || *method == Method::HEAD) && pathname == "/fonts/jameel-noori-nastaleeq" {
        let Some((fp, size, mime)) = resolve_urdu_font_file(&state.public_dir) else {
            return Response::builder()
                .status(StatusCode::NOT_FOUND)
                .header(header::CACHE_CONTROL, "public, max-age=300")
                .body(Body::empty())
                .unwrap_or_else(|_| StatusCode::NOT_FOUND.into_response());
        };
        let b = Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, mime)
            .header(header::CONTENT_LENGTH, size)
            .header(header::CACHE_CONTROL, "public, max-age=604800");
        if *method == Method::HEAD {
            return b.body(Body::empty()).unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
        }
        let Ok(file) = tokio::fs::File::open(&fp).await else {
            return StatusCode::NOT_FOUND.into_response();
        };
        return b
            .body(Body::from_stream(ReaderStream::new(file)))
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
    }

    let cfg = state.get_config();

    // 1. Peer / Mode / Auth boundary
    let ctx = match check_access(peer_ip_raw, headers, pathname, &cfg, &state.auth) {
        AccessResult::Allowed(c) => c,
        AccessResult::Denied(status, err) => {
            return json_response(
                status,
                &json!({ "error": err, "needsPin": status == StatusCode::UNAUTHORIZED }),
            );
        }
    };

    // 2. CSRF protection on state-changing methods
    if let CsrfResult::Blocked(status, err) = check_csrf(method, headers) {
        state.log(&format!("[SECURITY] Blocked {} {}: {}", method, pathname, err));
        return json_error(status, err);
    }

    // Read body (up to 1 MB) for state-changing requests
    let body_bytes = if matches!(*method, Method::POST | Method::PUT | Method::PATCH | Method::DELETE) {
        match to_bytes(req.into_body(), MAX_JSON_BODY).await {
            Ok(b) => b.to_vec(),
            Err(_) => return json_error(StatusCode::BAD_REQUEST, "Request body too large."),
        }
    } else {
        Vec::new()
    };

    // 3. Shared routes
    if *method == Method::GET && pathname == "/auth" {
        if !state.auth_rate_limit.check(&format!("auth:{}", ctx.peer_ip)) {
            return json_error(StatusCode::TOO_MANY_REQUESTS, "Too many authentication attempts.");
        }
        let pin = headers
            .get("x-hub-pin")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        let ua = headers
            .get(header::USER_AGENT)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        match state.auth.unlock(pin, &cfg.lan_pin, &ctx.peer_ip, ua) {
            UnlockResult::Err { status, error } => {
                state.log(&format!("[AUTH] PIN unlock FAILED from {}", ctx.peer_ip));
                let st = StatusCode::from_u16(status).unwrap_or(StatusCode::UNAUTHORIZED);
                return json_error(st, error);
            }
            UnlockResult::Ok { cookie, .. } => {
                state.log(&format!("[AUTH] PIN unlock OK from {}", ctx.peer_ip));
                // Disposable one-time PIN: rotate immediately
                {
                    let mut cfg_w = state.config.write().unwrap();
                    let prev_pin = cfg_w.lan_pin.clone();
                    let pin_len = match prev_pin.len() {
                        6 | 8 | 10 => prev_pin.len(),
                        _ => 6,
                    };
                    let mut next_pin = generate_pin(pin_len);
                    while next_pin == prev_pin {
                        next_pin = generate_pin(pin_len);
                    }
                    cfg_w.lan_pin = next_pin;
                    if !state.no_save_config {
                        let _ = save_config(&state.base_dir, &cfg_w);
                    }
                }
                state.audit.log("disposable PIN rotated", &ctx.peer_ip);
                state.broadcast_lan_devices(true);

                let mut resp = json_response(StatusCode::OK, &json!({ "ok": true }));
                if let Ok(hv) = HeaderValue::from_str(&cookie) {
                    resp.headers_mut().insert(header::SET_COOKIE, hv);
                }
                return resp;
            }
        }
    }

    if *method == Method::GET && pathname == "/api/lan/devices" {
        return json_response(
            StatusCode::OK,
            &json!({
                "devices": state.auth.list_devices(),
                "canManage": ctx.local,
            }),
        );
    }

    if *method == Method::DELETE {
        if let Some(id) = pathname
            .strip_prefix("/api/lan/devices/")
            .filter(|s| !s.is_empty() && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
        {
            if !ctx.local {
                return json_error(StatusCode::FORBIDDEN, "Only host PC can disconnect devices.");
            }
            let Some(removed) = state.auth.revoke_device(id) else {
                return json_error(StatusCode::NOT_FOUND, "Device not found.");
            };
            state.log(&format!("[LAN] Disconnected {} ({})", removed.ip, removed.name));
            state.broadcast_lan_devices(false);
            return json_response(
                StatusCode::OK,
                &json!({ "ok": true, "devices": state.auth.list_devices() }),
            );
        }
    }

    if *method == Method::POST && pathname == "/api/lan/devices/clear" {
        if !ctx.local {
            return json_error(StatusCode::FORBIDDEN, "Only host PC can disconnect devices.");
        }
        state.auth.clear_all_sessions();
        state.audit.log("all devices disconnected", "localhost");
        state.broadcast_lan_devices(false);
        return json_response(StatusCode::OK, &json!({ "ok": true, "devices": [] }));
    }

    if *method == Method::GET && pathname == "/api/status" {
        let paths = state.tool_manager.get_paths(&cfg);
        let limits = JobLimits {
            streams: cfg.max_streams.max(1),
            downloads: cfg.max_concurrent_downloads.max(1),
            total: cfg.max_total_jobs.max(1),
        };
        let stats = state.job_limiter.stats(limits);
        let abr_active = state.abr.active_count().await;
        let is_public = cfg.mode == "public";
        let lan_urls: Vec<String> = if is_public {
            Vec::new()
        } else {
            get_lan_addresses()
                .into_iter()
                .map(|ip| format!("http://{}:{}", ip, cfg.port))
                .collect()
        };
        let lan_devices = if is_public {
            Vec::new()
        } else {
            state.auth.list_devices()
        };

        let mut out = json!({
            "mode": cfg.mode,
            "isLocalHost": !is_public && ctx.local,
            "lanAccess": !is_public && cfg.lan_access,
            "lanUrls": lan_urls,
            "lanDevices": lan_devices,
            "tools": {
                "ffmpeg": paths.ffmpeg.is_some(),
                "ffprobe": paths.ffprobe.is_some(),
                "ytdlp": paths.ytdlp.is_some(),
            },
            "maxJobs": stats.max_total,
            "activeStreams": stats.active_streams + abr_active,
            "maxStreams": stats.max_streams,
            "activeDownloads": stats.active_downloads,
            "maxDownloads": stats.max_downloads,
            "abrSegmentDuration": SEG_DURATION,
            "uptimeSec": state.boot_at.elapsed().as_secs(),
            "defaults": {
                "defaultContainer": cfg.default_container,
                "defaultQuality": cfg.default_quality,
                "maxConcurrentDownloads": cfg.max_concurrent_downloads,
            },
        });
        if !is_public && ctx.local {
            out["folders"] = json!({
                "libraryFolder": cfg.library_folder,
                "downloadFolder": cfg.download_folder,
                "musicFolder": cfg.music_folder,
                "audioDownloadFolder": cfg.audio_download_folder,
            });
            if cfg.lan_access && !cfg.lan_pin.is_empty() {
                out["lanPin"] = json!(cfg.lan_pin);
            }
            out["youtubeCookies"] = youtube_cookies_status(&cfg, &state.base_dir);
        }
        return json_response(StatusCode::OK, &out);
    }

    if *method == Method::GET && pathname == "/api/tools" {
        let force = query.get("refresh").map(String::as_str) == Some("1");
        let info = state.tool_manager.inspect(&cfg, force).await;
        return json_response(StatusCode::OK, &info);
    }

    if *method == Method::GET && pathname == "/api/audit" {
        if !ctx.local {
            return json_error(StatusCode::FORBIDDEN, "Localhost only.");
        }
        return json_response(StatusCode::OK, &state.audit.list(30));
    }

    if *method == Method::GET && pathname == "/api/settings" {
        if !ctx.local || cfg.mode == "public" {
            return json_error(StatusCode::FORBIDDEN, "Settings are only available from localhost.");
        }
        return json_response(
            StatusCode::OK,
            &json!({
                "mode": cfg.mode,
                "port": cfg.port,
                "lanAccess": cfg.lan_access,
                "lanPin": if cfg.lan_access { cfg.lan_pin.as_str() } else { "" },
                "maxConcurrentDownloads": cfg.max_concurrent_downloads,
                "defaultContainer": cfg.default_container,
                "defaultQuality": cfg.default_quality,
                "folders": {
                    "libraryFolder": cfg.library_folder,
                    "downloadFolder": cfg.download_folder,
                    "musicFolder": cfg.music_folder,
                    "audioDownloadFolder": cfg.audio_download_folder,
                    "thumbnailFolder": cfg.thumbnail_folder,
                    "toolsFolder": cfg.tools_folder,
                },
                "youtubeCookies": youtube_cookies_status(&cfg, &state.base_dir),
            }),
        );
    }

    if (*method == Method::POST || *method == Method::PATCH) && pathname == "/api/settings" {
        if !ctx.local || cfg.mode == "public" {
            return json_error(StatusCode::FORBIDDEN, "Settings can only be changed from localhost.");
        }
        let body = match parse_json_body_bytes(&body_bytes) {
            Ok(v) => v,
            Err(e) => return json_error(StatusCode::BAD_REQUEST, e),
        };

        let mut validated_folders: Vec<(&str, String)> = Vec::new();
        for (field, err_label) in [
            ("libraryFolder", "libraryFolder"),
            ("downloadFolder", "downloadFolder"),
            ("musicFolder", "musicFolder"),
            ("audioDownloadFolder", "audioDownloadFolder"),
        ] {
            if let Some(raw) = body.get(field).and_then(|v| v.as_str()) {
                let trimmed = raw.trim();
                if !is_valid_folder(trimmed) {
                    return json_error(
                        StatusCode::BAD_REQUEST,
                        format!("{} must be an absolute, readable non-symlink directory.", err_label),
                    );
                }
                validated_folders.push((field, trimmed.to_string()));
            }
        }

        let clear_youtube_cookies = body
            .get("clearYoutubeCookies")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let youtube_cookies_text = match body.get("youtubeCookiesText") {
            Some(v) if !v.is_null() => {
                let Some(raw) = v.as_str() else {
                    return json_error(StatusCode::BAD_REQUEST, "youtubeCookiesText must be a string.");
                };
                if !is_valid_netscape_cookies(raw) {
                    return json_error(
                        StatusCode::BAD_REQUEST,
                        "Invalid Netscape cookies.txt format. Paste valid tab-separated Netscape cookie lines (up to 512 KB).",
                    );
                }
                Some(raw)
            }
            _ => None,
        };
        let ytdlp_cookies_browser = match body.get("ytdlpCookiesBrowser") {
            Some(v) if !v.is_null() => {
                let Some(raw) = v.as_str() else {
                    return json_error(StatusCode::BAD_REQUEST, "ytdlpCookiesBrowser must be a string.");
                };
                if !is_valid_cookie_browser(raw) {
                    return json_error(
                        StatusCode::BAD_REQUEST,
                        "Invalid browser name for ytdlpCookiesBrowser.",
                    );
                }
                Some(raw.trim().to_ascii_lowercase())
            }
            _ => None,
        };

        let mut returned_pin: Option<String> = None;
        let mut need_broadcast = false;
        let mut audit_cookies_cleared = false;
        let mut audit_cookies_saved = false;
        let mut audit_browser_updated = false;
        let updated_cfg: Config;

        {
            let mut cfg_w = state.config.write().unwrap();

            for (field, val) in validated_folders {
                match field {
                    "libraryFolder" => cfg_w.library_folder = val,
                    "downloadFolder" => cfg_w.download_folder = val,
                    "musicFolder" => cfg_w.music_folder = val,
                    "audioDownloadFolder" => cfg_w.audio_download_folder = val,
                    _ => {}
                }
            }

            if clear_youtube_cookies {
                let cookies_path = state.base_dir.join("cookies.txt");
                if let Err(e) = fs::remove_file(&cookies_path) {
                    if e.kind() != std::io::ErrorKind::NotFound {
                        return json_error(
                            StatusCode::INTERNAL_SERVER_ERROR,
                            format!("Failed to clear cookies.txt: {}", e),
                        );
                    }
                }
                cfg_w.ytdlp_cookies_file.clear();
                cfg_w.ytdlp_cookies_browser.clear();
                audit_cookies_cleared = true;
            }

            if let Some(raw) = youtube_cookies_text {
                let cookies_path = state.base_dir.join("cookies.txt");
                let now_ms = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_millis())
                    .unwrap_or(0);
                let tmp_path = state
                    .base_dir
                    .join(format!("cookies.txt.{}.{}.tmp", std::process::id(), now_ms));
                if let Err(e) = write_private_file(&tmp_path, raw.as_bytes())
                    .and_then(|_| atomic_replace(&tmp_path, &cookies_path))
                {
                    let _ = fs::remove_file(&tmp_path);
                    return json_error(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        format!("Failed to save cookies.txt: {}", e),
                    );
                }
                cfg_w.ytdlp_cookies_file.clear();
                audit_cookies_saved = true;
            }

            if let Some(browser) = ytdlp_cookies_browser {
                cfg_w.ytdlp_cookies_browser = browser;
                audit_browser_updated = true;
            }

            if let Some(v) = body.get("maxConcurrentDownloads") {
                if !v.is_null() {
                    let n = v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or(2) as usize;
                    cfg_w.max_concurrent_downloads = n.clamp(1, 4);
                }
            }
            if let Some(s) = body.get("defaultContainer").and_then(|v| v.as_str()) {
                cfg_w.default_container = s.to_string();
            }
            if let Some(s) = body.get("defaultQuality").and_then(|v| v.as_str()) {
                cfg_w.default_quality = s.to_string();
            }

            if let Some(lan_access) = body.get("lanAccess").and_then(|v| v.as_bool()) {
                if lan_access {
                    let regen = body.get("regeneratePin").and_then(|v| v.as_bool()).unwrap_or(false);
                    let pin_len = body.get("pinLength").and_then(|v| v.as_u64()).unwrap_or(6) as usize;
                    let pin_to_use = if regen {
                        generate_pin(pin_len)
                    } else if let Some(p) = body.get("lanPin").and_then(|v| v.as_str()).filter(|p| is_valid_pin(p)) {
                        p.to_string()
                    } else if is_valid_pin(&cfg_w.lan_pin) {
                        cfg_w.lan_pin.clone()
                    } else {
                        generate_pin(pin_len)
                    };
                    cfg_w.lan_pin = pin_to_use.clone();
                    cfg_w.lan_access = true;
                    returned_pin = Some(pin_to_use);
                    if regen {
                        state.auth.clear_all_sessions();
                        state.audit.log("PIN regenerated", "localhost");
                        need_broadcast = true;
                    }
                } else {
                    cfg_w.lan_access = false;
                    state.auth.clear_all_sessions();
                    need_broadcast = true;
                }
            }

            if !state.no_save_config {
                let _ = save_config(&state.base_dir, &cfg_w);
            }
            updated_cfg = cfg_w.clone();
        }

        if need_broadcast {
            state.broadcast_lan_devices(false);
        }
        state.library.invalidate_scan();
        let mus = state.music.clone();
        let cfg_for_scan = updated_cfg.clone();
        tokio::spawn(async move {
            mus.scan_all(&cfg_for_scan, true).await;
        });
        if audit_cookies_cleared {
            state.audit.log("youtube cookies cleared", "localhost");
        }
        if audit_cookies_saved {
            state.audit.log("youtube cookies saved", "localhost");
        }
        if audit_browser_updated {
            state.audit.log("youtube browser cookies updated", "localhost");
        }
        state.audit.log("settings saved", "localhost");

        let lan_urls: Vec<String> = get_lan_addresses()
            .into_iter()
            .map(|ip| format!("http://{}:{}", ip, updated_cfg.port))
            .collect();
        let mut resp_json = json!({
            "ok": true,
            "lanAccess": updated_cfg.lan_access,
            "lanUrls": lan_urls,
            "lanDevices": state.auth.list_devices(),
            "folders": {
                "libraryFolder": updated_cfg.library_folder,
                "downloadFolder": updated_cfg.download_folder,
                "musicFolder": updated_cfg.music_folder,
                "audioDownloadFolder": updated_cfg.audio_download_folder,
            },
            "youtubeCookies": youtube_cookies_status(&updated_cfg, &state.base_dir),
        });
        if let Some(pin) = returned_pin {
            resp_json["lanPin"] = Value::String(pin);
        }
        return json_response(StatusCode::OK, &resp_json);
    }

    if *method == Method::GET && pathname == "/api/events" {
        let tracked_token = if !ctx.local {
            let tok = state.auth.increment_live_client(headers);
            if tok.is_some() {
                state.broadcast_lan_devices(false);
            }
            tok
        } else {
            None
        };
        let guard = LiveClientGuard {
            auth: state.auth.clone(),
            state: state.clone(),
            token: tracked_token,
        };
        let snapshot = json!({
            "type": "snapshot",
            "jobs": state.downloader.list_jobs(),
            "lanDevices": state.auth.list_devices(),
        });
        let init_msg = format!("data: {}\n\n", serde_json::to_string(&snapshot).unwrap_or_default());
        let rx = state.event_hub.subscribe();

        let stream = futures_util::stream::unfold(
            (Some(init_msg), rx, guard),
            |(mut init, mut rx, guard)| async move {
                if let Some(first) = init.take() {
                    return Some((Ok::<bytes::Bytes, std::io::Error>(bytes::Bytes::from(first)), (None, rx, guard)));
                }
                loop {
                    match rx.recv().await {
                        Ok(payload) => {
                            let frame = format!("data: {}\n\n", payload);
                            return Some((Ok(bytes::Bytes::from(frame)), (None, rx, guard)));
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => return None,
                    }
                }
            },
        );

        return Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "text/event-stream")
            .header(header::CACHE_CONTROL, "no-cache")
            .header(header::CONNECTION, "keep-alive")
            .body(Body::from_stream(stream))
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
    }

    // 4. Namespaced Modules
    if pathname.starts_with("/api/bridge/") {
        if let Some(resp) = state
            .bridge
            .handle(method, pathname, query, headers, &body_bytes, &cfg, &ctx)
            .await
        {
            return resp;
        }
    }
    if pathname.starts_with("/api/dl/") {
        if let Some(resp) = state
            .downloader
            .handle(method, pathname, query, headers, &body_bytes, &ctx)
            .await
        {
            return resp;
        }
    }
    if pathname.starts_with("/api/music/") || pathname == "/api/lib/music" {
        if let Some(resp) = state
            .music
            .handle(method, pathname, query, headers, &body_bytes, &cfg)
            .await
        {
            return resp;
        }
    }
    if pathname.starts_with("/api/lib/") {
        if let Some(resp) = state
            .library
            .handle(method, pathname, query, headers, &body_bytes, &cfg, &ctx)
            .await
        {
            return resp;
        }
    }

    // 5. Static frontend assets
    if *method == Method::GET || *method == Method::HEAD {
        if let Some(resp) = send_static(method, headers, &state.public_dir, pathname).await {
            return resp;
        }
    }

    json_error(StatusCode::NOT_FOUND, "Not found")
}
