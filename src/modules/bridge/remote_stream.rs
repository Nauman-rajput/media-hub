use crate::core::net::{assert_safe_url, open_pinned_http, PinnedHttpResponse};
use crate::core::tool_manager::configure_hidden_command;
use once_cell::sync::Lazy;
use percent_encoding::percent_decode_str;
use regex::Regex;
use serde_json::Value;
use std::collections::HashMap;
use std::time::Duration;
use tokio::process::Command;
use url::Url;

static VIDEO_EXT_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\.(mp4|m4v|webm|ogv|mov|mkv|avi|wmv|flv|ts|m2ts|mpg|mpeg|3gp)(\?|$)").unwrap()
});
static PLAYLIST_EXT_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)\.(m3u8|mpd)(\?|$)").unwrap());
static AUDIO_EXT_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\.(m4a|mp3|aac|opus|ogg|wav|flac)(\?|$)").unwrap()
});
static STRIP_EXT_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)\.[a-z0-9]{2,5}$").unwrap());
static SEP_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"[_-]+").unwrap());
static HTML_TITLE_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)<title[^>]*>([^<]+)</title>").unwrap());
static IGNORED_IFRAME_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)doubleclick|googlesyndication|googletagmanager|google-analytics|recaptcha|hcaptcha|turnstile|cloudflare\.com/cdn-cgi|facebook\.com/plugins|platform\.twitter\.com/widgets|addthis|sharethis|disqus").unwrap()
});

const SAFE_HEADER_NAMES: &[&str] = &["user-agent", "referer", "origin", "cookie", "accept-language"];
const BROWSER_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

pub fn sanitize_headers(input: &HashMap<String, String>) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for (k, v) in input {
        if !SAFE_HEADER_NAMES.contains(&k.to_ascii_lowercase().as_str()) {
            continue;
        }
        let clean: String = v
            .chars()
            .map(|c| if c == '\r' || c == '\n' || c == '\0' { ' ' } else { c })
            .collect();
        let trimmed = clean.trim().to_string();
        if !trimmed.is_empty() {
            out.insert(k.clone(), trimmed);
        }
    }
    out
}

pub fn sanitize_headers_from_json(val: Option<&Value>) -> HashMap<String, String> {
    let mut map = HashMap::new();
    if let Some(obj) = val.and_then(|v| v.as_object()) {
        for (k, v) in obj {
            if let Some(s) = v.as_str() {
                map.insert(k.clone(), s.to_string());
            }
        }
    }
    sanitize_headers(&map)
}

pub fn build_ffmpeg_headers(headers: &HashMap<String, String>) -> String {
    let safe = sanitize_headers(headers);
    let mut out = String::new();
    for (k, v) in safe {
        out.push_str(&format!("{}: {}\r\n", k, v));
    }
    out
}

pub async fn open_remote_http(
    raw_url: &str,
    method: reqwest::Method,
    headers: &HashMap<String, String>,
    timeout_ms: u64,
) -> Result<PinnedHttpResponse, String> {
    let mut hdrs = vec![
        ("User-Agent".to_string(), BROWSER_UA.to_string()),
        ("Accept".to_string(), "*/*".to_string()),
        ("Accept-Language".to_string(), "en-US,en;q=0.9".to_string()),
    ];
    for (k, v) in sanitize_headers(headers) {
        hdrs.push((k, v));
    }
    if let Some(r) = headers.get("Range").or_else(|| headers.get("range")) {
        hdrs.push(("Range".to_string(), r.clone()));
    }
    if let Some(ir) = headers.get("If-Range").or_else(|| headers.get("if-range")) {
        hdrs.push(("If-Range".to_string(), ir.clone()));
    }
    open_pinned_http(raw_url, method, &hdrs, 6, timeout_ms).await
}

fn decode_html_attr(value: &str) -> String {
    value
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("\\/", "/")
        .replace("\\u002f", "/")
        .replace("\\u002F", "/")
        .replace("\\u0026", "&")
        .trim()
        .to_string()
}

fn resolve_candidate_url(raw: &str, base_url: &str) -> Option<String> {
    let clean = decode_html_attr(raw);
    if clean.is_empty()
        || clean.starts_with("blob:")
        || clean.starts_with("data:")
        || clean.starts_with("javascript:")
    {
        return None;
    }
    let base = Url::parse(base_url).ok()?;
    let resolved = base.join(&clean).ok()?;
    if matches!(resolved.scheme(), "http" | "https") {
        Some(resolved.to_string())
    } else {
        None
    }
}

