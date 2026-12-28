use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    #[serde(default = "default_mode")]
    pub mode: String,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default = "default_library_folder")]
    pub library_folder: String,
    #[serde(default = "default_download_folder")]
    pub download_folder: String,
    #[serde(default = "default_music_folder")]
    pub music_folder: String,
    #[serde(default = "default_audio_download_folder")]
    pub audio_download_folder: String,
    #[serde(default = "default_thumbnail_folder")]
    pub thumbnail_folder: String,
    #[serde(default = "default_tools_folder")]
    pub tools_folder: String,
    #[serde(default = "default_true")]
    pub include_subfolders: bool,
    #[serde(default)]
    pub lan_access: bool,
    #[serde(default)]
    pub lan_pin: String,
    #[serde(default)]
    pub public_token: String,
    #[serde(default = "default_max_concurrent_downloads")]
    pub max_concurrent_downloads: usize,
    #[serde(default = "default_max_streams")]
    pub max_streams: usize,
    #[serde(default = "default_max_total_jobs")]
    pub max_total_jobs: usize,
    #[serde(default = "default_max_playlist_items")]
    pub max_playlist_items: usize,
    #[serde(default = "default_buffer_ahead_sec")]
    pub buffer_ahead_sec: u64,
    #[serde(default = "default_container")]
    pub default_container: String,
    #[serde(default = "default_quality")]
    pub default_quality: String,
    #[serde(default = "default_true")]
    pub log_requests: bool,
    #[serde(default)]
    pub ytdlp_cookies_file: String,
    #[serde(default)]
    pub ytdlp_cookies_browser: String,
}

fn default_mode() -> String { "local".to_string() }
fn default_port() -> u16 { 8080 }
fn default_library_folder() -> String { "./Videos".to_string() }
fn default_download_folder() -> String { "./Videos".to_string() }
fn default_music_folder() -> String { "./Audios".to_string() }
fn default_audio_download_folder() -> String { "./Audios".to_string() }
fn default_thumbnail_folder() -> String { "./thumbnails".to_string() }
fn default_tools_folder() -> String { "./ffmpeg".to_string() }
fn default_true() -> bool { true }
fn default_max_concurrent_downloads() -> usize { 2 }
fn default_max_streams() -> usize { 4 }
fn default_max_total_jobs() -> usize { 6 }
fn default_max_playlist_items() -> usize { 50 }
fn default_buffer_ahead_sec() -> u64 { 8 }
fn default_container() -> String { "mkv".to_string() }
fn default_quality() -> String { "best".to_string() }

impl Default for Config {
    fn default() -> Self {
        Self {
            mode: default_mode(),
            port: default_port(),
            library_folder: default_library_folder(),
            download_folder: default_download_folder(),
            music_folder: default_music_folder(),
            audio_download_folder: default_audio_download_folder(),
            thumbnail_folder: default_thumbnail_folder(),
            tools_folder: default_tools_folder(),
            include_subfolders: true,
            lan_access: false,
            lan_pin: String::new(),
            public_token: String::new(),
            max_concurrent_downloads: 2,
            max_streams: 4,
            max_total_jobs: 6,
            max_playlist_items: 50,
            buffer_ahead_sec: 8,
            default_container: default_container(),
            default_quality: default_quality(),
            log_requests: true,
            ytdlp_cookies_file: String::new(),
            ytdlp_cookies_browser: String::new(),
        }
    }
}

pub fn linux_mount_root() -> String {
    std::env::var("MEDIA_MOUNT_ROOT")
        .unwrap_or_default()
        .trim_end_matches(&['/', '\\'][..])
        .to_string()
}

fn find_matching_linux_mount(rel_from_drive: &str) -> Option<String> {
    let mount_root = linux_mount_root();
    if !mount_root.is_empty() {
        let mapped = format!("{}/{}", mount_root, rel_from_drive);
        if Path::new(&mapped).exists() {
            return Some(mapped);
        }
    }
    let user = std::env::var("USER").unwrap_or_default();
    let mut bases = Vec::new();
    if !user.is_empty() {
        bases.push(format!("/run/media/{}", user));
    }
    bases.push("/run/media".to_string());
    if !user.is_empty() {
        bases.push(format!("/media/{}", user));
    }
    bases.push("/media".to_string());
    bases.push("/mnt".to_string());

    for base in bases {
        let bp = Path::new(&base);
        if !bp.is_dir() {
            continue;
        }
        if let Ok(entries) = fs::read_dir(bp) {
            for entry in entries.flatten() {
                if entry.path().is_dir() {
                    let candidate = entry.path().join(rel_from_drive);
                    if candidate.exists() {
                        return Some(candidate.to_string_lossy().to_string());
                    }
                }
            }
        }
    }
    None
}

