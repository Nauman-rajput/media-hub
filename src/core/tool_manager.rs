use crate::core::config::{resolve_relative, Config};
use once_cell::sync::Lazy;
use regex::Regex;
use serde::Serialize;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tokio::process::Command;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

pub fn configure_hidden_command(cmd: &mut Command) {
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

pub fn is_runnable_binary(file_path: &Path) -> bool {
    let Ok(meta) = fs::metadata(file_path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        return (meta.permissions().mode() & 0o111) != 0;
    }
    #[cfg(not(unix))]
    {
        true
    }
}

pub fn find_on_path(name: &str) -> Option<String> {
    let suffix = if cfg!(windows) { ".exe" } else { "" };
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let full = dir.join(format!("{}{}", name, suffix));
        if is_runnable_binary(&full) {
            return Some(full.to_string_lossy().to_string());
        }
    }
    None
}

pub fn resolve_binary(name: &str, cfg: &Config, base_dir: &Path) -> Option<String> {
    let suffix = if cfg!(windows) { ".exe" } else { "" };
    let mut dirs: Vec<PathBuf> = Vec::new();
    if !cfg.tools_folder.trim().is_empty() {
        dirs.push(resolve_relative(base_dir, &cfg.tools_folder));
    }
    dirs.push(base_dir.join("ffmpeg"));
    dirs.push(base_dir.join("tools"));
    dirs.push(resolve_relative(base_dir, "../ffmpeg"));

    for d in dirs {
        let candidate = d.join(format!("{}{}", name, suffix));
        if is_runnable_binary(&candidate) {
            return Some(candidate.to_string_lossy().to_string());
        }
        if !suffix.is_empty() {
            let bare = d.join(name);
            if is_runnable_binary(&bare) {
                return Some(bare.to_string_lossy().to_string());
            }
        }
    }
    find_on_path(name)
}

pub fn resolve_js_runtime(cfg: &Config, base_dir: &Path) -> Option<String> {
    if let Some(deno) = resolve_binary("deno", cfg, base_dir) {
        return Some(format!("deno:{}", deno));
    }
    if let Some(node) = find_on_path("node") {
        return Some(format!("node:{}", node));
    }
    None
}

pub const ALLOWED_COOKIE_BROWSERS: &[&str] = &[
    "firefox", "chrome", "edge", "brave", "opera", "vivaldi", "chromium", "safari", "whale",
];

const MAX_COOKIE_FILE_SCAN_BYTES: u64 = 512 * 1024;

pub fn is_valid_cookie_browser(raw: &str) -> bool {
    let browser = raw.trim().to_ascii_lowercase();
    if browser.is_empty() {
        return true;
    }
    if !browser
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b':' | b'-' | b'_' | b'.'))
    {
        return false;
    }
    match browser.split_once(':') {
        Some((base, profile)) => ALLOWED_COOKIE_BROWSERS.contains(&base) && !profile.is_empty(),
        None => ALLOWED_COOKIE_BROWSERS.contains(&browser.as_str()),
    }
}

fn count_cookie_lines(path: &Path) -> usize {
    let Ok(file) = fs::File::open(path) else {
        return 0;
    };
    let mut buf = Vec::new();
    if file
        .take(MAX_COOKIE_FILE_SCAN_BYTES)
        .read_to_end(&mut buf)
        .is_err()
    {
        return 0;
    }
    let text = String::from_utf8_lossy(&buf);
    text.trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && (!l.starts_with('#') || l.starts_with("#HttpOnly_")))
        .count()
}

pub fn youtube_cookies_status(cfg: &Config, base_dir: &Path) -> serde_json::Value {
    let explicit = cfg.ytdlp_cookies_file.trim();
    let active_file: Option<(PathBuf, u64)> = if !explicit.is_empty() {
        let p = resolve_relative(base_dir, explicit);
        fs::metadata(&p)
            .ok()
            .filter(|m| m.is_file() && m.len() > 0)
            .map(|m| (p, m.len()))
    } else {
        None
    }
    .or_else(|| {
        let auto_cookies = base_dir.join("cookies.txt");
        fs::metadata(&auto_cookies)
            .ok()
            .filter(|m| m.is_file() && m.len() > 0)
            .map(|m| (auto_cookies, m.len()))
    });

    let browser_raw = cfg.ytdlp_cookies_browser.trim().to_ascii_lowercase();
    let browser = if !browser_raw.is_empty() && is_valid_cookie_browser(&browser_raw) {
        browser_raw
    } else {
        String::new()
    };

    let (file_exists, file_bytes, cookie_lines) = match active_file {
        Some((path, len)) => (true, len, count_cookie_lines(&path)),
        None => (false, 0, 0),
    };

    let (configured, source) = if file_exists {
        (true, "file")
    } else if !browser.is_empty() {
        (true, "browser")
    } else {
        (false, "none")
    };

    serde_json::json!({
        "configured": configured,
        "source": source,
        "browser": browser,
        "fileExists": file_exists,
        "fileBytes": file_bytes,
        "cookieLines": cookie_lines,
    })
}

