use crate::core::http::{canonicalize_clean, ext_with_dot, is_strictly_inside};
use sha1::{Digest, Sha1};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, UNIX_EPOCH};

const MAX_DEPTH: usize = 6;
const MAX_FILES: usize = 2000;
const SCAN_TIME_CAP_MS: u64 = 5000;

pub fn audio_mime(ext_with_dot: &str) -> Option<&'static str> {
    match ext_with_dot.to_ascii_lowercase().as_str() {
        ".mp3" => Some("audio/mpeg"),
        ".m4a" => Some("audio/mp4"),
        ".aac" => Some("audio/aac"),
        ".flac" => Some("audio/flac"),
        ".wav" => Some("audio/wav"),
        ".ogg" => Some("audio/ogg"),
        ".opus" => Some("audio/opus"),
        ".webm" => Some("audio/webm"),
        _ => None,
    }
}

pub fn is_audio_ext(ext_with_dot: &str) -> bool {
    audio_mime(ext_with_dot).is_some()
}

pub fn make_track_id(real_path: &Path) -> String {
    let raw = real_path.to_string_lossy();
    let norm = if cfg!(windows) {
        raw.to_ascii_lowercase()
    } else {
        raw.to_string()
    };
    let mut hasher = Sha1::new();
    hasher.update(norm.as_bytes());
    hex::encode(hasher.finalize())[..16].to_string()
}

pub fn resolve_real_root(folder: &Path) -> Option<PathBuf> {
    let meta = fs::symlink_metadata(folder).ok()?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return None;
    }
    canonicalize_clean(folder).ok()
}

#[derive(Debug, Clone)]
pub struct ScannedAudio {
    pub id: String,
    pub file_path: PathBuf,
    pub root_path: PathBuf,
    pub name: String,
    pub ext: String,
    pub mime: &'static str,
    pub size: u64,
    pub mtime_ms: f64,
    pub source: String,
}

pub fn scan_music_root(folder: &Path, source: &str, include_subfolders: bool) -> Vec<ScannedAudio> {
    let Some(real_root) = resolve_real_root(folder) else {
        return Vec::new();
    };
    let deadline = Instant::now() + Duration::from_millis(SCAN_TIME_CAP_MS);
    let mut results = Vec::new();
    let mut seen_real: HashSet<String> = HashSet::new();

    #[allow(clippy::too_many_arguments)]
    fn walk(
        dir: &Path,
        depth: usize,
        real_root: &Path,
        source: &str,
        include_subfolders: bool,
        deadline: Instant,
        results: &mut Vec<ScannedAudio>,
        seen_real: &mut HashSet<String>,
    ) {
        if results.len() >= MAX_FILES || Instant::now() > deadline {
            return;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            if results.len() >= MAX_FILES || Instant::now() > deadline {
                return;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || name == "node_modules" || name == "thumbnails" {
                continue;
            }
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            let full = entry.path();
            if ft.is_dir() {
                if include_subfolders && depth < MAX_DEPTH {
                    walk(&full, depth + 1, real_root, source, include_subfolders, deadline, results, seen_real);
                }
                continue;
            }
            if !ft.is_file() {
                continue;
            }
            let ext_dot = ext_with_dot(&full);
            let Some(mime) = audio_mime(&ext_dot) else {
                continue;
            };
            let Ok(real_file) = canonicalize_clean(&full) else {
                continue;
            };
            if !is_strictly_inside(real_root, &real_file) {
                continue;
            }
            let Ok(stat) = fs::metadata(&real_file) else {
                continue;
            };
            if !stat.is_file() || stat.len() == 0 {
                continue;
            }
            let key = if cfg!(windows) {
                real_file.to_string_lossy().to_ascii_lowercase()
            } else {
                real_file.to_string_lossy().to_string()
            };
            if !seen_real.insert(key) {
                continue;
            }
            let mtime_ms = stat
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs_f64() * 1000.0)
                .unwrap_or(0.0);

            results.push(ScannedAudio {
                id: make_track_id(&real_file),
                file_path: real_file,
                root_path: real_root.to_path_buf(),
                name,
                ext: ext_dot.trim_start_matches('.').to_string(),
                mime,
                size: stat.len(),
                mtime_ms,
                source: source.to_string(),
            });
        }
    }

    walk(&real_root, 0, &real_root, source, include_subfolders, deadline, &mut results, &mut seen_real);
    results
}

#[derive(Debug, Clone)]
pub struct VerifiedTrack {
    pub real_path: PathBuf,
    pub mime: &'static str,
    pub ext: String,
}

pub fn verify_track_path(file_path: &Path, allowed_folders: &[PathBuf]) -> Option<VerifiedTrack> {
    let lst = fs::symlink_metadata(file_path).ok()?;
    if lst.file_type().is_symlink() || !lst.is_file() {
        return None;
    }
    let real_file = canonicalize_clean(file_path).ok()?;
    let ext_dot = ext_with_dot(&real_file);
    let mime = audio_mime(&ext_dot)?;
    for folder in allowed_folders {
        if let Some(real_root) = resolve_real_root(folder) {
            if is_strictly_inside(&real_root, &real_file) {
                return Some(VerifiedTrack {
                    real_path: real_file,
                    mime,
                    ext: ext_dot.trim_start_matches('.').to_string(),
                });
            }
        }
    }
    None
}
