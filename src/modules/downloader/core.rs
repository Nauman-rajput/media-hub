use crate::core::config::{atomic_replace, resolve_relative, write_private_file, Config};
use crate::core::http::{canonicalize_clean, ext_with_dot, is_strictly_inside, relative_posix};
use crate::core::net::assert_safe_url;
use crate::core::tool_manager::{configure_hidden_command, find_on_path, resolve_js_runtime, resolve_ytdlp_cookie_args};
use crate::modules::bridge::remote_stream::{format_youtube_auth_error, is_youtube_bot_error, is_youtube_url};
use once_cell::sync::Lazy;
use rand::Rng;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::AsyncReadExt;
use tokio::process::Command;

const VIDEO_CONTAINERS: &[&str] = &["mkv", "mp4", "webm"];
const AUDIO_CONTAINERS: &[&str] = &["mp3", "m4a", "opus", "flac", "wav"];
const EMBED_THUMB_CONTAINERS: &[&str] = &["mkv", "mp4", "mp3", "m4a", "opus", "flac"];
const QUALITY_HEIGHTS: &[&str] = &["2160", "1440", "1080", "720", "480", "360", "240", "144"];
const THUMB_EXT_ORDER: &[&str] = &[".jpg", ".jpeg", ".png", ".webp"];
const MAX_HISTORY_ITEMS: usize = 120;
const MAX_LOG_LINES: usize = 80;

static MEDIA_EXT_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\.(mp4|m4v|webm|ogv|mov|mkv|avi|wmv|flv|ts|m2ts|mpg|mpeg|3gp|mp3|m4a|aac|opus|ogg|wav|flac)$").unwrap()
});
static SAFE_FORMAT_ID_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^[A-Za-z0-9_+./-]{1,64}$").unwrap());
static SAFE_SUBLANG_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^[A-Za-z0-9_.,*-]{1,40}$").unwrap());
static PLAYLIST_ITEMS_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^[0-9,\-: ]{1,60}$").unwrap());

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn clean_input_url(raw_url: &str) -> String {
    let text = raw_url.trim();
    if (text.starts_with('"') && text.ends_with('"')) || (text.starts_with('\'') && text.ends_with('\'')) {
        if text.len() >= 2 {
            return text[1..text.len() - 1].trim().to_string();
        }
    }
    text.to_string()
}