pub struct HtmlCandidate {
    pub url: String,
    pub kind: &'static str,
}

pub fn extract_html_media_candidates(html: &str, base_url: &str) -> Vec<HtmlCandidate> {
    let mut candidates: Vec<HtmlCandidate> = Vec::new();
    let mut add = |raw: &str, kind: &'static str| {
        if let Some(u) = resolve_candidate_url(raw, base_url) {
            if !candidates.iter().any(|c| c.url == u) {
                candidates.push(HtmlCandidate { url: u, kind });
            }
        }
    };

    let direct_patterns = [
        r#"(?i)<meta[^>]+property=["']og:video(?::secure_url|:url)?["'][^>]+content=["']([^"']+)["']"#,
        r#"(?i)<meta[^>]+content=["']([^"']+)["'][^>]+property=["']og:video(?::secure_url|:url)?["']"#,
        r#"(?i)<meta[^>]+name=["']twitter:player:stream["'][^>]+content=["']([^"']+)["']"#,
        r#"(?i)<video[^>]+(?:src|data-src)=["']([^"']+)["']"#,
        r#"(?i)<source[^>]+(?:src|data-src)=["']([^"']+)["']"#,
        r#"(?i)"(?:contentUrl|hlsUrl|streamUrl|videoUrl|mp4Url)"\s*:\s*"([^"]+)""#,
        r#"(?i)(?:["']?(?:src|data-src|file|url|hls|dash|mp4)["']?)\s*[:=]\s*["']((?:https?:)?\\?/\\?/[^"'\s]+\.(?:mp4|m4v|webm|m3u8|mpd)(?:[^"'\s]*)?)["']"#,
        r#"(?i)(https?:\\?/\\?/[^"'\s<>]+\.(?:m3u8|mp4|webm|mpd)(?:\?[^"'\s<>]*)?)"#,
    ];
    for pat in direct_patterns {
        if let Ok(re) = Regex::new(pat) {
            for cap in re.captures_iter(html) {
                if let Some(m) = cap.get(1) {
                    add(m.as_str(), "media");
                }
            }
        }
    }

    let embed_patterns = [
        r#"(?i)"embedUrl"\s*:\s*"([^"]+)""#,
        r#"(?i)<iframe[^>]+(?:src|data-src)=["']([^"']+)["']"#,
    ];
    for pat in embed_patterns {
        if let Ok(re) = Regex::new(pat) {
            for cap in re.captures_iter(html) {
                if let Some(m) = cap.get(1) {
                    if let Some(u) = resolve_candidate_url(m.as_str(), base_url) {
                        if !IGNORED_IFRAME_RE.is_match(&u) {
                            add(&u, "embed");
                        }
                    }
                }
            }
        }
    }

    candidates
}

pub fn title_from_url(raw_url: &str) -> String {
    let Ok(parsed) = Url::parse(raw_url) else {
        return "Online Video".to_string();
    };
    let last_seg = parsed
        .path_segments()
        .and_then(|mut s| s.rfind(|p| !p.is_empty()))
        .unwrap_or("");
    let decoded = percent_decode_str(last_seg)
        .decode_utf8()
        .map(|s| s.to_string())
        .unwrap_or_else(|_| last_seg.to_string());
    let without_ext = STRIP_EXT_RE.replace(&decoded, "");
    let clean = SEP_RE.replace_all(&without_ext, " ").trim().to_string();
    if clean.is_empty() {
        parsed.host_str().unwrap_or("Online Video").to_string()
    } else {
        clean
    }
}

#[derive(Debug, Clone)]
pub struct RemoteFormat {
    pub url: String,
    pub ext: String,
    pub vcodec: String,
    pub acodec: String,
    pub width: u32,
    pub height: u32,
    pub tbr: f64,
    pub abr: f64,
    pub protocol: String,
    pub http_headers: HashMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct ResolvedRemote {
    pub mode: String, // "direct" | "hls" | "extractor"
    pub source_url: String,
    pub direct_url: String,
    pub title: String,
    pub uploader: String,
    pub thumbnail: String,
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub codec: String,
    pub is_live: bool,
    pub headers: HashMap<String, String>,
    pub formats: Vec<RemoteFormat>,
    pub host: String,
}

#[derive(Debug, Clone)]
pub struct SelectedStreams {
    pub direct_playable: bool,
    pub video_url: String,
    pub audio_url: Option<String>,
    pub headers: HashMap<String, String>,
    pub vcodec: String,
    pub acodec: String,
    pub ext: String,
    pub is_hls: bool,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone)]
