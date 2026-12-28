use axum::body::Body;
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use percent_encoding::percent_decode_str;
use serde::Serialize;
use sha1::{Digest, Sha1};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;
use tokio_util::io::ReaderStream;

pub fn mime_for_ext(ext_with_dot: &str) -> &'static str {
    match ext_with_dot.to_ascii_lowercase().as_str() {
        ".html" => "text/html; charset=utf-8",
        ".css" => "text/css; charset=utf-8",
        ".js" => "application/javascript; charset=utf-8",
        ".json" => "application/json; charset=utf-8",
        ".svg" => "image/svg+xml",
        ".png" => "image/png",
        ".jpg" | ".jpeg" => "image/jpeg",
        ".webp" => "image/webp",
        ".ico" => "image/x-icon",
        ".mp4" | ".m4v" => "video/mp4",
        ".webm" => "video/webm",
        ".ogv" => "video/ogg",
        ".mov" => "video/quicktime",
        ".mkv" => "video/x-matroska",
        ".avi" => "video/x-msvideo",
        ".mp3" => "audio/mpeg",
        ".m4a" => "audio/mp4",
        ".aac" => "audio/aac",
        ".flac" => "audio/flac",
        ".wav" => "audio/wav",
        ".ogg" => "audio/ogg",
        ".opus" => "audio/opus",
        ".vtt" => "text/vtt; charset=utf-8",
        ".woff2" => "font/woff2",
        ".woff" => "font/woff",
        ".ttf" => "font/ttf",
        ".otf" => "font/otf",
        _ => "application/octet-stream",
    }
}

pub fn ext_with_dot(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| format!(".{}", e.to_ascii_lowercase()))
        .unwrap_or_default()
}

pub fn json_response<T: Serialize>(status: StatusCode, data: &T) -> Response {
    let body = serde_json::to_vec(data).unwrap_or_else(|_| b"{}".to_vec());
    let len = body.len();
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "application/json; charset=utf-8")
        .header(header::CONTENT_LENGTH, len)
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(body))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

pub fn json_error(status: StatusCode, msg: impl Into<String>) -> Response {
    json_response(status, &serde_json::json!({ "error": msg.into() }))
}

/// Canonicalize a path and strip Windows `\\?\` verbatim prefix so paths and SHA-1 IDs
/// stay 100% compatible with existing Node.js JSON stores and external tools (ffmpeg/ffprobe).
pub fn canonicalize_clean(path: &Path) -> std::io::Result<PathBuf> {
    let canon = fs::canonicalize(path)?;
    #[cfg(windows)]
    {
        let s = canon.to_string_lossy();
        if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
            return Ok(PathBuf::from(format!(r"\\{}", rest)));
        }
        if let Some(rest) = s.strip_prefix(r"\\?\") {
            return Ok(PathBuf::from(rest));
        }
    }
    Ok(canon)
}

/// Check that `candidate` is strictly inside `root` (and not equal to `root` itself).
pub fn is_strictly_inside(root: &Path, candidate: &Path) -> bool {
    if cfg!(windows) {
        let r = root.to_string_lossy().to_ascii_lowercase();
        let c = candidate.to_string_lossy().to_ascii_lowercase();
        let r_trim = r.trim_end_matches(&['\\', '/'][..]);
        if c.len() <= r_trim.len() {
            return false;
        }
        if !c.starts_with(r_trim) {
            return false;
        }
        let next = c.as_bytes()[r_trim.len()];
        next == b'\\' || next == b'/'
    } else {
        match candidate.strip_prefix(root) {
            Ok(rel) => !rel.as_os_str().is_empty(),
            Err(_) => false,
        }
    }
}

pub fn relative_posix(root: &Path, full: &Path) -> Option<String> {
    if cfg!(windows) {
        let r = root.to_string_lossy().replace('\\', "/");
        let f = full.to_string_lossy().replace('\\', "/");
        let r_trim = r.trim_end_matches('/');
        if f.len() <= r_trim.len() {
            return None;
        }
        if !f[..r_trim.len()].eq_ignore_ascii_case(r_trim) {
            return None;
        }
        if f.as_bytes()[r_trim.len()] != b'/' {
            return None;
        }
        Some(f[r_trim.len() + 1..].to_string())
    } else {
        let rel = full.strip_prefix(root).ok()?;
        let s = rel.to_string_lossy().replace('\\', "/");
        if s.is_empty() { None } else { Some(s) }
    }
}

pub fn parse_json_body_bytes(bytes: &[u8]) -> Result<serde_json::Value, String> {
    let trimmed = std::str::from_utf8(bytes)
        .map_err(|_| "Invalid UTF-8 body.".to_string())?
        .trim();
    if trimmed.is_empty() {
        return Ok(serde_json::json!({}));
    }
    serde_json::from_str(trimmed).map_err(|_| "Invalid JSON payload.".to_string())
}

pub async fn send_static(
    method: &Method,
    headers: &HeaderMap,
    public_dir: &Path,
    pathname: &str,
) -> Option<Response> {
    let decoded = percent_decode_str(pathname).decode_utf8().ok()?;
    if decoded.contains('\0') {
        return None;
    }
    let rel_str = if decoded == "/" {
        "index.html"
    } else {
        decoded.trim_start_matches('/')
    };

    // Reject path traversal components before hitting filesystem
    let rel_path = Path::new(rel_str);
    for comp in rel_path.components() {
        match comp {
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
            _ => {}
        }
    }

    let full = public_dir.join(rel_path);
    let real_root = canonicalize_clean(public_dir).ok()?;
    let real_file = canonicalize_clean(&full).ok()?;
    if !is_strictly_inside(&real_root, &real_file) {
        return None;
    }

    let meta = fs::metadata(&real_file).ok()?;
    if !meta.is_file() {
        return None;
    }

    let size = meta.len();
    let mtime_ms = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis())
        .unwrap_or(0);

    let mut hasher = Sha1::new();
    hasher.update(format!("{}-{}", size, mtime_ms).as_bytes());
    let etag_hex = hex::encode(hasher.finalize());
    let etag = format!("\"{}\"", &etag_hex[..16]);

    if let Some(inm) = headers.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()) {
        if inm == etag {
            return Some(StatusCode::NOT_MODIFIED.into_response());
        }
    }

    let ext = ext_with_dot(&real_file);
    let mime = mime_for_ext(&ext);
    let cache_ctrl = if matches!(ext.as_str(), ".html" | ".css" | ".js") {
        "no-cache"
    } else {
        "public, max-age=3600"
    };

    let builder = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .header(header::CONTENT_LENGTH, size)
        .header(header::ETAG, HeaderValue::from_str(&etag).unwrap_or_else(|_| HeaderValue::from_static("\"0\"")))
        .header(header::CACHE_CONTROL, cache_ctrl);

    if *method == Method::HEAD || size == 0 {
        return builder.body(Body::empty()).ok();
    }

    if size <= 1024 * 1024 {
        let bytes = tokio::fs::read(&real_file).await.ok()?;
        return builder.body(Body::from(bytes)).ok();
    }

    let file = tokio::fs::File::open(&real_file).await.ok()?;
    let stream = ReaderStream::with_capacity(file, 64 * 1024);
    builder.body(Body::from_stream(stream)).ok()
}