pub async fn assert_safe_download_url(raw_url: &str) -> Result<url::Url, String> {
    let cleaned = clean_input_url(raw_url);
    match assert_safe_url(&cleaned).await {
        Ok(v) => Ok(v.parsed),
        Err(msg) => {
            let low = msg.to_ascii_lowercase();
            if low.contains("could not resolve") {
                Err("Could not resolve that website address.".to_string())
            } else if low.contains("only http") {
                Err("Only http:// and https:// URLs are supported.".to_string())
            } else if low.contains("valid http") {
                Err("Enter a valid http:// or https:// video URL.".to_string())
            } else {
                Err("Local or private network URLs cannot be downloaded.".to_string())
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct ResolvedTools {
    pub ytdlp: String,
    pub ffmpeg: String,
    pub ffprobe: String,
    pub js_runtime: Option<String>,
}

pub fn resolve_tools(cfg: &Config, base_dir: &Path) -> ResolvedTools {
    let suffix = if cfg!(windows) { ".exe" } else { "" };
    let mut candidate_dirs: Vec<PathBuf> = Vec::new();
    if !cfg.tools_folder.trim().is_empty() {
        candidate_dirs.push(resolve_relative(base_dir, &cfg.tools_folder));
    }
    candidate_dirs.push(base_dir.join("ffmpeg"));
    candidate_dirs.push(resolve_relative(base_dir, "../ffmpeg"));
    candidate_dirs.push(resolve_relative(base_dir, "../../ffmpeg"));

    let resolve_one = |name: &str| -> String {
        let env_key = format!(
            "{}_PATH",
            name.to_ascii_uppercase()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect::<String>()
        );
        if let Ok(v) = std::env::var(&env_key) {
            if !v.is_empty() && Path::new(&v).exists() {
                return v;
            }
        }
        for dir in &candidate_dirs {
            let bin = dir.join(format!("{}{}", name, suffix));
            if bin.exists() {
                return bin.to_string_lossy().to_string();
            }
            if !suffix.is_empty() {
                let bare = dir.join(name);
                if bare.exists() {
                    return bare.to_string_lossy().to_string();
                }
            }
        }
        if let Some(on_path) = find_on_path(name) {
            return on_path;
        }
        format!("{}{}", name, suffix)
    };

    ResolvedTools {
        ytdlp: resolve_one("yt-dlp"),
        ffmpeg: resolve_one("ffmpeg"),
        ffprobe: resolve_one("ffprobe"),
        js_runtime: resolve_js_runtime(cfg, base_dir),
    }
}

pub fn sanitize_subfolder(raw: &str) -> Result<String, String> {
    let clean = raw.trim().replace('\\', "/");
    if clean.is_empty() {
        return Ok(String::new());
    }
    let mut segments = Vec::new();
    for seg in clean.split('/').filter(|s| !s.is_empty()) {
        if seg == "."
            || seg == ".."
            || seg.chars().any(|c| matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') || (c as u32) <= 0x1f)
        {
            return Err("Subfolder contains invalid characters.".to_string());
        }
        segments.push(seg);
    }
    Ok(segments.join(std::path::MAIN_SEPARATOR_STR))
}

pub fn sanitize_filename_base(raw: &str) -> String {
    let replaced: String = raw
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || (c as u32) <= 0x1f {
                '_'
            } else {
                c
            }
        })
        .collect();
    let collapsed = replaced.split_whitespace().collect::<Vec<_>>().join(" ");
    let truncated: String = collapsed.chars().take(140).collect();
    truncated.trim_end_matches('.').to_string()
}

pub fn resolve_target_folder(download_root: &Path, subfolder: &str) -> Result<PathBuf, String> {
    let safe_sub = sanitize_subfolder(subfolder)?;
    if safe_sub.is_empty() {
        Ok(download_root.to_path_buf())
    } else {
        Ok(download_root.join(safe_sub))
    }
}

#[derive(Debug, Clone)]
pub struct NormalizedJobOptions {
    pub mode: String,
    pub container: String,
    pub quality: String,
    pub format_id: String,
    pub subtitles: bool,
    pub sub_langs: String,
    pub save_thumbnail: bool,
    pub embed_thumbnail: bool,
    pub playlist: bool,
    pub playlist_items: String,
    pub subfolder: String,
    pub custom_filename: String,
}

pub fn normalize_job_options(input: &Value) -> Result<NormalizedJobOptions, String> {
    let mode = if input.get("mode").and_then(|v| v.as_str()) == Some("audio") {
        "audio".to_string()
    } else {
        "video".to_string()
    };
    let default_container = if mode == "audio" { "mp3" } else { "mkv" };
    let mut container = input
        .get("container")
        .and_then(|v| v.as_str())
        .unwrap_or(default_container)
        .trim()
        .to_ascii_lowercase();
    if mode == "audio" && !AUDIO_CONTAINERS.contains(&container.as_str()) {
        container = "mp3".to_string();
    }
    if mode == "video" && !VIDEO_CONTAINERS.contains(&container.as_str()) {
        container = "mkv".to_string();
    }

    let mut quality = input
        .get("quality")
        .and_then(|v| v.as_str())
        .unwrap_or("best")
        .trim()
        .to_ascii_lowercase();
    if quality != "best" && !QUALITY_HEIGHTS.contains(&quality.as_str()) {
        quality = "best".to_string();
    }

    let mut format_id = String::new();
    if let Some(fid) = input.get("formatId").and_then(|v| v.as_str()) {
        let cand = fid.trim();
        if !cand.is_empty() {
            if !SAFE_FORMAT_ID_RE.is_match(cand) {
                return Err("Invalid format selector.".to_string());
            }
            format_id = cand.to_string();
        }
    }

    let subtitles = input.get("subtitles").and_then(|v| v.as_bool()).unwrap_or(false);
    let save_thumbnail = input
        .get("saveThumbnail")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let embed_thumbnail = match input.get("embedThumbnail").and_then(|v| v.as_bool()) {
        Some(v) => v,
        None => mode == "audio" && EMBED_THUMB_CONTAINERS.contains(&container.as_str()),
    };

    let playlist = input.get("playlist").and_then(|v| v.as_bool()).unwrap_or(false);
    let mut playlist_items = String::new();
    if playlist {
        if let Some(items) = input.get("playlistItems").and_then(|v| v.as_str()) {
            let trimmed = items.trim();
            if !trimmed.is_empty() {
                if !PLAYLIST_ITEMS_RE.is_match(trimmed) {
                    return Err("Playlist items must use numbers, commas, or ranges like 1-5.".to_string());
                }
                playlist_items = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
            }
        }
    }

    let sub_langs = input
        .get("subLangs")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| SAFE_SUBLANG_RE.is_match(s))
        .unwrap_or("en.*,en")
        .to_string();

    let subfolder = sanitize_subfolder(input.get("subfolder").and_then(|v| v.as_str()).unwrap_or(""))?;
    let custom_filename = sanitize_filename_base(input.get("customFilename").and_then(|v| v.as_str()).unwrap_or(""));

    Ok(NormalizedJobOptions {
        mode,
        container,
        quality,
        format_id,
        subtitles,
        sub_langs,
        save_thumbnail,
        embed_thumbnail,
        playlist,
        playlist_items,
        subfolder,
        custom_filename,
    })
}

pub fn build_format_selector(mode: &str, container: &str, quality: &str, format_id: &str) -> String {
    if !format_id.is_empty() {
        return format_id.to_string();
    }
    if mode == "audio" {
        return "bestaudio/best".to_string();
    }
    if !QUALITY_HEIGHTS.contains(&quality) {
        return if container == "mp4" {
            "bv*[ext=mp4]+ba[ext=m4a]/bv*+ba/b".to_string()
        } else {
            "bv*+ba/b".to_string()
        };
    }
    if container == "mp4" {
        format!(
            "bv*[height<={}][ext=mp4]+ba[ext=m4a]/bv*[height<={}]+ba/b[height<={}]/b",
            quality, quality, quality
        )
    } else {
        format!("bv*[height<={}]+ba/b[height<={}]/b", quality, quality)
    }
}

pub fn build_ytdlp_args(
    job: &DownloadJob,
    target_folder: &Path,
    tools: &ResolvedTools,
    thumb_folder: Option<&Path>,
    extra_args: &[&str],
) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "--ignore-config".into(),
        "--newline".into(),
        "--progress".into(),
        "--no-warnings".into(),
    ];

    let has_ffmpeg = !tools.ffmpeg.is_empty() && Path::new(&tools.ffmpeg).exists();
    if has_ffmpeg {
        args.push("--ffmpeg-location".into());
        args.push(tools.ffmpeg.clone());
    }
    if let Some(ref js) = tools.js_runtime {
        args.push("--js-runtimes".into());
        args.push(js.clone());
    }

    if job.playlist {
        args.push("--yes-playlist".into());
        if !job.playlist_items.is_empty() {
            args.push("--playlist-items".into());
            args.push(job.playlist_items.clone());
        }
    } else {
        args.push("--no-playlist".into());
    }

    let fmt = build_format_selector(&job.mode, &job.container, &job.quality, &job.format_id);
    args.push("-f".into());
    args.push(fmt);

    if job.mode == "audio" {
        args.extend([
            "-x".into(),
            "--audio-format".into(),
            job.container.clone(),
            "--audio-quality".into(),
            "0".into(),
            "--add-metadata".into(),
        ]);
    } else {
        args.push("--merge-output-format".into());
        args.push(job.container.clone());
    }

    if job.subtitles && job.mode == "video" {
        args.extend([
            "--write-subs".into(),
            "--write-auto-subs".into(),
            "--sub-langs".into(),
            job.sub_langs.clone(),
        ]);
        if job.container == "mkv" || job.container == "mp4" {
            args.push("--embed-subs".into());
        }
    }

    if job.save_thumbnail {
        args.push("--write-thumbnail".into());
        if has_ffmpeg {
            args.push("--convert-thumbnails".into());
            args.push("jpg".into());
        }
    }

    if job.embed_thumbnail && EMBED_THUMB_CONTAINERS.contains(&job.container.as_str()) {
        args.push("--embed-thumbnail".into());
    }

    args.push("-P".into());
    args.push(target_folder.to_string_lossy().to_string());
    if job.save_thumbnail {
        if let Some(tf) = thumb_folder {
            if tf != target_folder {
                args.push("-P".into());
                args.push(format!("thumbnail:{}", tf.to_string_lossy()));
            }
        }
    }

    if !job.custom_filename.is_empty() && !job.playlist {
        args.push("-o".into());
        args.push(format!("{}.%(ext)s", job.custom_filename));
    } else if job.playlist {
        args.push("-o".into());
        args.push("%(playlist_title,title).80B/%(playlist_index)02d - %(title).140B [%(id)s].%(ext)s".into());
    } else {
        args.push("-o".into());
        args.push("%(title).160B [%(id)s].%(ext)s".into());
    }

    args.push("--print".into());
    args.push("after_move:YT_DL_FILE:%(filepath)s".into());
    for a in extra_args {
        args.push((*a).to_string());
    }
    args.push("--".into());
    args.push(job.url.clone());
    args
}

pub enum ParsedLine {
    FinalFile(String),
    Progress { percent: f64, total_size: String, speed: String, eta: String },
    PlaylistItem { current: u32, total: u32 },
    AlreadyDownloaded(String),
    Destination(String),
    Merging(String),
    Converting(String),
    PostProcess,
    Error(String),
}

pub fn parse_ytdlp_line(line: &str) -> Option<ParsedLine> {
    let text = line.trim();
    if text.is_empty() {
        return None;
    }
    if let Some(rest) = text.strip_prefix("YT_DL_FILE:") {
        return Some(ParsedLine::FinalFile(rest.trim().to_string()));
    }

    static DL_RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)^\[download\]\s+(\d+(?:\.\d+)?)%\s+of\s+~?\s*(\S+)(?:\s+at\s+(\S+))?(?:\s+ETA\s+(\S+))?").unwrap()
    });
    if let Some(c) = DL_RE.captures(text) {
        let percent = c[1].parse::<f64>().unwrap_or(0.0).clamp(0.0, 100.0);
        let total_size = c.get(2).map(|m| m.as_str().to_string()).unwrap_or_default();
        let speed = c
            .get(3)
            .map(|m| m.as_str())
            .filter(|s| *s != "Unknown")
            .unwrap_or("")
            .to_string();
        let eta = c
            .get(4)
            .map(|m| m.as_str())
            .filter(|s| *s != "Unknown")
            .unwrap_or("")
            .to_string();
        return Some(ParsedLine::Progress { percent, total_size, speed, eta });
    }

    static DONE_RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)^\[download\]\s+100%\s+of\s+~?\s*(\S+)\s+in\s+(\S+)").unwrap()
    });
    if let Some(c) = DONE_RE.captures(text) {
        return Some(ParsedLine::Progress {
            percent: 100.0,
            total_size: c[1].to_string(),
            speed: String::new(),
            eta: "00:00".to_string(),
        });
    }

    static ITEM_RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)^\[download\]\s+Downloading item\s+(\d+)\s+of\s+(\d+)").unwrap()
    });
    if let Some(c) = ITEM_RE.captures(text) {
        return Some(ParsedLine::PlaylistItem {
            current: c[1].parse().unwrap_or(0),
            total: c[2].parse().unwrap_or(0),
        });
    }

    static ALREADY_RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)^\[download\]\s+(.+?)\s+has already been downloaded").unwrap()
    });
    if let Some(c) = ALREADY_RE.captures(text) {
        return Some(ParsedLine::AlreadyDownloaded(c[1].trim().to_string()));
    }

    static DEST_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)^\[download\]\s+Destination:\s+(.+)$").unwrap());
    if let Some(c) = DEST_RE.captures(text) {
        return Some(ParsedLine::Destination(c[1].trim().to_string()));
    }

    static MERGE_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r#"(?i)^\[Merger\]\s+Merging formats into\s+"(.+)"$"#).unwrap());
    if let Some(c) = MERGE_RE.captures(text) {
        return Some(ParsedLine::Merging(c[1].trim().to_string()));
    }

    static EXTRACT_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)^\[ExtractAudio\]\s+Destination:\s+(.+)$").unwrap());
    if let Some(c) = EXTRACT_RE.captures(text) {
        return Some(ParsedLine::Converting(c[1].trim().to_string()));
    }

    static PP_RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)^\[(?:EmbedThumbnail|EmbedSubtitle|Metadata|ThumbnailsConvertor)\]").unwrap()
    });
    if PP_RE.is_match(text) {
        return Some(ParsedLine::PostProcess);
    }

    static ERR_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)^ERROR:\s*(.*)$").unwrap());
    if let Some(c) = ERR_RE.captures(text) {
        return Some(ParsedLine::Error(c[1].to_string()));
    }

    None
}