pub struct SelectedAudio {
    pub audio_url: String,
    pub headers: HashMap<String, String>,
    pub acodec: String,
    pub ext: String,
    pub is_hls: bool,
}

fn is_progressive_format(f: &RemoteFormat) -> bool {
    let proto = f.protocol.to_ascii_lowercase();
    if proto.contains("m3u8") || proto.contains("dash") || proto == "mhtml" {
        return false;
    }
    if PLAYLIST_EXT_RE.is_match(&f.url) {
        return false;
    }
    true
}

fn codec_rank(vcodec: &str) -> i32 {
    let v = vcodec.to_ascii_lowercase();
    if v.starts_with("avc1") || v.contains("h264") {
        3
    } else if v.starts_with("vp9") || v.starts_with("vp09") {
        2
    } else if v.starts_with("av01") || v.contains("av1") {
        1
    } else {
        0
    }
}

fn audio_rank(acodec: &str) -> i32 {
    let v = acodec.to_ascii_lowercase();
    if v.starts_with("mp4a") || v.contains("aac") {
        3
    } else if v.contains("opus") {
        2
    } else if v.contains("mp3") || v.contains("vorbis") {
        1
    } else {
        0
    }
}

fn effective_resolution(f: &RemoteFormat) -> u32 {
    if f.width > 0 && f.height > 0 {
        f.width.min(f.height)
    } else {
        f.height
    }
}

fn pick_best_audio<'a>(audio_list: &[&'a RemoteFormat]) -> Option<&'a RemoteFormat> {
    if audio_list.is_empty() {
        return None;
    }
    let progressive: Vec<&RemoteFormat> = audio_list.iter().copied().filter(|f| is_progressive_format(f)).collect();
    let mut pool = if progressive.is_empty() { audio_list.to_vec() } else { progressive };
    pool.sort_by(|a, b| {
        let dp = (is_progressive_format(b) as i32).cmp(&(is_progressive_format(a) as i32));
        if dp != std::cmp::Ordering::Equal {
            return dp;
        }
        let ac = audio_rank(&b.acodec).cmp(&audio_rank(&a.acodec));
        if ac != std::cmp::Ordering::Equal {
            return ac;
        }
        let ba = if b.abr > 0.0 { b.abr } else { b.tbr };
        let aa = if a.abr > 0.0 { a.abr } else { a.tbr };
        ba.partial_cmp(&aa).unwrap_or(std::cmp::Ordering::Equal)
    });
    pool.first().copied()
}

