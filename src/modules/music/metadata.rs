use crate::core::config::Config;
use crate::core::tool_manager::{configure_hidden_command, ToolManager};
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::process::Command;

const PROBE_TIMEOUT_MS: u64 = 4000;

#[derive(Debug, Clone)]
pub struct AudioMeta {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
    pub codec: String,
    pub has_audio: bool,
    pub has_video: bool,
}

pub fn fallback_meta_from_filename(file_name: &str) -> (String, String, String) {
    let p = Path::new(file_name);
    let base = p
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .trim();
    let base = if base.is_empty() { "Untitled Track" } else { base };
    if let Some(sep) = base.find(" - ") {
        if sep > 0 && sep + 3 < base.len() {
            return (
                base[sep + 3..].trim().to_string(),
                base[..sep].trim().to_string(),
                String::new(),
            );
        }
    }
    (base.to_string(), "Local music".to_string(), String::new())
}

fn pick_tag(tags: &HashMap<String, String>, keys: &[&str]) -> String {
    for &k in keys {
        for (tk, tv) in tags {
            if tk.eq_ignore_ascii_case(k) {
                let t = tv.trim();
                if !t.is_empty() {
                    return t.chars().take(200).collect();
                }
            }
        }
    }
    String::new()
}

pub struct MetadataProber {
    tool_manager: Arc<ToolManager>,
    cache: Mutex<HashMap<String, AudioMeta>>,
}

impl MetadataProber {
    pub fn new(tool_manager: Arc<ToolManager>) -> Self {
        Self {
            tool_manager,
            cache: Mutex::new(HashMap::new()),
        }
    }

    pub async fn probe_file(
        &self,
        cfg: &Config,
        file_path: &Path,
        name: &str,
        mtime_ms: f64,
        size: u64,
        ext: &str,
    ) -> AudioMeta {
        let cache_key = format!("{}|{}|{}", file_path.display(), mtime_ms, size);
        if let Some(hit) = self.cache.lock().unwrap().get(&cache_key).cloned() {
            return hit;
        }

        let (fb_title, fb_artist, fb_album) = fallback_meta_from_filename(if name.is_empty() {
            file_path.to_str().unwrap_or("")
        } else {
            name
        });

        let fallback = || AudioMeta {
            title: fb_title.clone(),
            artist: fb_artist.clone(),
            album: fb_album.clone(),
            duration: 0.0,
            codec: ext.to_ascii_uppercase(),
            has_audio: true,
            has_video: false,
        };

        let Some(ffprobe) = self.tool_manager.get_paths(cfg).ffprobe else {
            let meta = fallback();
            self.insert_cache(cache_key, meta.clone());
            return meta;
        };

        let mut cmd = Command::new(ffprobe);
        cmd.args(["-v", "quiet", "-print_format", "json", "-show_format", "-show_streams"])
            .arg(file_path)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null());
        configure_hidden_command(&mut cmd);

        let Ok(Ok(output)) = tokio::time::timeout(Duration::from_millis(PROBE_TIMEOUT_MS), cmd.output()).await else {
            let meta = fallback();
            self.insert_cache(cache_key, meta.clone());
            return meta;
        };
        if !output.status.success() {
            let meta = fallback();
            self.insert_cache(cache_key, meta.clone());
            return meta;
        }

        let Ok(parsed) = serde_json::from_slice::<Value>(&output.stdout) else {
            let meta = fallback();
            self.insert_cache(cache_key, meta.clone());
            return meta;
        };

        let streams = parsed
            .get("streams")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let audio_stream = streams
            .iter()
            .find(|s| s.get("codec_type").and_then(|v| v.as_str()) == Some("audio"));
        let real_video_stream = streams.iter().find(|s| {
            s.get("codec_type").and_then(|v| v.as_str()) == Some("video")
                && s.get("disposition")
                    .and_then(|d| d.get("attached_pic"))
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0)
                    == 0
        });

        let mut tags = HashMap::new();
        if let Some(stags) = audio_stream.and_then(|s| s.get("tags")).and_then(|t| t.as_object()) {
            for (k, v) in stags {
                if let Some(s) = v.as_str() {
                    tags.insert(k.clone(), s.to_string());
                }
            }
        }
        if let Some(ftags) = parsed.get("format").and_then(|f| f.get("tags")).and_then(|t| t.as_object()) {
            for (k, v) in ftags {
                if let Some(s) = v.as_str() {
                    tags.insert(k.clone(), s.to_string());
                }
            }
        }

        let title = {
            let t = pick_tag(&tags, &["title"]);
            if t.is_empty() { fb_title } else { t }
        };
        let artist = {
            let a = pick_tag(&tags, &["artist", "album_artist", "author", "composer"]);
            if a.is_empty() { fb_artist } else { a }
        };
        let album = pick_tag(&tags, &["album"]);

        let raw_dur = parsed
            .get("format")
            .and_then(|f| f.get("duration"))
            .and_then(|v| v.as_str().and_then(|s| s.parse::<f64>().ok()).or_else(|| v.as_f64()))
            .or_else(|| {
                audio_stream
                    .and_then(|s| s.get("duration"))
                    .and_then(|v| v.as_str().and_then(|s| s.parse::<f64>().ok()).or_else(|| v.as_f64()))
            })
            .unwrap_or(0.0);
        let duration = if raw_dur.is_finite() && raw_dur > 0.0 {
            (raw_dur * 10.0).round() / 10.0
        } else {
            0.0
        };

        let raw_codec = audio_stream
            .and_then(|s| s.get("codec_name"))
            .and_then(|v| v.as_str())
            .unwrap_or(ext)
            .to_ascii_lowercase();
        let codec = if raw_codec.starts_with("pcm_") {
            "WAV".to_string()
        } else if raw_codec == "vorbis" {
            "OGG".to_string()
        } else {
            let base = if !raw_codec.is_empty() {
                raw_codec.as_str()
            } else if !ext.is_empty() {
                ext
            } else {
                "AUDIO"
            };
            base.to_ascii_uppercase().chars().take(12).collect()
        };

        let meta = AudioMeta {
            title,
            artist,
            album,
            duration,
            codec,
            has_audio: audio_stream.is_some(),
            has_video: real_video_stream.is_some(),
        };
        self.insert_cache(cache_key, meta.clone());
        meta
    }

    fn insert_cache(&self, key: String, meta: AudioMeta) {
        let mut g = self.cache.lock().unwrap();
        if g.len() > 4000 {
            g.clear();
        }
        g.insert(key, meta);
    }
}