pub fn format_duration(seconds: f64) -> String {
    if !seconds.is_finite() || seconds <= 0.0 {
        return String::new();
    }
    let total = seconds.floor() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{}:{:02}:{:02}", h, m, s)
    } else {
        format!("{}:{:02}", m, s)
    }
}

pub fn summarize_metadata(raw: &Value) -> Result<Value, String> {
    if !raw.is_object() {
        return Err("Could not parse video metadata.".to_string());
    }
    let is_playlist = raw.get("_type").and_then(|v| v.as_str()) == Some("playlist")
        && raw.get("entries").and_then(|v| v.as_array()).is_some();

    if is_playlist {
        let raw_entries = raw.get("entries").and_then(|v| v.as_array()).unwrap();
        let mut entries = Vec::new();
        for (idx, entry) in raw_entries.iter().filter(|e| e.is_object()).take(100).enumerate() {
            let dur = entry.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let thumb = entry
                .get("thumbnail")
                .and_then(|v| v.as_str())
                .map(String::from)
                .or_else(|| {
                    entry
                        .get("thumbnails")
                        .and_then(|v| v.as_array())
                        .and_then(|a| a.last())
                        .and_then(|t| t.get("url"))
                        .and_then(|u| u.as_str())
                        .map(String::from)
                })
                .unwrap_or_default();
            entries.push(json!({
                "index": entry.get("playlist_index").and_then(|v| v.as_u64()).unwrap_or((idx + 1) as u64),
                "id": entry.get("id").and_then(|v| v.as_str()).unwrap_or(""),
                "title": entry.get("title").and_then(|v| v.as_str()).unwrap_or(&format!("Item {}", idx + 1)),
                "duration": dur,
                "durationString": entry.get("duration_string").and_then(|v| v.as_str()).map(String::from).unwrap_or_else(|| format_duration(dur)),
                "url": entry.get("webpage_url").or_else(|| entry.get("url")).and_then(|v| v.as_str()).unwrap_or(""),
                "thumbnail": thumb,
            }));
        }
        let first_thumb = entries
            .first()
            .and_then(|e| e.get("thumbnail"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        return Ok(json!({
            "isPlaylist": true,
            "id": raw.get("id").and_then(|v| v.as_str()).unwrap_or(""),
            "title": raw.get("title").and_then(|v| v.as_str()).unwrap_or("Playlist"),
            "uploader": raw.get("uploader").or_else(|| raw.get("channel")).and_then(|v| v.as_str()).unwrap_or(""),
            "extractor": raw.get("extractor_key").or_else(|| raw.get("extractor")).and_then(|v| v.as_str()).unwrap_or(""),
            "webpageUrl": raw.get("webpage_url").and_then(|v| v.as_str()).unwrap_or(""),
            "thumbnail": first_thumb,
            "entryCount": raw.get("playlist_count").and_then(|v| v.as_u64()).unwrap_or(raw_entries.len() as u64),
            "entries": entries,
            "qualities": [
                { "height": 2160, "label": "2160p (4K)" },
                { "height": 1440, "label": "1440p (2K)" },
                { "height": 1080, "label": "1080p (Full HD)" },
                { "height": 720, "label": "720p (HD)" },
                { "height": 480, "label": "480p" },
                { "height": 360, "label": "360p" },
            ],
            "subtitles": [],
        }));
    }

    let formats = raw
        .get("formats")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let mut best_audio_bytes: u64 = 0;
    let mut best_audio_abr: f64 = 0.0;
    for fmt in &formats {
        if fmt.get("vcodec").and_then(|v| v.as_str()) == Some("none") {
            let ac = fmt.get("acodec").and_then(|v| v.as_str()).unwrap_or("");
            if !ac.is_empty() && ac != "none" {
                let sz = fmt
                    .get("filesize")
                    .or_else(|| fmt.get("filesize_approx"))
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                let abr = fmt
                    .get("abr")
                    .or_else(|| fmt.get("tbr"))
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0);
                if abr >= best_audio_abr {
                    best_audio_abr = abr;
                    if sz > best_audio_bytes {
                        best_audio_bytes = sz;
                    }
                }
            }
        }
    }

    struct QEntry {
        height: u64,
        label: String,
        fps: Option<u64>,
        vcodec: String,
        ext: String,
        estimated_bytes: u64,
        tbr: f64,
        format_id: String,
    }
    let mut height_map: HashMap<u64, QEntry> = HashMap::new();
    for fmt in &formats {
        if fmt.get("vcodec").and_then(|v| v.as_str()) == Some("none") {
            continue;
        }
        let Some(h) = fmt.get("height").and_then(|v| v.as_u64()) else { continue };
        if h < 144 {
            continue;
        }
        let sz = fmt
            .get("filesize")
            .or_else(|| fmt.get("filesize_approx"))
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let ac = fmt.get("acodec").and_then(|v| v.as_str()).unwrap_or("");
        let has_audio = !ac.is_empty() && ac != "none";
        let est_total = if sz > 0 {
            if has_audio { sz } else { sz + best_audio_bytes }
        } else {
            0
        };
        let fps = fmt.get("fps").and_then(|v| v.as_f64()).map(|f| f.round() as u64).filter(|&f| f > 0);
        let tbr = fmt.get("tbr").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let replace = match height_map.get(&h) {
            None => true,
            Some(prev) => tbr > prev.tbr || est_total > prev.estimated_bytes,
        };
        if replace {
            let label = if h >= 2160 {
                format!("{}p (4K)", h)
            } else if h >= 1440 {
                format!("{}p (2K)", h)
            } else if h == 1080 {
                "1080p (Full HD)".to_string()
            } else if h == 720 {
                "720p (HD)".to_string()
            } else {
                format!("{}p", h)
            };
            let fid_raw = fmt.get("format_id").and_then(|v| v.as_str()).unwrap_or("");
            let format_id = if !has_audio && !fid_raw.is_empty() {
                format!("{}+ba/b[height<={}]", fid_raw, h)
            } else {
                fid_raw.to_string()
            };
            height_map.insert(
                h,
                QEntry {
                    height: h,
                    label,
                    fps,
                    vcodec: fmt
                        .get("vcodec")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .split('.')
                        .next()
                        .unwrap_or("")
                        .to_string(),
                    ext: fmt.get("ext").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    estimated_bytes: est_total,
                    tbr,
                    format_id,
                },
            );
        }
    }

    let mut q_vals: Vec<QEntry> = height_map.into_values().collect();
    q_vals.sort_by(|a, b| b.height.cmp(&a.height));
    let qualities: Vec<Value> = q_vals
        .into_iter()
        .map(|q| {
            json!({
                "height": q.height,
                "label": q.label,
                "fps": q.fps,
                "vcodec": q.vcodec,
                "ext": q.ext,
                "estimatedBytes": q.estimated_bytes,
                "tbr": q.tbr,
                "formatId": q.format_id,
            })
        })
        .collect();

    let mut sub_keys: Vec<String> = Vec::new();
    for field in ["subtitles", "automatic_captions"] {
        if let Some(obj) = raw.get(field).and_then(|v| v.as_object()) {
            for k in obj.keys() {
                if !k.is_empty() && k != "live_chat" && !sub_keys.contains(k) {
                    sub_keys.push(k.clone());
                }
            }
        }
    }
    sub_keys.truncate(25);

    let dur = raw.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let thumb = raw
        .get("thumbnail")
        .and_then(|v| v.as_str())
        .map(String::from)
        .or_else(|| {
            raw.get("thumbnails")
                .and_then(|v| v.as_array())
                .and_then(|a| a.last())
                .and_then(|t| t.get("url"))
                .and_then(|u| u.as_str())
                .map(String::from)
        })
        .unwrap_or_default();

    let has_audio = best_audio_abr > 0.0
        || formats.iter().any(|f| {
            let ac = f.get("acodec").and_then(|v| v.as_str()).unwrap_or("");
            !ac.is_empty() && ac != "none"
        });

    Ok(json!({
        "isPlaylist": false,
        "id": raw.get("id").and_then(|v| v.as_str()).unwrap_or(""),
        "title": raw.get("title").and_then(|v| v.as_str()).unwrap_or("Untitled video"),
        "uploader": raw.get("uploader").or_else(|| raw.get("channel")).and_then(|v| v.as_str()).unwrap_or(""),
        "duration": dur,
        "durationString": raw.get("duration_string").and_then(|v| v.as_str()).map(String::from).unwrap_or_else(|| format_duration(dur)),
        "thumbnail": thumb,
        "webpageUrl": raw.get("webpage_url").and_then(|v| v.as_str()).unwrap_or(""),
        "extractor": raw.get("extractor_key").or_else(|| raw.get("extractor")).and_then(|v| v.as_str()).unwrap_or(""),
        "viewCount": raw.get("view_count").and_then(|v| v.as_u64()).unwrap_or(0),
        "qualities": qualities,
        "hasAudio": has_audio,
        "bestAudioSize": best_audio_bytes,
        "subtitles": sub_keys,
    }))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadJob {
    pub id: String,
    pub url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub thumbnail: String,
    #[serde(default)]
    pub uploader: String,
    #[serde(default)]
    pub duration_string: String,
    #[serde(default = "default_video")]
    pub mode: String,
    #[serde(default = "default_mkv")]
    pub container: String,
    #[serde(default = "default_best")]
    pub quality: String,
    #[serde(default)]
    pub format_id: String,
    #[serde(default)]
    pub subtitles: bool,
    #[serde(default = "default_sublangs")]
    pub sub_langs: String,
    #[serde(default = "default_true")]
    pub save_thumbnail: bool,
    #[serde(default)]
    pub embed_thumbnail: bool,
    #[serde(default)]
    pub playlist: bool,
    #[serde(default)]
    pub playlist_items: String,
    #[serde(default)]
    pub subfolder: String,
    #[serde(default)]
    pub custom_filename: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub phase: String,
    #[serde(default)]
    pub percent: f64,
    #[serde(default)]
    pub total_size: String,
    #[serde(default)]
    pub speed: String,
    #[serde(default)]
    pub eta: String,
    #[serde(default)]
    pub playlist_progress: String,
    #[serde(default)]
    pub output_file: String,
    #[serde(default)]
    pub relative_path: String,
    #[serde(default)]
    pub error: String,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub completed_at: u64,
    #[serde(default)]
    pub logs: Vec<String>,
}

fn default_video() -> String { "video".to_string() }
fn default_mkv() -> String { "mkv".to_string() }
fn default_best() -> String { "best".to_string() }
fn default_sublangs() -> String { "en.*,en".to_string() }
fn default_true() -> bool { true }

impl DownloadJob {
    fn append_log(&mut self, line: &str) {
        let clean: String = line
            .chars()
            .filter(|&c| c != '\r' && c != '\x7f' && !((c as u32) <= 0x1f && c != '\t' && c != '\n'))
            .collect();
        let trimmed = clean.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        self.logs.push(trimmed);
        if self.logs.len() > MAX_LOG_LINES {
            let excess = self.logs.len() - MAX_LOG_LINES;
            self.logs.drain(..excess);
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadedFileItem {
    pub name: String,
    pub relative_path: String,
    pub size: u64,
    pub mtime_ms: f64,
    pub ext: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumbnail_path: Option<String>,
}

pub enum DownloadEvent {
    Job(DownloadJob),
    Removed(String),
}

pub type EventCallback = Arc<dyn Fn(DownloadEvent) + Send + Sync>;

pub struct DownloadManager {
    base_dir: PathBuf,
    history_file: PathBuf,
    get_config: Arc<dyn Fn() -> Config + Send + Sync>,
    jobs: Mutex<HashMap<String, DownloadJob>>,
    child_pids: Mutex<HashMap<String, u32>>,
    on_event: Mutex<Option<EventCallback>>,
}

impl DownloadManager {
    pub fn new(
        base_dir: PathBuf,
        history_file: PathBuf,
        get_config: Arc<dyn Fn() -> Config + Send + Sync>,
    ) -> Arc<Self> {
        let mgr = Arc::new(Self {
            base_dir,
            history_file,
            get_config,
            jobs: Mutex::new(HashMap::new()),
            child_pids: Mutex::new(HashMap::new()),
            on_event: Mutex::new(None),
        });
        mgr.load_history_sync();
        mgr
    }

    pub fn set_event_callback(&self, cb: EventCallback) {
        *self.on_event.lock().unwrap() = Some(cb);
    }

    fn emit(&self, ev: DownloadEvent) {
        let cb = self.on_event.lock().unwrap().clone();
        if let Some(f) = cb {
            f(ev);
        }
    }

    fn load_history_sync(&self) {
        let Ok(raw) = fs::read_to_string(&self.history_file) else {
            return;
        };
        let Ok(val) = serde_json::from_str::<Value>(raw.trim_start_matches('\u{feff}')) else {
            return;
        };
        let Some(arr) = val.get("jobs").and_then(|v| v.as_array()) else {
            return;
        };
        let mut jobs = self.jobs.lock().unwrap();
        for item in arr.iter().take(MAX_HISTORY_ITEMS) {
            let Ok(mut job) = serde_json::from_value::<DownloadJob>(item.clone()) else {
                continue;
            };
            if job.id.is_empty() || job.url.is_empty() {
                continue;
            }
            if matches!(
                job.status.as_str(),
                "queued" | "fetching" | "downloading" | "merging" | "converting"
            ) {
                job.status = "cancelled".to_string();
                if job.error.is_empty() {
                    job.error = "Interrupted when server stopped.".to_string();
                }
            }
            job.speed.clear();
            job.eta.clear();
            if job.logs.len() > MAX_LOG_LINES {
                let excess = job.logs.len() - MAX_LOG_LINES;
                job.logs.drain(..excess);
            }
            jobs.insert(job.id.clone(), job);
        }
    }

    pub fn list_jobs(&self) -> Vec<DownloadJob> {
        let mut list: Vec<DownloadJob> = self.jobs.lock().unwrap().values().cloned().collect();
        list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        list
    }

    fn persist_history(&self) {
        let mut snap = self.list_jobs();
        snap.truncate(MAX_HISTORY_ITEMS);
        for j in &mut snap {
            if j.logs.len() > 25 {
                let start = j.logs.len() - 25;
                j.logs = j.logs[start..].to_vec();
            }
        }
        let payload = json!({ "version": 1, "jobs": snap });
        if let Ok(text) = serde_json::to_string_pretty(&payload) {
            let tmp = self.history_file.with_extension(format!("json.{}.{}.tmp", std::process::id(), now_ms()));
            if write_private_file(&tmp, text.as_bytes()).is_ok() {
                let _ = atomic_replace(&tmp, &self.history_file);
            }
        }
    }

    pub fn get_download_root(&self, mode: &str) -> PathBuf {
        let cfg = (self.get_config)();
        if mode == "audio" {
            let audio_dir = if !cfg.audio_download_folder.trim().is_empty() {
                &cfg.audio_download_folder
            } else {
                &cfg.music_folder
            };
            if !audio_dir.trim().is_empty() {
                return resolve_relative(&self.base_dir, audio_dir);
            }
        }
        let dl = if cfg.download_folder.trim().is_empty() {
            "./Videos"
        } else {
            &cfg.download_folder
        };
        resolve_relative(&self.base_dir, dl)
    }

    pub fn get_thumbnail_root(&self) -> PathBuf {
        let cfg = (self.get_config)();
        if !cfg.thumbnail_folder.trim().is_empty() {
            return resolve_relative(&self.base_dir, &cfg.thumbnail_folder);
        }
        self.get_download_root("video")
    }

    pub async fn inspect(&self, raw_url: &str, allow_playlist: bool) -> Result<Value, String> {
        let parsed = assert_safe_download_url(raw_url).await?;
        let cfg = (self.get_config)();
        let tools = resolve_tools(&cfg, &self.base_dir);
        let cookie_args = resolve_ytdlp_cookie_args(&cfg, &self.base_dir);
        let url_str = parsed.to_string();

        let mut base_args: Vec<String> = vec![
            "--ignore-config".into(),
            "--dump-single-json".into(),
            "--no-warnings".into(),
            "--no-update".into(),
            "--socket-timeout".into(), "12".into(),
            "--skip-download".into(),
            if allow_playlist { "--flat-playlist".into() } else { "--no-playlist".into() },
        ];
        if let Some(ref js) = tools.js_runtime {
            base_args.push("--js-runtimes".into());
            base_args.push(js.clone());
        }
        base_args.extend(cookie_args.iter().cloned());

        let run_once = |extra: &[&str]| {
            let ytdlp = tools.ytdlp.clone();
            let mut args = base_args.clone();
            for a in extra {
                args.push((*a).to_string());
            }
            args.push("--".into());
            args.push(url_str.clone());
            async move {
                let mut cmd = Command::new(&ytdlp);
                cmd.args(&args)
                    .env("PYTHONUTF8", "1")
                    .env("PYTHONIOENCODING", "utf-8")
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::piped());
                configure_hidden_command(&mut cmd);
                let out = tokio::time::timeout(Duration::from_secs(45), cmd.output())
                    .await
                    .map_err(|_| "Inspection timed out.".to_string())?
                    .map_err(|e| format!("Could not run yt-dlp: {}", e))?;
                if !out.status.success() {
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    let err_msg = stderr.trim().lines().last().unwrap_or("Could not inspect video URL.");
                    return Err(err_msg.to_string());
                }
                let val: Value = serde_json::from_slice(&out.stdout)
                    .map_err(|_| "yt-dlp returned invalid metadata JSON.".to_string())?;
                summarize_metadata(&val)
            }
        };

        let is_yt = is_youtube_url(&url_str);
        let initial_extra: &[&str] = if is_yt && cookie_args.is_empty() {
            &["--extractor-args", "youtube:player_client=default,web_embedded"]
        } else {
            &[]
        };

        match run_once(initial_extra).await {
            Ok(v) => Ok(v),
            Err(first_err) => {
                if is_yt {
                    if cookie_args.is_empty() {
                        for clients in [
                            "youtube:player_client=web_embedded,android_vr",
                            "youtube:player_client=web_embedded",
                        ] {
                            if let Ok(v) = run_once(&["--extractor-args", clients]).await {
                                return Ok(v);
                            }
                        }
                    }
                    return Err(format_youtube_auth_error(&first_err));
                }
                Err(first_err)
            }
        }
    }

    pub async fn enqueue(self: &Arc<Self>, input: &Value) -> Result<DownloadJob, String> {
        let raw_url = input.get("url").and_then(|v| v.as_str()).unwrap_or("");
        let parsed = assert_safe_download_url(raw_url).await?;
        let norm = normalize_job_options(input)?;
        let root = self.get_download_root(&norm.mode);
        resolve_target_folder(&root, &norm.subfolder)?;

        let mut rng = rand::rngs::OsRng;
        let mut id_bytes = [0u8; 6];
        rng.fill(&mut id_bytes);
        let id = hex::encode(id_bytes);

        let fallback_title = format!(
            "{}{}",
            parsed.host_str().unwrap_or(""),
            parsed.path().chars().take(48).collect::<String>()
        );
        let title = input
            .get("title")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .unwrap_or(fallback_title);
        let thumbnail = input
            .get("thumbnail")
            .and_then(|v| v.as_str())
            .filter(|s| s.to_ascii_lowercase().starts_with("http://") || s.to_ascii_lowercase().starts_with("https://"))
            .unwrap_or("")
            .to_string();

        let job = DownloadJob {
            id: id.clone(),
            url: parsed.to_string(),
            title,
            thumbnail,
            uploader: input.get("uploader").and_then(|v| v.as_str()).unwrap_or("").trim().to_string(),
            duration_string: input.get("durationString").and_then(|v| v.as_str()).unwrap_or("").trim().to_string(),
            mode: norm.mode,
            container: norm.container,
            quality: norm.quality,
            format_id: norm.format_id,
            subtitles: norm.subtitles,
            sub_langs: norm.sub_langs,
            save_thumbnail: norm.save_thumbnail,
            embed_thumbnail: norm.embed_thumbnail,
            playlist: norm.playlist,
            playlist_items: norm.playlist_items,
            subfolder: norm.subfolder,
            custom_filename: norm.custom_filename,
            status: "queued".to_string(),
            phase: "Queued".to_string(),
            percent: 0.0,
            total_size: String::new(),
            speed: String::new(),
            eta: String::new(),
            playlist_progress: String::new(),
            output_file: String::new(),
            relative_path: String::new(),
            error: String::new(),
            created_at: now_ms(),
            completed_at: 0,
            logs: Vec::new(),
        };

        {
            let mut jobs = self.jobs.lock().unwrap();
            jobs.insert(id.clone(), job.clone());
            while jobs.len() > MAX_HISTORY_ITEMS {
                let oldest_finished = jobs
                    .values()
                    .filter(|j| !matches!(j.status.as_str(), "queued" | "fetching" | "downloading" | "merging" | "converting"))
                    .min_by_key(|j| j.created_at)
                    .map(|j| j.id.clone());
                match oldest_finished {
                    Some(oid) => { jobs.remove(&oid); }
                    None => break,
                }
            }
        }
        self.persist_history();
        self.emit(DownloadEvent::Job(job.clone()));
        self.schedule_queue();
        Ok(job)
    }

    pub fn schedule_queue(self: &Arc<Self>) {
        let cfg = (self.get_config)();
        let max_concurrent = cfg.max_concurrent_downloads.clamp(1, 4);

        let to_start: Vec<String> = {
            let mut jobs = self.jobs.lock().unwrap();
            let active = jobs
                .values()
                .filter(|j| matches!(j.status.as_str(), "fetching" | "downloading" | "merging" | "converting"))
                .count();
            if active >= max_concurrent {
                return;
            }
            let mut queued: Vec<(String, u64)> = jobs
                .values()
                .filter(|j| j.status == "queued")
                .map(|j| (j.id.clone(), j.created_at))
                .collect();
            queued.sort_by_key(|(_, ts)| *ts);
            let slots = max_concurrent - active;
            let mut chosen = Vec::new();
            for (jid, _) in queued.into_iter().take(slots) {
                if let Some(j) = jobs.get_mut(&jid) {
                    j.status = "fetching".to_string();
                    j.phase = "Starting yt-dlp…".to_string();
                    j.error.clear();
                    j.speed.clear();
                    j.eta.clear();
                    chosen.push(jid);
                }
            }
            chosen
        };

        for jid in to_start {
            let mgr = self.clone();
            tokio::spawn(async move {
                mgr.run_job(jid).await;
            });
        }
    }

    async fn run_job(self: Arc<Self>, job_id: String) {
        let Some(job_snap) = self.jobs.lock().unwrap().get(&job_id).cloned() else {
            return;
        };
        let cfg = (self.get_config)();
        let tools = resolve_tools(&cfg, &self.base_dir);
        let cookie_args = resolve_ytdlp_cookie_args(&cfg, &self.base_dir);
        let root = self.get_download_root(&job_snap.mode);
        let thumb_root = self.get_thumbnail_root();

        let (target_dir, thumb_dir) = match (
            resolve_target_folder(&root, &job_snap.subfolder),
            resolve_target_folder(&thumb_root, &job_snap.subfolder),
        ) {
            (Ok(td), Ok(thd)) => {
                if let Err(e) = tokio::fs::create_dir_all(&td).await {
                    self.fail_job(&job_id, e.to_string());
                    self.schedule_queue();
                    return;
                }
                if job_snap.save_thumbnail {
                    if let Err(e) = tokio::fs::create_dir_all(&thd).await {
                        self.fail_job(&job_id, e.to_string());
                        self.schedule_queue();
                        return;
                    }
                }
                (td, thd)
            }
            (Err(e), _) | (_, Err(e)) => {
                self.fail_job(&job_id, e);
                self.schedule_queue();
                return;
            }
        };

        let start_snap = {
            let mut jobs = self.jobs.lock().unwrap();
            jobs.get_mut(&job_id).map(|j| {
                j.append_log(&format!("Starting download into {}", target_dir.display()));
                j.clone()
            })
        };
        if let Some(snap) = start_snap {
            self.emit(DownloadEvent::Job(snap));
        }

        let is_cookieless_yt = cookie_args.is_empty() && is_youtube_url(&job_snap.url);
        let yt_fallbacks: &[&str] = &[
            "youtube:player_client=web_embedded,android_vr",
            "youtube:player_client=web_embedded",
        ];
        let mut extra_args: Vec<&str> = if is_cookieless_yt {
            vec!["--extractor-args", "youtube:player_client=default,web_embedded"]
        } else {
            Vec::new()
        };
        for attempt in 0..=yt_fallbacks.len() {
            let current_job = match self.jobs.lock().unwrap().get(&job_id).cloned() {
                Some(j) if j.status != "cancelled" => j,
                _ => break,
            };
            let mut extra_owned: Vec<String> = cookie_args.clone();
            extra_owned.extend(extra_args.iter().map(|s| (*s).to_string()));
            let extra_refs: Vec<&str> = extra_owned.iter().map(String::as_str).collect();
            let args = build_ytdlp_args(&current_job, &target_dir, &tools, Some(&thumb_dir), &extra_refs);
            let mut cmd = Command::new(&tools.ytdlp);
            cmd.args(&args)
                .env("PYTHONUTF8", "1")
                .env("PYTHONIOENCODING", "utf-8")
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped());
            configure_hidden_command(&mut cmd);

            let mut child = match cmd.spawn() {
                Ok(c) => c,
                Err(e) => {
                    let msg = if e.kind() == std::io::ErrorKind::NotFound {
                        format!("yt-dlp not found ({}). Check toolsFolder in config.json.", tools.ytdlp)
                    } else {
                        e.to_string()
                    };
                    self.fail_job(&job_id, msg);
                    self.schedule_queue();
                    return;
                }
            };

            if let Some(pid) = child.id() {
                self.child_pids.lock().unwrap().insert(job_id.clone(), pid);
            }

            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
            let mut readers = Vec::new();
            if let Some(stdout) = child.stdout.take() {
                let tx1 = tx.clone();
                readers.push(tokio::spawn(async move {
                    stream_lines(stdout, tx1).await;
                }));
            }
            if let Some(stderr) = child.stderr.take() {
                let tx2 = tx.clone();
                readers.push(tokio::spawn(async move {
                    stream_lines(stderr, tx2).await;
                }));
            }
            drop(tx);

            let mut last_line_error = String::new();
            let mut last_emit = 0u64;
            while let Some(line) = rx.recv().await {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let mut should_emit = false;
                let mut emit_snap = None;
                {
                    let mut jobs = self.jobs.lock().unwrap();
                    if let Some(job) = jobs.get_mut(&job_id) {
                        if !trimmed.starts_with("YT_DL_FILE:") {
                            job.append_log(trimmed);
                        }
                        if let Some(parsed) = parse_ytdlp_line(trimmed) {
                            let is_progress = matches!(parsed, ParsedLine::Progress { .. });
                            match parsed {
                                ParsedLine::Progress { percent, total_size, speed, eta } => {
                                    job.status = "downloading".to_string();
                                    job.phase = if !job.playlist_progress.is_empty() {
                                        format!("Downloading ({})", job.playlist_progress)
                                    } else {
                                        "Downloading".to_string()
                                    };
                                    job.percent = percent;
                                    if !total_size.is_empty() {
                                        job.total_size = total_size;
                                    }
                                    job.speed = speed;
                                    job.eta = eta;
                                }
                                ParsedLine::PlaylistItem { current, total } => {
                                    job.playlist_progress = format!("{}/{}", current, total);
                                    job.phase = format!("Item {} of {}", current, total);
                                }
                                ParsedLine::Destination(fp) => {
                                    job.status = "downloading".to_string();
                                    job.phase = "Downloading stream".to_string();
                                    job.output_file = fp.clone();
                                    if let Some(stem) = Path::new(&fp).file_stem().and_then(|s| s.to_str()) {
                                        if !stem.is_empty() && (job.title.starts_with("http") || job.title.contains('/')) {
                                            job.title = stem.to_string();
                                        }
                                    }
                                }
                                ParsedLine::Merging(fp) => {
                                    job.status = "merging".to_string();
                                    job.phase = format!("Merging {}…", job.container.to_ascii_uppercase());
                                    job.percent = 99.0;
                                    job.speed.clear();
                                    job.eta.clear();
                                    job.output_file = fp;
                                }
                                ParsedLine::Converting(fp) => {
                                    job.status = "converting".to_string();
                                    job.phase = format!("Extracting {}…", job.container.to_ascii_uppercase());
                                    job.percent = 99.0;
                                    job.speed.clear();
                                    job.eta.clear();
                                    job.output_file = fp;
                                }
                                ParsedLine::PostProcess => {
                                    job.phase = "Post-processing…".to_string();
                                }
                                ParsedLine::AlreadyDownloaded(fp) => {
                                    job.output_file = fp;
                                    job.percent = 100.0;
                                    job.phase = "Already downloaded".to_string();
                                }
                                ParsedLine::FinalFile(fp) => {
                                    job.output_file = fp.clone();
                                    if let Some(rel) = relative_posix(&root, Path::new(&fp)) {
                                        job.relative_path = rel;
                                    }
                                    if let Some(stem) = Path::new(&fp).file_stem().and_then(|s| s.to_str()) {
                                        if !stem.is_empty() {
                                            job.title = stem.to_string();
                                        }
                                    }
                                }
                                ParsedLine::Error(msg) => {
                                    last_line_error = msg;
                                }
                            }
                            let now = now_ms();
                            if !is_progress || now.saturating_sub(last_emit) >= 200 {
                                last_emit = now;
                                should_emit = true;
                                emit_snap = Some(job.clone());
                            }
                        }
                    }
                }
                if should_emit {
                    if let Some(s) = emit_snap {
                        self.emit(DownloadEvent::Job(s));
                    }
                }
            }

            for r in readers {
                let _ = r.await;
            }
            let status = child.wait().await;
            self.child_pids.lock().unwrap().remove(&job_id);
            let code = status.ok().and_then(|s| s.code()).unwrap_or(-1);

            let is_cancelled = self
                .jobs
                .lock()
                .unwrap()
                .get(&job_id)
                .map(|j| j.status == "cancelled")
                .unwrap_or(true);
            if is_cancelled {
                let cancel_snap = {
                    let mut jobs = self.jobs.lock().unwrap();
                    jobs.get_mut(&job_id).map(|j| {
                        j.phase = "Cancelled".to_string();
                        j.speed.clear();
                        j.eta.clear();
                        j.clone()
                    })
                };
                if let Some(snap) = cancel_snap {
                    self.persist_history();
                    self.emit(DownloadEvent::Job(snap));
                }
                break;
            }

            if code != 0 && is_cookieless_yt && attempt < yt_fallbacks.len() {
                let low_err = last_line_error.to_ascii_lowercase();
                let retryable = is_youtube_bot_error(&last_line_error)
                    || low_err.contains("http error 403")
                    || (attempt > 0 && low_err.contains("requested format"));
                if retryable {
                    let next_client = yt_fallbacks[attempt];
                    let client_label = next_client
                        .strip_prefix("youtube:player_client=")
                        .unwrap_or(next_client);
                    let retry_snap = {
                        let mut jobs = self.jobs.lock().unwrap();
                        jobs.get_mut(&job_id).map(|j| {
                            j.status = "fetching".to_string();
                            j.phase = format!("Retrying YouTube ({})…", client_label);
                            j.error.clear();
                            j.append_log(&format!(
                                "YouTube bot check detected — retrying with {} client…",
                                client_label
                            ));
                            j.clone()
                        })
                    };
                    if let Some(snap) = retry_snap {
                        self.emit(DownloadEvent::Job(snap));
                    }
                    extra_args = vec!["--extractor-args", next_client];
                    continue;
                }
            }

            let final_snap = {
                let mut jobs = self.jobs.lock().unwrap();
                jobs.get_mut(&job_id).map(|job| {
                    job.speed.clear();
                    job.eta.clear();
                    if code == 0 {
                        job.status = "completed".to_string();
                        job.phase = "Completed".to_string();
                        job.percent = 100.0;
                        job.completed_at = now_ms();
                        if !job.output_file.is_empty() && job.relative_path.is_empty() {
                            if let Some(rel) = relative_posix(&root, Path::new(&job.output_file)) {
                                job.relative_path = rel;
                            }
                        }
                        let completed_msg = if !job.output_file.is_empty() {
                            format!("Completed: {}", job.output_file)
                        } else {
                            format!("Completed: {}", target_dir.display())
                        };
                        job.append_log(&completed_msg);
                    } else {
                        job.status = "failed".to_string();
                        job.phase = "Failed".to_string();
                        job.error = if !last_line_error.is_empty() {
                            if is_youtube_url(&job.url) {
                                format_youtube_auth_error(&last_line_error)
                            } else {
                                last_line_error.clone()
                            }
                        } else {
                            format!("yt-dlp exited with code {}.", code)
                        };
                    }
                    job.clone()
                })
            };
            self.persist_history();
            if let Some(s) = final_snap {
                self.emit(DownloadEvent::Job(s));
            }
            break;
        }

        self.schedule_queue();
    }

    fn fail_job(&self, job_id: &str, err: String) {
        let snap = {
            let mut jobs = self.jobs.lock().unwrap();
            jobs.get_mut(job_id).map(|j| {
                j.status = "failed".to_string();
                j.phase = "Failed".to_string();
                j.error = err;
                j.speed.clear();
                j.eta.clear();
                j.clone()
            })
        };
        self.persist_history();
        if let Some(s) = snap {
            self.emit(DownloadEvent::Job(s));
        }
    }

    fn kill_pid(pid: u32) {
        #[cfg(windows)]
        {
            let mut cmd = std::process::Command::new("taskkill");
            cmd.args(["/pid", &pid.to_string(), "/T", "/F"]);
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
            let _ = cmd.spawn();
        }
        #[cfg(unix)]
        {
            let _ = std::process::Command::new("kill")
                .args(["-TERM", &pid.to_string()])
                .spawn();
        }
    }

    pub fn cancel_job(&self, id: &str) -> Option<DownloadJob> {
        let mut pid_to_kill = None;
        let snap = {
            let mut jobs = self.jobs.lock().unwrap();
            let job = jobs.get_mut(id)?;
            if job.status == "queued" {
                job.status = "cancelled".to_string();
                job.phase = "Cancelled".to_string();
                job.error = "Cancelled by user.".to_string();
            } else if matches!(job.status.as_str(), "fetching" | "downloading" | "merging" | "converting") {
                job.status = "cancelled".to_string();
                job.phase = "Cancelling…".to_string();
                job.error = "Cancelled by user.".to_string();
                job.append_log("Download cancelled by user.");
                pid_to_kill = self.child_pids.lock().unwrap().get(id).copied();
            }
            job.clone()
        };
        if let Some(pid) = pid_to_kill {
            Self::kill_pid(pid);
        }
        self.persist_history();
        self.emit(DownloadEvent::Job(snap.clone()));
        Some(snap)
    }

    pub fn retry_job(self: &Arc<Self>, id: &str) -> Option<DownloadJob> {
        let snap = {
            let mut jobs = self.jobs.lock().unwrap();
            let job = jobs.get_mut(id)?;
            if matches!(
                job.status.as_str(),
                "queued" | "fetching" | "downloading" | "merging" | "converting"
            ) {
                return Some(job.clone());
            }
            job.status = "queued".to_string();
            job.phase = "Queued".to_string();
            job.percent = 0.0;
            job.speed.clear();
            job.eta.clear();
            job.error.clear();
            job.completed_at = 0;
            job.append_log("Retrying download…");
            job.clone()
        };
        self.persist_history();
        self.emit(DownloadEvent::Job(snap.clone()));
        self.schedule_queue();
        Some(snap)
    }

    pub fn remove_job(&self, id: &str) -> bool {
        let active = self
            .jobs
            .lock()
            .unwrap()
            .get(id)
            .map(|j| matches!(j.status.as_str(), "fetching" | "downloading" | "merging" | "converting"))
            .unwrap_or(false);
        if active {
            self.cancel_job(id);
        }
        let existed = self.jobs.lock().unwrap().remove(id).is_some();
        if existed {
            self.persist_history();
            self.emit(DownloadEvent::Removed(id.to_string()));
        }
        existed
    }

    pub fn clear_finished(&self) -> usize {
        let removed = {
            let mut jobs = self.jobs.lock().unwrap();
            let before = jobs.len();
            jobs.retain(|_, j| !matches!(j.status.as_str(), "completed" | "failed" | "cancelled"));
            before - jobs.len()
        };
        if removed > 0 {
            self.persist_history();
        }
        removed
    }

    pub fn list_downloaded_files(&self, limit: usize) -> Vec<DownloadedFileItem> {
        let root = self.get_download_root("video");
        let thumb_root = self.get_thumbnail_root();
        let mut files: Vec<(DownloadedFileItem, String)> = Vec::new();
        let mut thumbs_by_stem: HashMap<String, (usize, String, bool)> = HashMap::new();

        fn relative_stem_key(base_root: &Path, full_path: &Path) -> Option<String> {
            let rel = relative_posix(base_root, full_path)?;
            let stem = match rel.rfind('.') {
                Some(dot) => &rel[..dot],
                None => &rel,
            };
            Some(stem.to_ascii_lowercase())
        }

        fn walk_thumbs(
            dir: &Path,
            depth: usize,
            thumb_root: &Path,
            thumbs_by_stem: &mut HashMap<String, (usize, String, bool)>,
        ) {
            if depth > 3 { return; }
            let Ok(entries) = fs::read_dir(dir) else { return };
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with('.') { continue; }
                let full = e.path();
                let Ok(ft) = e.file_type() else { continue };
                if ft.is_dir() {
                    walk_thumbs(&full, depth + 1, thumb_root, thumbs_by_stem);
                } else if ft.is_file() {
                    let ext = ext_with_dot(&full);
                    if let Some(rank) = THUMB_EXT_ORDER.iter().position(|&x| x == ext) {
                        if let (Some(sk), Some(rel)) = (relative_stem_key(thumb_root, &full), relative_posix(thumb_root, &full)) {
                            let replace = thumbs_by_stem.get(&sk).map(|p| rank < p.0).unwrap_or(true);
                            if replace {
                                thumbs_by_stem.insert(sk, (rank, rel, true));
                            }
                        }
                    }
                }
            }
        }

        fn walk_files(
            dir: &Path,
            depth: usize,
            root: &Path,
            thumbs_by_stem: &mut HashMap<String, (usize, String, bool)>,
            files: &mut Vec<(DownloadedFileItem, String)>,
        ) {
            if depth > 3 { return; }
            let Ok(entries) = fs::read_dir(dir) else { return };
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with('.') { continue; }
                let full = e.path();
                let Ok(ft) = e.file_type() else { continue };
                if ft.is_dir() {
                    walk_files(&full, depth + 1, root, thumbs_by_stem, files);
                } else if ft.is_file() {
                    let ext = ext_with_dot(&full);
                    if let Some(rank) = THUMB_EXT_ORDER.iter().position(|&x| x == ext) {
                        if let (Some(sk), Some(rel)) = (relative_stem_key(root, &full), relative_posix(root, &full)) {
                            let replace = thumbs_by_stem.get(&sk).map(|p| !p.2 && rank < p.0).unwrap_or(true);
                            if replace {
                                thumbs_by_stem.insert(sk, (rank, rel, false));
                            }
                        }
                        continue;
                    }
                    if MEDIA_EXT_RE.is_match(&name) {
                        if let (Ok(st), Some(rel), Some(sk)) = (
                            fs::metadata(&full),
                            relative_posix(root, &full),
                            relative_stem_key(root, &full),
                        ) {
                            let mtime_ms = st
                                .modified()
                                .ok()
                                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                                .map(|d| d.as_secs_f64() * 1000.0)
                                .unwrap_or(0.0);
                            files.push((
                                DownloadedFileItem {
                                    name,
                                    relative_path: rel,
                                    size: st.len(),
                                    mtime_ms,
                                    ext: ext.trim_start_matches('.').to_string(),
                                    thumbnail_path: None,
                                },
                                sk,
                            ));
                        }
                    }
                }
            }
        }

        if thumb_root != root {
            walk_thumbs(&thumb_root, 0, &thumb_root, &mut thumbs_by_stem);
        }
        walk_files(&root, 0, &root, &mut thumbs_by_stem, &mut files);
        files.sort_by(|a, b| {
            b.0.mtime_ms
                .partial_cmp(&a.0.mtime_ms)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        files
            .into_iter()
            .take(limit)
            .map(|(mut item, sk)| {
                if let Some((_, rel, _)) = thumbs_by_stem.get(&sk) {
                    item.thumbnail_path = Some(rel.clone());
                }
                item
            })
            .collect()
    }

    fn resolve_inside(base_dir: &Path, relative_path: &str, allowed_exts: Option<&[&str]>, use_media_re: bool) -> Option<PathBuf> {
        let cleaned = relative_path.replace('\\', "/");
        let cleaned = cleaned.trim_start_matches('/');
        if cleaned.is_empty() || cleaned.contains('\0') {
            return None;
        }
        for comp in Path::new(cleaned).components() {
            match comp {
                std::path::Component::ParentDir | std::path::Component::RootDir | std::path::Component::Prefix(_) => {
                    return None;
                }
                _ => {}
            }
        }
        let real_base = canonicalize_clean(base_dir).ok()?;
        let candidate = real_base.join(cleaned);
        let lst = fs::symlink_metadata(&candidate).ok()?;
        if lst.file_type().is_symlink() || !lst.is_file() {
            return None;
        }
        let real_file = canonicalize_clean(&candidate).ok()?;
        if !is_strictly_inside(&real_base, &real_file) {
            return None;
        }
        if use_media_re {
            let fname = real_file.file_name()?.to_str()?;
            if !MEDIA_EXT_RE.is_match(fname) {
                return None;
            }
        } else if let Some(exts) = allowed_exts {
            let ext = ext_with_dot(&real_file);
            if !exts.contains(&ext.as_str()) {
                return None;
            }
        }
        Some(real_file)
    }

    pub fn resolve_download_file(&self, relative_path: &str) -> Option<PathBuf> {
        let video_root = self.get_download_root("video");
        if let Some(m) = Self::resolve_inside(&video_root, relative_path, None, true) {
            return Some(m);
        }
        let audio_root = self.get_download_root("audio");
        if audio_root != video_root {
            if let Some(m) = Self::resolve_inside(&audio_root, relative_path, None, true) {
                return Some(m);
            }
        }
        None
    }

    pub fn resolve_thumbnail_file(&self, relative_path: &str) -> Option<PathBuf> {
        let roots = [
            self.get_thumbnail_root(),
            self.get_download_root("video"),
            self.get_download_root("audio"),
        ];
        let mut seen = HashSet::new();
        for r in roots {
            if seen.insert(r.clone()) {
                if let Some(m) = Self::resolve_inside(&r, relative_path, Some(THUMB_EXT_ORDER), false) {
                    return Some(m);
                }
            }
        }
        None
    }

    pub fn close_all(&self) {
        let pids: Vec<u32> = self.child_pids.lock().unwrap().drain().map(|(_, p)| p).collect();
        for pid in pids {
            Self::kill_pid(pid);
        }
    }
}

async fn stream_lines<R: tokio::io::AsyncRead + Unpin>(
    mut reader: R,
    tx: tokio::sync::mpsc::UnboundedSender<String>,
) {
    let mut buf = [0u8; 4096];
    let mut line_buf = String::new();
    while let Ok(n) = reader.read(&mut buf).await {
        if n == 0 {
            break;
        }
        line_buf.push_str(&String::from_utf8_lossy(&buf[..n]));
        while let Some(pos) = line_buf.find(|c| c == '\n' || c == '\r') {
            let line = line_buf[..pos].to_string();
            let next_start = if line_buf.as_bytes().get(pos) == Some(&b'\r')
                && line_buf.as_bytes().get(pos + 1) == Some(&b'\n')
            {
                pos + 2
            } else {
                pos + 1
            };
            line_buf.drain(..next_start);
            if !line.trim().is_empty() {
                let _ = tx.send(line);
            }
        }
    }
    if !line_buf.trim().is_empty() {
        let _ = tx.send(line_buf);
    }
}