pub fn resolve_ytdlp_cookie_args(cfg: &Config, base_dir: &Path) -> Vec<String> {
    // 1. Explicit cookies file in config.json / YTDLP_COOKIES
    let explicit = cfg.ytdlp_cookies_file.trim();
    if !explicit.is_empty() {
        let p = resolve_relative(base_dir, explicit);
        if fs::metadata(&p).map(|m| m.is_file() && m.len() > 0).unwrap_or(false) {
            return vec!["--cookies".into(), p.to_string_lossy().to_string()];
        }
    }
    // 2. Auto-detect cookies.txt placed inside media-hub folder
    let auto_cookies = base_dir.join("cookies.txt");
    if fs::metadata(&auto_cookies).map(|m| m.is_file() && m.len() > 0).unwrap_or(false) {
        return vec!["--cookies".into(), auto_cookies.to_string_lossy().to_string()];
    }
    // 3. Optional browser cookies (e.g. "firefox", "chrome", "edge", "brave")
    let browser = cfg.ytdlp_cookies_browser.trim().to_ascii_lowercase();
    if !browser.is_empty() && is_valid_cookie_browser(&browser) {
        return vec!["--cookies-from-browser".into(), browser];
    }
    Vec::new()
}

async fn read_version(bin_path: Option<&str>, args: &[&str]) -> String {
    let Some(bin) = bin_path else {
        return String::new();
    };
    let mut cmd = Command::new(bin);
    cmd.args(args);
    cmd.stdin(std::process::Stdio::null());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::null());
    configure_hidden_command(&mut cmd);

    let fut = cmd.output();
    let Ok(Ok(output)) = tokio::time::timeout(Duration::from_secs(5), fut).await else {
        return String::new();
    };
    if !output.status.success() {
        return String::new();
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let first_line = stdout.lines().next().unwrap_or("");
    static VERSION_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(\d+\.\d+[\w.-]*)").unwrap());
    if let Some(caps) = VERSION_RE.captures(first_line) {
        caps[1].to_string()
    } else {
        first_line.chars().take(32).collect::<String>().trim().to_string()
    }
}

#[derive(Debug, Clone)]
pub struct ToolPaths {
    pub ffmpeg: Option<String>,
    pub ffprobe: Option<String>,
    pub ytdlp: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ToolInfo {
    pub available: bool,
    pub version: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ToolsReport {
    pub ffmpeg: ToolInfo,
    pub ffprobe: ToolInfo,
    pub ytdlp: ToolInfo,
}

struct CachedPaths {
    paths: ToolPaths,
    key: String,
    at: Instant,
}

struct CachedReport {
    report: ToolsReport,
    at: Instant,
}

pub struct ToolManager {
    base_dir: PathBuf,
    paths_cache: Mutex<Option<CachedPaths>>,
    inspect_cache: Mutex<Option<CachedReport>>,
}

impl ToolManager {
    pub fn new(base_dir: PathBuf) -> Self {
        Self {
            base_dir,
            paths_cache: Mutex::new(None),
            inspect_cache: Mutex::new(None),
        }
    }

    pub fn get_paths(&self, cfg: &Config) -> ToolPaths {
        let key = cfg.tools_folder.clone();
        let now = Instant::now();
        {
            let guard = self.paths_cache.lock().unwrap();
            if let Some(ref c) = *guard {
                if c.key == key && now.duration_since(c.at) < Duration::from_secs(10) {
                    return c.paths.clone();
                }
            }
        }
        let paths = ToolPaths {
            ffmpeg: resolve_binary("ffmpeg", cfg, &self.base_dir),
            ffprobe: resolve_binary("ffprobe", cfg, &self.base_dir),
            ytdlp: resolve_binary("yt-dlp", cfg, &self.base_dir),
        };
        let mut guard = self.paths_cache.lock().unwrap();
        *guard = Some(CachedPaths {
            paths: paths.clone(),
            key,
            at: now,
        });
        paths
    }

    pub fn invalidate_paths(&self) {
        *self.paths_cache.lock().unwrap() = None;
    }

    pub async fn inspect(&self, cfg: &Config, force: bool) -> ToolsReport {
        if !force {
            let guard = self.inspect_cache.lock().unwrap();
            if let Some(ref c) = *guard {
                if Instant::now().duration_since(c.at) < Duration::from_secs(60) {
                    return c.report.clone();
                }
            }
        }
        let paths = self.get_paths(cfg);
        let (ffv, fpv, ytv) = tokio::join!(
            read_version(paths.ffmpeg.as_deref(), &["-version"]),
            read_version(paths.ffprobe.as_deref(), &["-version"]),
            read_version(paths.ytdlp.as_deref(), &["--version"]),
        );
        let report = ToolsReport {
            ffmpeg: ToolInfo {
                available: paths.ffmpeg.is_some(),
                version: ffv,
                path: paths.ffmpeg.unwrap_or_default(),
            },
            ffprobe: ToolInfo {
                available: paths.ffprobe.is_some(),
                version: fpv,
                path: paths.ffprobe.unwrap_or_default(),
            },
            ytdlp: ToolInfo {
                available: paths.ytdlp.is_some(),
                version: ytv,
                path: paths.ytdlp.unwrap_or_default(),
            },
        };
        *self.inspect_cache.lock().unwrap() = Some(CachedReport {
            report: report.clone(),
            at: Instant::now(),
        });
        report
    }
}
