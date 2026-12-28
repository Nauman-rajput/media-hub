use crate::core::config::{atomic_replace, write_private_file};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use url::Url;

const MAX_ITEMS: usize = 16;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentEntry {
    pub url: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub artist: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub thumbnail: String,
    pub host: String,
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub duration: u64,
    pub played_at: u64,
}

fn is_zero_u64(v: &u64) -> bool {
    *v == 0
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RecentSnapshot {
    #[serde(default)]
    pub video: Vec<RecentEntry>,
    #[serde(default)]
    pub audio: Vec<RecentEntry>,
}

pub fn sanitize_entry_value(raw: &Value) -> Option<RecentEntry> {
    let obj = raw.as_object()?;
    let url_str = obj.get("url")?.as_str()?.trim();
    if url_str.is_empty() || url_str.len() > 2048 {
        return None;
    }
    let parsed = Url::parse(url_str).ok()?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return None;
    }
    let host_from_url = parsed.host_str().unwrap_or("").to_string();

    let raw_title = obj
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or(&host_from_url)
        .trim();
    let title: String = if raw_title.is_empty() {
        if host_from_url.is_empty() {
            "Online stream".to_string()
        } else {
            host_from_url.clone()
        }
    } else {
        raw_title.chars().take(240).collect()
    };

    let artist: String = obj
        .get("artist")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .chars()
        .take(160)
        .collect();

    let mut thumbnail = String::new();
    if let Some(ts) = obj.get("thumbnail").and_then(|v| v.as_str()) {
        let t_str = ts.trim();
        if !t_str.is_empty() && t_str.len() <= 2048 {
            if let Ok(tp) = Url::parse(t_str) {
                if tp.scheme() == "http" || tp.scheme() == "https" {
                    thumbnail = t_str.to_string();
                }
            }
        }
    }

    let duration = obj
        .get("duration")
        .and_then(|v| v.as_f64())
        .filter(|&d| d.is_finite() && d > 0.0)
        .map(|d| d.round() as u64)
        .unwrap_or(0);

    let played_at = obj
        .get("playedAt")
        .and_then(|v| v.as_f64())
        .filter(|&d| d.is_finite() && d > 0.0)
        .map(|d| d.round() as u64)
        .unwrap_or_else(now_ms);

    let raw_host = obj
        .get("host")
        .and_then(|v| v.as_str())
        .unwrap_or(&host_from_url)
        .trim();
    let host: String = if raw_host.is_empty() {
        host_from_url
    } else {
        raw_host.chars().take(160).collect()
    };

    Some(RecentEntry {
        url: url_str.to_string(),
        title,
        artist,
        thumbnail,
        host,
        duration,
        played_at,
    })
}

fn dedupe_values(items: &[Value]) -> Vec<RecentEntry> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for item in items {
        if let Some(clean) = sanitize_entry_value(item) {
            if seen.insert(clean.url.clone()) {
                out.push(clean);
                if out.len() >= MAX_ITEMS {
                    break;
                }
            }
        }
    }
    out
}

pub struct RecentStreamStore {
    file_path: Option<PathBuf>,
    data: Mutex<RecentSnapshot>,
}

impl RecentStreamStore {
    pub fn new(base_dir: Option<&Path>) -> Self {
        let file_path = base_dir.map(|d| d.join("recent-streams.json"));
        let data = Self::load(file_path.as_deref());
        Self {
            file_path,
            data: Mutex::new(data),
        }
    }

    fn load(file_path: Option<&Path>) -> RecentSnapshot {
        let Some(fp) = file_path else {
            return RecentSnapshot::default();
        };
        let Ok(raw_text) = fs::read_to_string(fp) else {
            return RecentSnapshot::default();
        };
        let Ok(val) = serde_json::from_str::<Value>(raw_text.trim_start_matches('\u{feff}')) else {
            return RecentSnapshot::default();
        };
        let video = val
            .get("video")
            .and_then(|v| v.as_array())
            .map(|a| dedupe_values(a))
            .unwrap_or_default();
        let audio = val
            .get("audio")
            .and_then(|v| v.as_array())
            .map(|a| dedupe_values(a))
            .unwrap_or_default();
        RecentSnapshot { video, audio }
    }

    fn save_locked(&self, snap: &RecentSnapshot) {
        let Some(ref fp) = self.file_path else {
            return;
        };
        if let Ok(json) = serde_json::to_string_pretty(snap) {
            let tmp = fp.with_extension(format!("json.{}.{}.tmp", std::process::id(), now_ms()));
            if write_private_file(&tmp, json.as_bytes()).is_ok() {
                let _ = atomic_replace(&tmp, fp);
            }
        }
    }

    pub fn get_all(&self) -> RecentSnapshot {
        self.data.lock().unwrap().clone()
    }

    pub fn add(&self, kind: &str, entry: Value) -> bool {
        let mut obj = match entry {
            Value::Object(m) => m,
            _ => return false,
        };
        obj.insert("playedAt".to_string(), Value::from(now_ms()));
        let Some(clean) = sanitize_entry_value(&Value::Object(obj)) else {
            return false;
        };
        let mut data = self.data.lock().unwrap();
        let list = if kind == "audio" {
            &mut data.audio
        } else {
            &mut data.video
        };
        list.retain(|x| x.url != clean.url);
        list.insert(0, clean);
        list.truncate(MAX_ITEMS);
        self.save_locked(&data);
        true
    }

    pub fn merge(&self, kind: &str, items: &[Value]) -> RecentSnapshot {
        let mut data = self.data.lock().unwrap();
        if items.is_empty() {
            return data.clone();
        }
        let list = if kind == "audio" {
            &mut data.audio
        } else {
            &mut data.video
        };
        let mut existing: HashSet<String> = list.iter().map(|x| x.url.clone()).collect();
        let mut changed = false;
        for raw in items {
            if let Some(clean) = sanitize_entry_value(raw) {
                if existing.insert(clean.url.clone()) {
                    list.push(clean);
                    changed = true;
                }
            }
        }
        if changed {
            list.truncate(MAX_ITEMS);
            self.save_locked(&data);
        }
        data.clone()
    }

    pub fn clear(&self, kind: &str) -> RecentSnapshot {
        let mut data = self.data.lock().unwrap();
        match kind {
            "video" => data.video.clear(),
            "audio" => data.audio.clear(),
            _ => {
                data.video.clear();
                data.audio.clear();
            }
        }
        self.save_locked(&data);
        data.clone()
    }
}