pub fn resolve_relative(base_dir: &Path, raw: &str) -> PathBuf {
    let p = Path::new(raw);
    if p.is_absolute() {
        normalize_path(p)
    } else {
        normalize_path(&base_dir.join(p))
    }
}

pub fn normalize_path(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            c => out.push(c.as_os_str()),
        }
    }
    out
}

pub fn adapt_folder_for_platform(raw_path: &str, base_dir: &Path, fallback_rel: &str) -> String {
    let value = raw_path.trim();
    if value.is_empty() {
        return if fallback_rel.is_empty() {
            String::new()
        } else {
            resolve_relative(base_dir, fallback_rel).to_string_lossy().to_string()
        };
    }

    if !cfg!(windows) {
        let bytes = value.as_bytes();
        if bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && (bytes[2] == b'\\' || bytes[2] == b'/')
        {
            let rel_from_drive = value[2..].replace('\\', "/");
            let rel_from_drive = rel_from_drive.trim_start_matches('/');
            if let Some(mounted) = find_matching_linux_mount(rel_from_drive) {
                return mounted;
            }
            if !fallback_rel.is_empty() {
                let sibling = resolve_relative(base_dir, fallback_rel);
                if sibling.exists() {
                    return sibling.to_string_lossy().to_string();
                }
            }
            let mount_root = linux_mount_root();
            if !mount_root.is_empty() {
                return format!("{}/{}", mount_root, rel_from_drive);
            }
            if !fallback_rel.is_empty() {
                return resolve_relative(base_dir, fallback_rel).to_string_lossy().to_string();
            }
        }
        return value.to_string();
    }

    // Windows: translate configured Linux mount path back to D:\... or sibling fallback
    let mount_root = linux_mount_root();
    if !mount_root.is_empty() {
        let linux_prefix = format!("{}/", mount_root.trim_end_matches('/'));
        if value.starts_with(&linux_prefix) || value == mount_root {
            let rel_from_mount = value[mount_root.len()..]
                .trim_start_matches('/')
                .replace('/', "\\");
            let mapped = format!("D:\\{}", rel_from_mount);
            if Path::new(&mapped).exists() {
                return mapped;
            }
            if !fallback_rel.is_empty() {
                let sibling = resolve_relative(base_dir, fallback_rel);
                if sibling.exists() {
                    return sibling.to_string_lossy().to_string();
                }
            }
            return mapped;
        }
    }

    // Handle Linux mount paths like /run/media/... gracefully on Windows when MEDIA_MOUNT_ROOT isn't set
    if value.starts_with("/run/media/") || value.starts_with("/media/") || value.starts_with("/mnt/") {
        if !Path::new(value).exists() && !fallback_rel.is_empty() {
            let sibling = resolve_relative(base_dir, fallback_rel);
            if sibling.exists() {
                return sibling.to_string_lossy().to_string();
            }
        }
    }

    value.to_string()
}

pub fn is_valid_pin(pin: &str) -> bool {
    let len = pin.len();
    (4..=12).contains(&len) && pin.bytes().all(|b| b.is_ascii_digit())
}

