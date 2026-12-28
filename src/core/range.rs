use crate::core::http::{ext_with_dot, mime_for_ext};
use axum::body::Body;
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use std::path::Path;
use tokio::io::{AsyncReadExt, AsyncSeekExt, SeekFrom};
use tokio_util::io::ReaderStream;

pub struct RangeOptions<'a> {
    pub download: bool,
    pub explicit_content_type: Option<&'a str>,
}

pub async fn send_range_file(
    method: &Method,
    headers: &HeaderMap,
    file_path: &Path,
    opts: RangeOptions<'_>,
) -> Response {
    let meta = match tokio::fs::metadata(file_path).await {
        Ok(m) if m.is_file() => m,
        _ => return (StatusCode::NOT_FOUND, "Not found").into_response(),
    };

    let ext = ext_with_dot(file_path);
    let content_type = opts
        .explicit_content_type
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| mime_for_ext(&ext));
    let total = meta.len();
    let is_head = *method == Method::HEAD;

    let disposition = if opts.download {
        let fname = file_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file")
            .replace('"', "");
        Some(format!("attachment; filename=\"{}\"", fname))
    } else {
        None
    };

    if let Some(range_val) = headers.get(header::RANGE).and_then(|v| v.to_str().ok()) {
        let range_str = range_val.trim();
        let Some(spec) = range_str.strip_prefix("bytes=") else {
            return range_416(total);
        };
        let Some((start_s, end_s)) = spec.split_once('-') else {
            return range_416(total);
        };
        if (start_s.is_empty() && end_s.is_empty()) || total == 0 {
            return range_416(total);
        }

        let (start, end): (u64, u64) = if start_s.is_empty() {
            // RFC 9110 suffix-byte range: bytes=-N
            let Ok(suffix_len) = end_s.parse::<u64>() else {
                return range_416(total);
            };
            if suffix_len == 0 {
                return range_416(total);
            }
            (total.saturating_sub(suffix_len), total - 1)
        } else {
            let Ok(s) = start_s.parse::<u64>() else {
                return range_416(total);
            };
            let e = if end_s.is_empty() {
                total - 1
            } else {
                let Ok(parsed_e) = end_s.parse::<u64>() else {
                    return range_416(total);
                };
                parsed_e.min(total - 1)
            };
            (s, e)
        };

        if start >= total || start > end {
            return range_416(total);
        }

        let chunk_len = end - start + 1;
        let mut builder = Response::builder()
            .status(StatusCode::PARTIAL_CONTENT)
            .header(header::CONTENT_RANGE, format!("bytes {}-{}/{}", start, end, total))
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::CONTENT_LENGTH, chunk_len)
            .header(header::CONTENT_TYPE, content_type)
            .header(header::CACHE_CONTROL, "no-store");

        if let Some(disp) = disposition {
            if let Ok(hv) = HeaderValue::from_str(&disp) {
                builder = builder.header(header::CONTENT_DISPOSITION, hv);
            }
        }

        if is_head {
            return builder.body(Body::empty()).unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
        }

        // Fast path for small-to-medium ranges (<= 512 KB): single blocking read avoids 16+ async pool hops
        if chunk_len <= 512 * 1024 {
            let fp = file_path.to_path_buf();
            let res = tokio::task::spawn_blocking(move || -> std::io::Result<Vec<u8>> {
                use std::io::{Read, Seek};
                let mut f = std::fs::File::open(fp)?;
                f.seek(SeekFrom::Start(start))?;
                let mut buf = vec![0u8; chunk_len as usize];
                let mut read_total = 0usize;
                while read_total < buf.len() {
                    let n = f.read(&mut buf[read_total..])?;
                    if n == 0 { break; }
                    read_total += n;
                }
                buf.truncate(read_total);
                Ok(buf)
            })
            .await;
            return match res {
                Ok(Ok(bytes)) => builder
                    .body(Body::from(bytes))
                    .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()),
                _ => (StatusCode::INTERNAL_SERVER_ERROR, "File read error").into_response(),
            };
        }

        let Ok(mut file) = tokio::fs::File::open(file_path).await else {
            return (StatusCode::INTERNAL_SERVER_ERROR, "File read error").into_response();
        };
        if file.seek(SeekFrom::Start(start)).await.is_err() {
            return (StatusCode::INTERNAL_SERVER_ERROR, "File read error").into_response();
        }
        let limited = file.take(chunk_len);
        let stream = ReaderStream::with_capacity(limited, 64 * 1024);
        return builder
            .body(Body::from_stream(stream))
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
    }

    let mut builder = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_LENGTH, total)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CACHE_CONTROL, "no-store");

    if let Some(disp) = disposition {
        if let Ok(hv) = HeaderValue::from_str(&disp) {
            builder = builder.header(header::CONTENT_DISPOSITION, hv);
        }
    }

    if is_head || total == 0 {
        return builder.body(Body::empty()).unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
    }

    if total <= 512 * 1024 {
        let Ok(bytes) = tokio::fs::read(file_path).await else {
            return (StatusCode::INTERNAL_SERVER_ERROR, "File read error").into_response();
        };
        return builder
            .body(Body::from(bytes))
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
    }

    let Ok(file) = tokio::fs::File::open(file_path).await else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "File read error").into_response();
    };
    let stream = ReaderStream::with_capacity(file, 64 * 1024);
    builder
        .body(Body::from_stream(stream))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn range_416(total: u64) -> Response {
    Response::builder()
        .status(StatusCode::RANGE_NOT_SATISFIABLE)
        .header(header::CONTENT_RANGE, format!("bytes */{}", total))
        .body(Body::empty())
        .unwrap_or_else(|_| StatusCode::RANGE_NOT_SATISFIABLE.into_response())
}
