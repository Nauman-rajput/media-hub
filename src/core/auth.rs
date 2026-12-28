use crate::core::audit::AuditLogger;
use axum::http::HeaderMap;
use percent_encoding::percent_decode_str;
use rand::Rng;
use regex::Regex;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

pub const COOKIE_NAME: &str = "hub_session";
pub const SESSION_TTL_MS: u64 = 12 * 3600 * 1000;
const MAX_FAILURES: u32 = 5;
const LOCKOUT_MS: u64 = 5 * 60 * 1000;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn generate_pin(length: usize) -> String {
    let len = match length {
        6 | 8 | 10 => length,
        _ => 6,
    };
    let mut rng = rand::rngs::OsRng;
    let mut out = String::with_capacity(len);
    for _ in 0..len {
        let d: u8 = rng.gen_range(0..10);
        out.push((b'0' + d) as char);
    }
    out
}

pub fn timing_safe_compare(a: &str, b: &str) -> bool {
    let ba = a.as_bytes();
    let bb = b.as_bytes();
    if ba.is_empty() || ba.len() != bb.len() {
        // Constant-time dummy scan over bb to avoid short-circuit leak
        let mut diff = 1u8;
        for &byte in bb {
            diff |= byte ^ 0;
        }
        let _ = diff;
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in ba.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn parse_cookies(cookie_header: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for part in cookie_header.split(';') {
        if let Some(idx) = part.find('=') {
            if idx == 0 {
                continue;
            }
            let key = part[..idx].trim().to_string();
            let raw_val = part[idx + 1..].trim();
            let val = percent_decode_str(raw_val)
                .decode_utf8()
                .map(|s| s.to_string())
                .unwrap_or_else(|_| raw_val.to_string());
            out.insert(key, val);
        }
    }
    out
}

#[derive(Debug, Clone)]
pub struct DeviceInfo {
    pub name: String,
    pub kind: String,
}

pub fn parse_device_info(user_agent: &str) -> DeviceInfo {
    let ua_low = user_agent.to_ascii_lowercase();
    let mut kind = "desktop".to_string();
    let os: String;

    if ua_low.contains("android") {
        kind = if ua_low.contains("tablet") || ua_low.contains("ipad") {
            "tablet".to_string()
        } else {
            "mobile".to_string()
        };
        let model_re = Regex::new(r"(?i)Android[^;]*;\s*([^;)]+?)(?:\s+Build/|\))").unwrap();
        let model = model_re
            .captures(user_agent)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().trim().to_string())
            .filter(|m| !m.is_empty() && m != "K");
        os = model.unwrap_or_else(|| "Android".to_string());
    } else if ua_low.contains("iphone") {
        kind = "mobile".to_string();
        os = "iPhone".to_string();
    } else if ua_low.contains("ipad") {
        kind = "tablet".to_string();
        os = "iPad".to_string();
    } else if ua_low.contains("windows") {
        os = "Windows".to_string();
    } else if ua_low.contains("mac os x") || ua_low.contains("macintosh") {
        os = "macOS".to_string();
    } else if ua_low.contains("linux") {
        os = "Linux".to_string();
    } else {
        os = "Device".to_string();
    }

    let browser = if ua_low.contains("edg/") {
        "Edge"
    } else if ua_low.contains("opr/") || ua_low.contains("opera") {
        "Opera"
    } else if ua_low.contains("firefox/") {
        "Firefox"
    } else if ua_low.contains("chrome/") || ua_low.contains("crios/") {
        "Chrome"
    } else if ua_low.contains("safari/") {
        "Safari"
    } else {
        ""
    };

    let name = if browser.is_empty() {
        os
    } else {
        format!("{} · {}", os, browser)
    };
    DeviceInfo { name, kind }
}

#[derive(Debug, Clone)]
pub struct SessionRecord {
    pub id: String,
    pub ip: String,
    pub name: String,
    pub kind: String,
    pub connected_at: u64,
    pub last_seen_at: u64,
    pub expires_at: u64,
    pub live_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceView {
    pub id: String,
    pub ip: String,
    pub name: String,
    pub kind: String,
    pub connected_at: u64,
    pub last_seen_at: u64,
    pub active: bool,
}

#[derive(Debug, Clone)]
struct FailureRecord {
    count: u32,
    locked_until: u64,
}

pub enum UnlockResult {
    Ok {
        token: String,
        device_id: String,
        cookie: String,
    },
    Err {
        status: u16,
        error: String,
    },
}

struct Inner {
    sessions: HashMap<String, SessionRecord>,
    failures: HashMap<String, FailureRecord>,
}

pub struct AuthManager {
    inner: Mutex<Inner>,
    audit: Option<Arc<AuditLogger>>,
}

impl AuthManager {
    pub fn new(audit: Option<Arc<AuditLogger>>) -> Self {
        Self {
            inner: Mutex::new(Inner {
                sessions: HashMap::new(),
                failures: HashMap::new(),
            }),
            audit,
        }
    }

    fn prune_expired_locked(sessions: &mut HashMap<String, SessionRecord>, now: u64) {
        sessions.retain(|_, s| now <= s.expires_at);
    }

    pub fn is_locked_out(&self, ip: &str) -> bool {
        let mut g = self.inner.lock().unwrap();
        let now = now_ms();
        if let Some(rec) = g.failures.get(ip) {
            if rec.locked_until > 0 && now < rec.locked_until {
                return true;
            }
            if rec.locked_until > 0 && now >= rec.locked_until {
                g.failures.remove(ip);
            }
        }
        false
    }

    pub fn token_from_headers(headers: &HeaderMap) -> Option<String> {
        let cookie_hdr = headers.get(axum::http::header::COOKIE)?.to_str().ok()?;
        let cookies = parse_cookies(cookie_hdr);
        cookies.get(COOKIE_NAME).cloned()
    }

    pub fn has_valid_session(&self, headers: &HeaderMap) -> bool {
        let Some(token) = Self::token_from_headers(headers) else {
            return false;
        };
        let mut g = self.inner.lock().unwrap();
        let now = now_ms();
        if let Some(sess) = g.sessions.get_mut(&token) {
            if now > sess.expires_at {
                g.sessions.remove(&token);
                return false;
            }
            sess.last_seen_at = now;
            return true;
        }
        false
    }

    pub fn increment_live_client(&self, headers: &HeaderMap) -> Option<String> {
        let token = Self::token_from_headers(headers)?;
        let mut g = self.inner.lock().unwrap();
        let now = now_ms();
        if let Some(sess) = g.sessions.get_mut(&token) {
            if now <= sess.expires_at {
                sess.live_count += 1;
                sess.last_seen_at = now;
                return Some(token);
            }
        }
        None
    }

    pub fn decrement_live_client(&self, token: &str) {
        let mut g = self.inner.lock().unwrap();
        if let Some(sess) = g.sessions.get_mut(token) {
            sess.live_count = sess.live_count.saturating_sub(1);
            sess.last_seen_at = now_ms();
        }
    }

    pub fn unlock(&self, pin_attempt: &str, expected_pin: &str, ip: &str, user_agent: &str) -> UnlockResult {
        if self.is_locked_out(ip) {
            return UnlockResult::Err {
                status: 429,
                error: "Too many wrong PIN attempts. Try again in 5 minutes.".to_string(),
            };
        }

        if expected_pin.is_empty() || !timing_safe_compare(pin_attempt, expected_pin) {
            let mut g = self.inner.lock().unwrap();
            let now = now_ms();
            let rec = g.failures.entry(ip.to_string()).or_insert(FailureRecord {
                count: 0,
                locked_until: 0,
            });
            rec.count += 1;
            if rec.count >= MAX_FAILURES {
                rec.locked_until = now + LOCKOUT_MS;
            }
            let count = rec.count;
            drop(g);

            if let Some(ref audit) = self.audit {
                audit.log("login fail", ip);
            }
            let remaining = MAX_FAILURES.saturating_sub(count);
            return UnlockResult::Err {
                status: if count >= MAX_FAILURES { 429 } else { 401 },
                error: if count >= MAX_FAILURES {
                    "Locked out for 5 minutes after 5 failed attempts.".to_string()
                } else {
                    format!("Invalid PIN ({} tries remaining).", remaining)
                },
            };
        }

        let mut g = self.inner.lock().unwrap();
        g.failures.remove(ip);
        let now = now_ms();
        Self::prune_expired_locked(&mut g.sessions, now);

        let mut rng = rand::rngs::OsRng;
        let mut tok_bytes = [0u8; 24];
        rng.fill(&mut tok_bytes);
        let token = hex::encode(tok_bytes);

        let mut id_bytes = [0u8; 6];
        rng.fill(&mut id_bytes);
        let device_id = hex::encode(id_bytes);

        let info = parse_device_info(user_agent);
        g.sessions.retain(|_, old| !(old.ip == ip && old.name == info.name && old.live_count == 0));

        let device = SessionRecord {
            id: device_id.clone(),
            ip: ip.to_string(),
            name: info.name.clone(),
            kind: info.kind,
            connected_at: now,
            last_seen_at: now,
            expires_at: now + SESSION_TTL_MS,
            live_count: 0,
        };
        g.sessions.insert(token.clone(), device);
        drop(g);

        if let Some(ref audit) = self.audit {
            audit.log("login ok", &format!("{} ({})", ip, info.name));
        }

        let cookie = format!(
            "{}={}; HttpOnly; SameSite=Strict; Path=/; Max-Age={}",
            COOKIE_NAME,
            token,
            SESSION_TTL_MS / 1000
        );
        UnlockResult::Ok {
            token,
            device_id,
            cookie,
        }
    }

    pub fn list_devices(&self) -> Vec<DeviceView> {
        let mut g = self.inner.lock().unwrap();
        let now = now_ms();
        Self::prune_expired_locked(&mut g.sessions, now);
        let mut list: Vec<DeviceView> = g
            .sessions
            .values()
            .map(|s| DeviceView {
                id: s.id.clone(),
                ip: s.ip.clone(),
                name: s.name.clone(),
                kind: s.kind.clone(),
                connected_at: s.connected_at,
                last_seen_at: s.last_seen_at,
                active: s.live_count > 0 || now.saturating_sub(s.last_seen_at) < 30_000,
            })
            .collect();
        list.sort_by(|a, b| {
            b.active
                .cmp(&a.active)
                .then_with(|| b.last_seen_at.cmp(&a.last_seen_at))
        });
        list
    }

    pub fn revoke_device(&self, id: &str) -> Option<SessionRecord> {
        let mut g = self.inner.lock().unwrap();
        let token = g
            .sessions
            .iter()
            .find(|(_, s)| s.id == id)
            .map(|(k, _)| k.clone())?;
        let removed = g.sessions.remove(&token)?;
        drop(g);
        if let Some(ref audit) = self.audit {
            audit.log("device disconnected", &format!("{} ({})", removed.ip, removed.name));
        }
        Some(removed)
    }

    pub fn clear_all_sessions(&self) {
        let mut g = self.inner.lock().unwrap();
        g.sessions.clear();
    }
}