pub fn load_config(base_dir: &Path) -> Config {
    let config_path = base_dir.join("config.json");
    let mut cfg: Config = fs::read_to_string(&config_path)
        .ok()
        .and_then(|raw| serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_default();

    if let Ok(v) = std::env::var("MODE") {
        if !v.is_empty() {
            cfg.mode = if v == "public" { "public".to_string() } else { "local".to_string() };
        }
    }
    if let Ok(v) = std::env::var("PORT") {
        if let Ok(p) = v.parse::<u16>() {
            if p > 0 {
                cfg.port = p;
            }
        }
    }
    if let Ok(v) = std::env::var("PUBLIC_TOKEN") {
        if !v.is_empty() {
            cfg.public_token = v;
        }
    }
    if let Ok(v) = std::env::var("LIBRARY_FOLDER") {
        if !v.is_empty() { cfg.library_folder = v; }
    }
    if let Ok(v) = std::env::var("DOWNLOAD_FOLDER") {
        if !v.is_empty() { cfg.download_folder = v; }
    }
    if let Ok(v) = std::env::var("MUSIC_FOLDER") {
        if !v.is_empty() { cfg.music_folder = v; }
    }
    if let Ok(v) = std::env::var("AUDIO_DOWNLOAD_FOLDER") {
        if !v.is_empty() { cfg.audio_download_folder = v; }
    }
    if let Ok(v) = std::env::var("THUMBNAIL_FOLDER") {
        if !v.is_empty() { cfg.thumbnail_folder = v; }
    }
    if let Ok(v) = std::env::var("TOOLS_FOLDER") {
        if !v.is_empty() { cfg.tools_folder = v; }
    }
    if let Ok(v) = std::env::var("YTDLP_COOKIES") {
        if !v.is_empty() { cfg.ytdlp_cookies_file = v; }
    }
    if let Ok(v) = std::env::var("YTDLP_COOKIES_BROWSER") {
        if !v.is_empty() { cfg.ytdlp_cookies_browser = v; }
    }

    cfg.library_folder = adapt_folder_for_platform(&cfg.library_folder, base_dir, "../Videos");
    cfg.download_folder = adapt_folder_for_platform(&cfg.download_folder, base_dir, "../Videos");
    cfg.music_folder = adapt_folder_for_platform(&cfg.music_folder, base_dir, "../Audios");
    let audio_raw = if cfg.audio_download_folder.trim().is_empty() {
        cfg.music_folder.clone()
    } else {
        cfg.audio_download_folder.clone()
    };
    cfg.audio_download_folder = adapt_folder_for_platform(&audio_raw, base_dir, "../Audios");
    cfg.thumbnail_folder = adapt_folder_for_platform(&cfg.thumbnail_folder, base_dir, "./thumbnails");
    cfg.tools_folder = adapt_folder_for_platform(&cfg.tools_folder, base_dir, "../ffmpeg");

    if cfg.lan_access && !is_valid_pin(&cfg.lan_pin) {
        cfg.lan_access = false;
    }

    cfg
}

pub fn save_config(base_dir: &Path, cfg: &Config) -> std::io::Result<()> {
    let config_path = base_dir.join("config.json");
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let tmp = base_dir.join(format!("config.json.{}.{}.tmp", std::process::id(), now_ms));
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    write_private_file(&tmp, json.as_bytes())?;
    atomic_replace(&tmp, &config_path)
}

pub fn write_private_file(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::write(path, data)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

pub fn atomic_replace(tmp: &Path, target: &Path) -> std::io::Result<()> {
    match fs::rename(tmp, target) {
        Ok(()) => Ok(()),
        Err(e) => {
            // On Windows, rename fails if target exists in older runtimes or under contention; retry after remove if needed.
            if cfg!(windows) {
                let _ = fs::remove_file(target);
                fs::rename(tmp, target).map_err(|_| e)
            } else {
                Err(e)
            }
        }
    }
}

pub fn run_setup(base_dir: &Path, auto_mode: bool, dry_run: bool) -> Result<(), String> {
    let videos_dir = base_dir.join("Videos");
    let audios_dir = base_dir.join("Audios");
    let thumbs_dir = base_dir.join("thumbnails");
    let ffmpeg_dir = base_dir.join("ffmpeg");

    println!("\n==============================================================");
    println!("  Media Hub (Rust) — Environment Setup");
    println!("==============================================================");
    println!("  Base folder:       {}", base_dir.display());
    println!("  Videos folder:     {}", videos_dir.display());
    println!("  Audios folder:     {}", audios_dir.display());
    println!("  Thumbnails folder: {}", thumbs_dir.display());
    println!("  Tools folder:      {}", ffmpeg_dir.display());

    if dry_run {
        println!("\n[CHECK] Dry-run complete. No files were modified.");
        return Ok(());
    }

    for dir in [&videos_dir, &audios_dir, &thumbs_dir, &ffmpeg_dir] {
        fs::create_dir_all(dir).map_err(|e| format!("Failed creating {}: {}", dir.display(), e))?;
    }

    let config_path = base_dir.join("config.json");
    if !config_path.exists() {
        let mut cfg = Config::default();
        cfg.library_folder = videos_dir.to_string_lossy().to_string();
        cfg.download_folder = videos_dir.to_string_lossy().to_string();
        cfg.music_folder = audios_dir.to_string_lossy().to_string();
        cfg.audio_download_folder = audios_dir.to_string_lossy().to_string();
        cfg.thumbnail_folder = thumbs_dir.to_string_lossy().to_string();
        cfg.tools_folder = ffmpeg_dir.to_string_lossy().to_string();
        save_config(base_dir, &cfg).map_err(|e| format!("Failed saving config.json: {}", e))?;
        println!("[OK] Created config.json");
    } else if !auto_mode {
        println!("[OK] Existing config.json preserved.");
    }

    Ok(())
}
