use crate::core::auth::{timing_safe_compare, AuthManager};
use crate::core::config::Config;
use crate::core::net::{is_loopback, is_private_peer, normalize_ip};
use axum::http::{header, HeaderMap, HeaderName, HeaderValue, Method, StatusCode};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use url::Url;

pub const CSP: &str = "default-src 'self'; base-uri 'self'; form-action 'self'; object-src 'none'; img-src 'self' data: blob: https:; media-src 'self' blob:; style-src 'self' 'unsafe-inline'; font-src 'self' data: https://cdn.jsdelivr.net; script-src 'self'; worker-src 'self'; connect-src 'self'; frame-ancestors 'none'";

pub fn apply_security_headers(resp_headers: &mut HeaderMap, req_headers: &HeaderMap) {
    let pairs: &[(&str, &str)] = &[
        ("content-security-policy", CSP),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
        ("x-frame-options", "DENY"),
        ("cross-origin-opener-policy", "same-origin"),
        ("cross-origin-resource-policy", "same-origin"),
        ("permissions-policy", "camera=(), microphone=(), geolocation=(), payment=(), usb=()"),
    ];
    for (k, v) in pairs {
        if let (Ok(hn), Ok(hv)) = (HeaderName::from_bytes(k.as_bytes()), HeaderValue::from_str(v)) {
            resp_headers.insert(hn, hv);
        }
    }

    let is_https = req_headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .map(|s| s.trim().eq_ignore_ascii_case("https"))
        .unwrap_or(false);
    if is_https {
        resp_headers.insert(
            HeaderName::from_static("strict-transport-security"),
            HeaderValue::from_static("max-age=31536000; includeSubDomains"),
        );
    }
}

pub enum CsrfResult {
    Ok,
    Blocked(StatusCode, &'static str),
}

pub fn check_csrf(method: &Method, headers: &HeaderMap) -> CsrfResult {
    if !matches!(
        *method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    ) {
        return CsrfResult::Ok;
    }

    let sec_fetch = headers
        .get("sec-fetch-site")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    if sec_fetch == "cross-site" {
        return CsrfResult::Blocked(StatusCode::FORBIDDEN, "Cross-site requests are blocked.");
    }

    if let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        if !origin.is_empty() {
            match Url::parse(origin) {
                Ok(parsed) => {
                    let o_host = match parsed.port() {
                        Some(p) => format!("{}:{}", parsed.host_str().unwrap_or(""), p).to_ascii_lowercase(),
                        None => parsed.host_str().unwrap_or("").to_ascii_lowercase(),
                    };
                    let req_host = headers
                        .get(header::HOST)
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if o_host != req_host {
                        return CsrfResult::Blocked(StatusCode::FORBIDDEN, "Origin mismatch.");
                    }
                }
                Err(_) => {
                    return CsrfResult::Blocked(StatusCode::FORBIDDEN, "Invalid Origin header.");
                }
            }
        }
    }

    let ct = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !ct.contains("application/json") {
        return CsrfResult::Blocked(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "Content-Type must be application/json.",
        );
    }

    CsrfResult::Ok
}

pub struct RateLimiter {
    window_ms: u64,
    max: usize,
    hits: Mutex<HashMap<String, Vec<u64>>>,
}

impl RateLimiter {
    pub fn new(window_ms: u64, max: usize) -> Self {
        Self {
            window_ms,
            max,
            hits: Mutex::new(HashMap::new()),
        }
    }

    pub fn check(&self, key: &str) -> bool {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let cutoff = now.saturating_sub(self.window_ms);
        let mut hits = self.hits.lock().unwrap();
        if hits.len() > 500 && !hits.contains_key(key) {
            hits.retain(|_, arr| {
                arr.retain(|&ts| ts > cutoff);
                !arr.is_empty()
            });
        }
        let arr = hits.entry(key.to_string()).or_default();
        arr.retain(|&ts| ts > cutoff);
        if arr.len() >= self.max {
            return false;
        }
        arr.push(now);
        true
    }
}

fn has_proxy_forward_headers(headers: &HeaderMap) -> bool {
    headers.contains_key("x-forwarded-for")
        || headers.contains_key("x-real-ip")
        || headers.contains_key("forwarded")
        || headers.contains_key("cf-connecting-ip")
}

#[derive(Debug, Clone)]
pub struct AccessContext {
    pub local: bool,
    pub peer_ip: String,
}

pub enum AccessResult {
    Allowed(AccessContext),
    Denied(StatusCode, &'static str),
}

pub fn check_access(
    peer_ip_raw: &str,
    headers: &HeaderMap,
    pathname: &str,
    cfg: &Config,
    auth: &AuthManager,
) -> AccessResult {
    let peer_ip = normalize_ip(peer_ip_raw);
    let trust_proxy = std::env::var("TRUST_PROXY").map(|v| v == "1").unwrap_or(false);
    let local = is_loopback(&peer_ip) && (trust_proxy || !has_proxy_forward_headers(headers));

    if cfg.mode == "public" {
        if pathname.starts_with("/api/dl/")
            || pathname.starts_with("/api/lib/")
            || pathname.starts_with("/api/music/")
            || pathname == "/api/bridge/recent"
            || pathname == "/api/settings"
            || pathname == "/api/audit"
            || pathname.starts_with("/api/lan/")
            || pathname == "/api/events"
        {
            return AccessResult::Denied(StatusCode::FORBIDDEN, "Disabled in public mode.");
        }
        if pathname.starts_with("/api/bridge/") {
            if cfg.public_token.is_empty() {
                return AccessResult::Denied(
                    StatusCode::FORBIDDEN,
                    "Public bridge is disabled until PUBLIC_TOKEN is configured.",
                );
            }
            let bearer = headers
                .get(header::AUTHORIZATION)
                .and_then(|v| v.to_str().ok())
                .map(|s| {
                    let trimmed = s.trim();
                    if trimmed.len() >= 7 && trimmed[..7].eq_ignore_ascii_case("bearer ") {
                        trimmed[7..].trim()
                    } else {
                        trimmed
                    }
                })
                .unwrap_or("");
            let hdr = headers
                .get("x-public-token")
                .and_then(|v| v.to_str().ok())
                .map(str::trim)
                .unwrap_or("");
            let provided = if !bearer.is_empty() { bearer } else { hdr };
            if !timing_safe_compare(provided, &cfg.public_token) {
                return AccessResult::Denied(StatusCode::UNAUTHORIZED, "Valid public token required.");
            }
        }
        return AccessResult::Allowed(AccessContext { local: false, peer_ip });
    }

    if local {
        return AccessResult::Allowed(AccessContext { local: true, peer_ip });
    }

    if !cfg.lan_access {
        return AccessResult::Denied(StatusCode::FORBIDDEN, "LAN access is disabled.");
    }

    if !is_private_peer(&peer_ip) {
        return AccessResult::Denied(StatusCode::FORBIDDEN, "Only private LAN peers are allowed.");
    }

    if pathname == "/auth" || pathname == "/" || !pathname.starts_with("/api/") {
        return AccessResult::Allowed(AccessContext { local: false, peer_ip });
    }

    if !auth.has_valid_session(headers) {
        return AccessResult::Denied(StatusCode::UNAUTHORIZED, "PIN unlock required.");
    }

    AccessResult::Allowed(AccessContext { local: false, peer_ip })
}