fn sort_best_video<'a>(list: &[&'a RemoteFormat]) -> Vec<&'a RemoteFormat> {
    let mut out = list.to_vec();
    out.sort_by(|a, b| {
        let dh = effective_resolution(b).cmp(&effective_resolution(a));
        if dh != std::cmp::Ordering::Equal {
            return dh;
        }
        let dp = (is_progressive_format(b) as i32).cmp(&(is_progressive_format(a) as i32));
        if dp != std::cmp::Ordering::Equal {
            return dp;
        }
        let dc = codec_rank(&b.vcodec).cmp(&codec_rank(&a.vcodec));
        if dc != std::cmp::Ordering::Equal {
            return dc;
        }
        b.tbr.partial_cmp(&a.tbr).unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

pub fn select_remote_streams(entry: &ResolvedRemote, quality: &str) -> Result<SelectedStreams, String> {
    if entry.mode == "direct" {
        return Ok(SelectedStreams {
            direct_playable: quality == "original",
            video_url: entry.direct_url.clone(),
            audio_url: None,
            headers: entry.headers.clone(),
            vcodec: entry.codec.clone(),
            acodec: String::new(),
            ext: String::new(),
            is_hls: false,
            width: entry.width,
            height: entry.height,
        });
    }
    if entry.mode == "hls" {
        return Ok(SelectedStreams {
            direct_playable: false,
            video_url: entry.direct_url.clone(),
            audio_url: None,
            headers: entry.headers.clone(),
            vcodec: entry.codec.clone(),
            acodec: String::new(),
            ext: String::new(),
            is_hls: true,
            width: entry.width,
            height: entry.height,
        });
    }

    let formats: Vec<&RemoteFormat> = entry
        .formats
        .iter()
        .filter(|f| {
            let u = f.url.to_ascii_lowercase();
            (u.starts_with("http:") || u.starts_with("https:"))
                && f.ext != "mhtml"
                && f.protocol != "mhtml"
                && !(f.vcodec == "none" && f.acodec == "none")
        })
        .collect();

    let audio_only: Vec<&RemoteFormat> = formats
        .iter()
        .copied()
        .filter(|f| f.vcodec == "none" && ((!f.acodec.is_empty() && f.acodec != "none") || AUDIO_EXT_RE.is_match(&f.url)))
        .collect();
    let video_only: Vec<&RemoteFormat> = formats
        .iter()
        .copied()
        .filter(|f| !f.vcodec.is_empty() && f.vcodec != "none" && f.acodec == "none")
        .collect();
    let muxed: Vec<&RemoteFormat> = formats
        .iter()
        .copied()
        .filter(|f| {
            f.vcodec != "none"
                && f.acodec != "none"
                && !AUDIO_EXT_RE.is_match(&f.url)
                && !audio_only.iter().any(|a| std::ptr::eq(*a, *f))
                && !video_only.iter().any(|v| std::ptr::eq(*v, *f))
        })
        .collect();

    let best_audio = pick_best_audio(&audio_only);
    let mut all_candidates = muxed.clone();
    if best_audio.is_some() {
        all_candidates.extend(video_only.iter().copied());
    }
    let progressive_candidates: Vec<&RemoteFormat> = all_candidates
        .iter()
        .copied()
        .filter(|f| is_progressive_format(f))
        .collect();

    if quality == "original" {
        let prog_muxed_raw: Vec<&RemoteFormat> = muxed.iter().copied().filter(|f| is_progressive_format(f)).collect();
        let prog_muxed = sort_best_video(&prog_muxed_raw);
        let top_prog_video = sort_best_video(&progressive_candidates).first().copied();
        let top_any_video = sort_best_video(&all_candidates).first().copied();
        let top_video = match (top_any_video, top_prog_video) {
            (Some(any), Some(prog)) if effective_resolution(any) > effective_resolution(prog) => Some(any),
            (_, Some(prog)) => Some(prog),
            (Some(any), None) => Some(any),
            (None, None) => None,
        };
        if let Some(tm) = prog_muxed.first().copied() {
            if top_video.map(|tv| effective_resolution(tm) >= effective_resolution(tv)).unwrap_or(true) {
                return Ok(SelectedStreams {
                    direct_playable: true,
                    video_url: tm.url.clone(),
                    audio_url: None,
                    headers: if tm.http_headers.is_empty() { entry.headers.clone() } else { tm.http_headers.clone() },
                    vcodec: tm.vcodec.clone(),
                    acodec: tm.acodec.clone(),
                    ext: tm.ext.clone(),
                    is_hls: false,
                    width: tm.width,
                    height: tm.height,
                });
            }
        }
        if let Some(tv) = top_video {
            let needs_audio = tv.acodec == "none" && best_audio.is_some();
            return Ok(SelectedStreams {
                direct_playable: false,
                video_url: tv.url.clone(),
                audio_url: if needs_audio { best_audio.map(|a| a.url.clone()) } else { None },
                headers: if tv.http_headers.is_empty() { entry.headers.clone() } else { tv.http_headers.clone() },
                vcodec: tv.vcodec.clone(),
                acodec: if needs_audio { best_audio.map(|a| a.acodec.clone()).unwrap_or_default() } else { tv.acodec.clone() },
                ext: tv.ext.clone(),
                is_hls: !is_progressive_format(tv),
                width: tv.width,
                height: tv.height,
            });
        }
    }

    let target_height: u32 = quality.parse().unwrap_or(720);
    let prog_under_list: Vec<&RemoteFormat> = progressive_candidates
        .iter()
        .copied()
        .filter(|f| {
            let r = effective_resolution(f);
            r > 0 && r <= target_height
        })
        .collect();
    let any_under_list: Vec<&RemoteFormat> = all_candidates
        .iter()
        .copied()
        .filter(|f| {
            let r = effective_resolution(f);
            r > 0 && r <= target_height
        })
        .collect();
    let prog_under = sort_best_video(&prog_under_list).first().copied();
    let any_under = sort_best_video(&any_under_list).first().copied();
    let best_under = match (any_under, prog_under) {
        (Some(any), Some(prog)) if effective_resolution(any) > effective_resolution(prog) => Some(any),
        (_, Some(prog)) => Some(prog),
        (Some(any), None) => Some(any),
        (None, None) => None,
    };

    let mut fallback = if progressive_candidates.is_empty() {
        all_candidates.clone()
    } else {
        progressive_candidates.clone()
    };
    fallback.sort_by_key(|f| {
        let r = effective_resolution(f);
        if r == 0 { 99999 } else { r }
    });

    let chosen = best_under
        .or_else(|| fallback.first().copied())
        .ok_or_else(|| "No playable video format was found at this URL.".to_string())?;
    let needs_audio = chosen.acodec == "none" && best_audio.is_some();
    Ok(SelectedStreams {
        direct_playable: false,
        video_url: chosen.url.clone(),
        audio_url: if needs_audio { best_audio.map(|a| a.url.clone()) } else { None },
        headers: if chosen.http_headers.is_empty() { entry.headers.clone() } else { chosen.http_headers.clone() },
        vcodec: chosen.vcodec.clone(),
        acodec: if needs_audio { best_audio.map(|a| a.acodec.clone()).unwrap_or_default() } else { chosen.acodec.clone() },
        ext: chosen.ext.clone(),
        is_hls: !is_progressive_format(chosen),
        width: chosen.width,
        height: chosen.height,
    })
}

pub fn select_remote_audio(entry: &ResolvedRemote) -> Option<SelectedAudio> {
    if entry.mode == "direct" || entry.mode == "hls" {
        let ext = Url::parse(&entry.direct_url)
            .ok()
            .and_then(|u| {
                u.path_segments()
                    .and_then(|mut s| s.rfind(|p| !p.is_empty()))
                    .and_then(|seg| seg.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()))
            })
            .unwrap_or_default();
        return Some(SelectedAudio {
            audio_url: entry.direct_url.clone(),
            headers: entry.headers.clone(),
            acodec: String::new(),
            ext,
            is_hls: entry.mode == "hls",
        });
    }
    let formats: Vec<&RemoteFormat> = entry
        .formats
        .iter()
        .filter(|f| {
            let u = f.url.to_ascii_lowercase();
            (u.starts_with("http:") || u.starts_with("https:"))
                && f.ext != "mhtml"
                && f.protocol != "mhtml"
                && !(f.vcodec == "none" && f.acodec == "none")
        })
        .collect();
    let audio_only: Vec<&RemoteFormat> = formats
        .iter()
        .copied()
        .filter(|f| f.vcodec == "none" && ((!f.acodec.is_empty() && f.acodec != "none") || AUDIO_EXT_RE.is_match(&f.url)))
        .collect();
    if let Some(best) = pick_best_audio(&audio_only) {
        return Some(SelectedAudio {
            audio_url: best.url.clone(),
            headers: if best.http_headers.is_empty() { entry.headers.clone() } else { best.http_headers.clone() },
            acodec: best.acodec.clone(),
            ext: best.ext.clone(),
            is_hls: !is_progressive_format(best),
        });
    }
    let mut muxed: Vec<&RemoteFormat> = formats
        .iter()
        .copied()
        .filter(|f| f.acodec != "none" && !audio_only.iter().any(|a| std::ptr::eq(*a, *f)))
        .collect();
    muxed.sort_by(|a, b| {
        let dp = (is_progressive_format(b) as i32).cmp(&(is_progressive_format(a) as i32));
        if dp != std::cmp::Ordering::Equal {
            return dp;
        }
        let ac = audio_rank(&b.acodec).cmp(&audio_rank(&a.acodec));
        if ac != std::cmp::Ordering::Equal {
            return ac;
        }
        let av = if a.tbr > 0.0 { a.tbr } else if a.height > 0 { a.height as f64 } else { 99999.0 };
        let bv = if b.tbr > 0.0 { b.tbr } else if b.height > 0 { b.height as f64 } else { 99999.0 };
        av.partial_cmp(&bv).unwrap_or(std::cmp::Ordering::Equal)
    });
    let chosen = muxed.first().copied()?;
    Some(SelectedAudio {
        audio_url: chosen.url.clone(),
        headers: if chosen.http_headers.is_empty() { entry.headers.clone() } else { chosen.http_headers.clone() },
        acodec: chosen.acodec.clone(),
        ext: chosen.ext.clone(),
        is_hls: !is_progressive_format(chosen),
    })
}

pub fn is_youtube_url(raw_url: &str) -> bool {
    let Ok(parsed) = Url::parse(raw_url) else {
        return false;
    };
    let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
    host == "youtu.be"
        || host == "youtube.com"
        || host.ends_with(".youtube.com")
        || host == "youtube-nocookie.com"
        || host.ends_with(".youtube-nocookie.com")
}

pub fn is_youtube_bot_error(msg: &str) -> bool {
    let low = msg.to_ascii_lowercase();
    low.contains("sign in to confirm")
        || low.contains("not a bot")
        || low.contains("login_required")
        || low.contains("use --cookies")
}

pub fn format_youtube_auth_error(raw: &str) -> String {
    if is_youtube_bot_error(raw) {
        "YouTube requires sign-in on this network. Place a cookies.txt file in the Media Hub folder or set \"ytdlpCookiesBrowser\": \"firefox\" in config.json.".to_string()
    } else {
        raw.to_string()
    }
}

async fn exec_ytdlp_once(
    ytdlp_bin: &str,
    js_runtime: Option<&str>,
    cookie_args: &[String],
    url: &str,
    extra_args: &[&str],
) -> Result<Value, String> {
    let mut args: Vec<String> = vec![
        "--ignore-config".into(),
        "--no-playlist".into(),
        "--playlist-items".into(), "1".into(),
        "--dump-single-json".into(),
        "--no-warnings".into(),
        "--no-update".into(),
        "--socket-timeout".into(), "12".into(),
    ];
    if let Some(js) = js_runtime {
        args.push("--js-runtimes".into());
        args.push(js.to_string());
    }
    args.extend(cookie_args.iter().cloned());
    for a in extra_args {
        args.push((*a).to_string());
    }
    args.push("--".into());
    args.push(url.to_string());

    let mut cmd = Command::new(ytdlp_bin);
    cmd.args(&args)
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    configure_hidden_command(&mut cmd);

    let output = tokio::time::timeout(Duration::from_secs(30), cmd.output())
        .await
        .map_err(|_| "yt-dlp timed out.".to_string())?
        .map_err(|e| format!("Failed to run yt-dlp: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = stderr.trim().lines().last().unwrap_or("Could not extract video from this URL.");
        return Err(detail.to_string());
    }

    let mut data: Value = serde_json::from_slice(&output.stdout)
        .map_err(|_| "Could not parse video details from this URL.".to_string())?;
    if let Some(first) = data.get("entries").and_then(|e| e.as_array()).and_then(|a| a.first()).cloned() {
        data = first;
    }
    if !data.get("formats").map(|f| f.is_array()).unwrap_or(false) && data.get("url").and_then(|u| u.as_str()).is_none() {
        return Err("No playable streams returned by extractor.".to_string());
    }
    Ok(data)
}

async fn run_ytdlp_json(
    ytdlp_bin: &str,
    js_runtime: Option<&str>,
    cookie_args: &[String],
    url: &str,
    referer: Option<&str>,
) -> Result<Value, String> {
    let mut base: Vec<&str> = Vec::new();
    if let Some(r) = referer {
        base.push("--referer");
        base.push(r);
    }
    let is_yt = is_youtube_url(url);
    let mut initial = base.clone();
    if is_yt && cookie_args.is_empty() {
        initial.push("--extractor-args");
        initial.push("youtube:player_client=default,web_embedded");
    }
    match exec_ytdlp_once(ytdlp_bin, js_runtime, cookie_args, url, &initial).await {
        Ok(v) => Ok(v),
        Err(first_err) => {
            if is_yt {
                if cookie_args.is_empty() {
                    for clients in [
                        "youtube:player_client=web_embedded,android_vr",
                        "youtube:player_client=web_embedded",
                    ] {
                        let mut yt = base.clone();
                        yt.push("--extractor-args");
                        yt.push(clients);
                        if let Ok(v) = exec_ytdlp_once(ytdlp_bin, js_runtime, cookie_args, url, &yt).await {
                            return Ok(v);
                        }
                    }
                }
                return Err(format_youtube_auth_error(&first_err));
            }
            let mut imp = base;
            imp.push("--impersonate");
            imp.push("Chrome");
            if let Ok(v) = exec_ytdlp_once(ytdlp_bin, js_runtime, cookie_args, url, &imp).await {
                return Ok(v);
            }
            Err(first_err)
        }
    }
}

enum ProbeResult {
    Media(ResolvedRemote),
    Html(String),
    None,
}

async fn probe_direct_or_playlist(raw_url: &str, headers: &HashMap<String, String>) -> ProbeResult {
    let mut opened = match open_remote_http(raw_url, reqwest::Method::HEAD, headers, 8000).await {
        Ok(o) => o,
        Err(_) => return ProbeResult::None,
    };
    let st = opened.response.status().as_u16();
    if matches!(st, 403 | 405 | 501) {
        let mut h = headers.clone();
        h.insert("Range".to_string(), "bytes=0-0".to_string());
        opened = match open_remote_http(raw_url, reqwest::Method::GET, &h, 8000).await {
            Ok(o) => o,
            Err(_) => return ProbeResult::None,
        };
    }

    let status = opened.response.status().as_u16();
    if !(200..400).contains(&status) {
        return ProbeResult::None;
    }
    let final_url = opened.final_url.clone();
    let host = Url::parse(&final_url)
        .ok()
        .and_then(|u| u.host_str().map(|s| s.to_string()))
        .unwrap_or_default();
    let content_type = opened
        .response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();

    if content_type.contains("mpegurl") || content_type.contains("dash+xml") || PLAYLIST_EXT_RE.is_match(&final_url) {
        return ProbeResult::Media(ResolvedRemote {
            mode: "hls".to_string(),
            source_url: raw_url.to_string(),
            direct_url: final_url.clone(),
            title: title_from_url(&final_url),
            uploader: String::new(),
            thumbnail: String::new(),
            duration: 0.0,
            width: 0,
            height: 0,
            codec: "hls".to_string(),
            is_live: true,
            headers: sanitize_headers(headers),
            formats: Vec::new(),
            host,
        });
    }
    if content_type.starts_with("video/")
        || (content_type == "application/octet-stream" && VIDEO_EXT_RE.is_match(&final_url))
        || (content_type.is_empty() && VIDEO_EXT_RE.is_match(&final_url))
    {
        let codec = content_type
            .strip_prefix("video/")
            .map(|s| s.to_ascii_uppercase())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "VIDEO".to_string());
        return ProbeResult::Media(ResolvedRemote {
            mode: "direct".to_string(),
            source_url: raw_url.to_string(),
            direct_url: final_url.clone(),
            title: title_from_url(&final_url),
            uploader: String::new(),
            thumbnail: String::new(),
            duration: 0.0,
            width: 0,
            height: 0,
            codec,
            is_live: false,
            headers: sanitize_headers(headers),
            formats: Vec::new(),
            host,
        });
    }
    ProbeResult::Html(final_url)
}

fn build_extractor_entry(info: &Value, source_url: &str, page_url: &str) -> Option<ResolvedRemote> {
    let info_headers = sanitize_headers_from_json(info.get("http_headers"));
    let mut formats = Vec::new();
    if let Some(arr) = info.get("formats").and_then(|v| v.as_array()) {
        for f in arr {
            let Some(u) = f.get("url").and_then(|v| v.as_str()) else { continue };
            let fh = {
                let m = sanitize_headers_from_json(f.get("http_headers"));
                if m.is_empty() { info_headers.clone() } else { m }
            };
            formats.push(RemoteFormat {
                url: u.to_string(),
                ext: f.get("ext").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                vcodec: f.get("vcodec").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                acodec: f.get("acodec").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                width: f.get("width").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
                height: f.get("height").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
                tbr: f.get("tbr").and_then(|v| v.as_f64()).unwrap_or(0.0),
                abr: f.get("abr").and_then(|v| v.as_f64()).unwrap_or(0.0),
                protocol: f.get("protocol").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                http_headers: fh,
            });
        }
    } else if let Some(u) = info.get("url").and_then(|v| v.as_str()) {
        formats.push(RemoteFormat {
            url: u.to_string(),
            ext: info.get("ext").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            vcodec: info.get("vcodec").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            acodec: info.get("acodec").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            width: info.get("width").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
            height: info.get("height").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
            tbr: info.get("tbr").and_then(|v| v.as_f64()).unwrap_or(0.0),
            abr: info.get("abr").and_then(|v| v.as_f64()).unwrap_or(0.0),
            protocol: info.get("protocol").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            http_headers: info_headers.clone(),
        });
    }
    if formats.is_empty() {
        return None;
    }

    let host = Url::parse(page_url)
        .ok()
        .and_then(|u| u.host_str().map(|s| s.to_string()))
        .unwrap_or_default();

    let mut entry = ResolvedRemote {
        mode: "extractor".to_string(),
        source_url: source_url.to_string(),
        direct_url: String::new(),
        title: info
            .get("title")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| title_from_url(page_url)),
        uploader: info
            .get("uploader")
            .or_else(|| info.get("channel"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        thumbnail: info.get("thumbnail").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        duration: info.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0),
        width: info.get("width").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
        height: info.get("height").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
        codec: info.get("vcodec").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        is_live: info.get("is_live").and_then(|v| v.as_bool()).unwrap_or(false),
        headers: info_headers,
        formats,
        host,
    };

    if let Ok(picked) = select_remote_streams(&entry, "original") {
        if entry.width == 0 { entry.width = picked.width; }
        if entry.height == 0 { entry.height = picked.height; }
        if entry.codec.is_empty() { entry.codec = picked.vcodec; }
    }
    Some(entry)
}

pub fn resolve_remote_media<'a>(
    raw_url: &'a str,
    ytdlp_bin: Option<&'a str>,
    js_runtime: Option<&'a str>,
    cookie_args: &'a [String],
    headers: HashMap<String, String>,
    depth: u8,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<ResolvedRemote, String>> + Send + 'a>> {
    Box::pin(async move {
        let validated = assert_safe_url(raw_url).await?;
        let normalized_url = validated.parsed.to_string();
        let is_yt = is_youtube_url(&normalized_url);

        // Skip redundant HTTP HEAD/GET direct-media probe for YouTube URLs (saves 2-5s per request)
        let html_url = if is_yt {
            Some(normalized_url.clone())
        } else {
            match probe_direct_or_playlist(&normalized_url, &headers).await {
                ProbeResult::Media(m) => return Ok(m),
                ProbeResult::Html(u) => Some(u),
                ProbeResult::None => None,
            }
        };

        let mut yt_error: Option<String> = None;
        if let Some(bin) = ytdlp_bin {
            let referer = headers.get("Referer").or_else(|| headers.get("referer")).map(String::as_str);
            match run_ytdlp_json(bin, js_runtime, cookie_args, &normalized_url, referer).await {
                Ok(info) => {
                    if let Some(entry) = build_extractor_entry(&info, &normalized_url, html_url.as_deref().unwrap_or(&normalized_url)) {
                        return Ok(entry);
                    }
                }
                Err(e) => {
                    // Never waste 15-20s scraping YouTube HTML when yt-dlp already reported an error
                    if is_yt {
                        return Err(e);
                    }
                    yt_error = Some(e);
                }
            }
        } else if is_yt {
            return Err("yt-dlp is required to stream YouTube links.".to_string());
        }

        // Fallback: inspect HTML for <video>, <source>, og:video, JSON-LD, script URLs, or embed <iframe>.
        if let Ok(mut page) = open_remote_http(&normalized_url, reqwest::Method::GET, &headers, 12000).await {
            let ct = page
                .response
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_ascii_lowercase();
            if ct.contains("html") || ct.contains("text/") || ct.is_empty() {
                let mut buf = Vec::new();
                while let Ok(Some(chunk)) = page.response.chunk().await {
                    let remaining = (1536 * 1024usize).saturating_sub(buf.len());
                    if remaining == 0 {
                        break;
                    }
                    buf.extend_from_slice(&chunk[..chunk.len().min(remaining)]);
                }
                let html = String::from_utf8_lossy(&buf);
                let page_title: String = HTML_TITLE_RE
                    .captures(&html)
                    .and_then(|c| c.get(1))
                    .map(|m| decode_html_attr(m.as_str()).chars().take(140).collect())
                    .unwrap_or_default();

                let candidates = extract_html_media_candidates(&html, &page.final_url);
                for cand in candidates.into_iter().take(8) {
                    let mut sub_h = HashMap::new();
                    sub_h.insert("Referer".to_string(), page.final_url.clone());
                    match probe_direct_or_playlist(&cand.url, &sub_h).await {
                        ProbeResult::Media(mut found) => {
                            if !page_title.is_empty() {
                                found.title = page_title;
                            }
                            found.source_url = normalized_url;
                            return Ok(found);
                        }
                        ProbeResult::Html(_) if depth < 1 => {
                            if let Ok(mut nested) = resolve_remote_media(&cand.url, ytdlp_bin, js_runtime, cookie_args, sub_h, depth + 1).await {
                                if !page_title.is_empty() && (nested.mode != "extractor" || nested.title.is_empty() || nested.title == nested.host) {
                                    nested.title = page_title;
                                }
                                nested.source_url = normalized_url;
                                return Ok(nested);
                            }
                        }
                        _ if depth < 1 && cand.kind == "embed" => {
                            if let Ok(mut nested) = resolve_remote_media(&cand.url, ytdlp_bin, js_runtime, cookie_args, sub_h, depth + 1).await {
                                if !page_title.is_empty() && (nested.mode != "extractor" || nested.title.is_empty() || nested.title == nested.host) {
                                    nested.title = page_title;
                                }
                                nested.source_url = normalized_url;
                                return Ok(nested);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        Err(yt_error.unwrap_or_else(|| "No playable video stream was found at this URL.".to_string()))
    })
}
