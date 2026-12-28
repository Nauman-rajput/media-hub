pub mod core;

use crate::core::audit::AuditLogger;
use crate::core::config::Config;
use crate::core::events::EventHub;
use crate::core::http::{ext_with_dot, json_error, json_response, mime_for_ext, parse_json_body_bytes};
use crate::core::jobs::JobLimiter;
use crate::core::net::assert_safe_url;
use crate::core::range::{send_range_file, RangeOptions};
use crate::core::security::{AccessContext, RateLimiter};
use crate::modules::library::LibraryModule;
use crate::modules::music::MusicModule;
use axum::body::Body;
use axum::http::{header, HeaderMap, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use core::{DownloadEvent, DownloadJob, DownloadManager};
use once_cell::sync::Lazy;
use regex::Regex;
use serde_json::json;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use tokio_util::io::ReaderStream;

pub struct DownloaderModule {
    manager: Arc<DownloadManager>,
    job_limiter: Arc<JobLimiter>,
    audit: Arc<AuditLogger>,
    rate_limit: Arc<RateLimiter>,
}

impl DownloaderModule {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        base_dir: &Path,
        get_config: Arc<dyn Fn() -> Config + Send + Sync>,
        event_hub: Arc<EventHub>,
        job_limiter: Arc<JobLimiter>,
        audit: Arc<AuditLogger>,
        rate_limit: Arc<RateLimiter>,
        library: Arc<LibraryModule>,
        music: Arc<MusicModule>,
    ) -> Self {
        let manager = DownloadManager::new(
            base_dir.to_path_buf(),
            base_dir.join("download-history.json"),
            get_config.clone(),
        );

        let mgr_weak = Arc::downgrade(&manager);
        let jl = job_limiter.clone();
        let eh = event_hub.clone();
        let lib = library.clone();
        let mus = music.clone();
        let cfg_fn = get_config.clone();

        manager.set_event_callback(Arc::new(move |ev| {
            if let Some(m) = mgr_weak.upgrade() {
                let active = m
                    .list_jobs()
                    .iter()
                    .filter(|j| {
                        matches!(
                            j.status.as_str(),
                            "queued" | "fetching" | "downloading" | "merging" | "converting"
                        )
                    })
                    .count();
                jl.set_active_downloads(active);
            }
            match ev {
                DownloadEvent::Job(job) => {
                    let is_completed = job.status == "completed";
                    let is_audio = job.mode == "audio";
                    let out_file = job.output_file.clone();
                    eh.broadcast(&json!({ "type": "job", "job": job }));
                    if is_completed {
                        eh.broadcast(&json!({ "type": "library-changed" }));
                        let cfg = cfg_fn();
                        let lib_c = lib.clone();
                        let mus_c = mus.clone();
                        tokio::spawn(async move {
                            lib_c.scan_all(&cfg, true).await;
                            if is_audio {
                                mus_c.on_audio_download_completed(&cfg, &out_file).await;
                            }
                        });
                    }
                }
                DownloadEvent::Removed(id) => {
                    eh.broadcast(&json!({ "type": "job-removed", "id": id }));
                }
            }
        }));

        Self {
            manager,
            job_limiter,
            audit,
            rate_limit,
        }
    }

    fn sync_active_count(&self) {
        let active = self
            .manager
            .list_jobs()
            .iter()
            .filter(|j| {
                matches!(
                    j.status.as_str(),
                    "queued" | "fetching" | "downloading" | "merging" | "converting"
                )
            })
            .count();
        self.job_limiter.set_active_downloads(active);
    }

    pub fn list_jobs(&self) -> Vec<DownloadJob> {
        self.manager.list_jobs()
    }

    pub fn close_all(&self) {
        self.manager.close_all();
    }

    pub async fn handle(
        &self,
        method: &Method,
        pathname: &str,
        query: &HashMap<String, String>,
        headers: &HeaderMap,
        body_bytes: &[u8],
        ctx: &AccessContext,
    ) -> Option<Response> {
        if *method == Method::POST && pathname == "/api/dl/inspect" {
            if !self.rate_limit.check(&format!("inspect:{}", ctx.peer_ip)) {
                return Some(json_error(StatusCode::TOO_MANY_REQUESTS, "Rate limit exceeded."));
            }
            let body = match parse_json_body_bytes(body_bytes) {
                Ok(v) => v,
                Err(e) => return Some(json_error(StatusCode::BAD_REQUEST, e)),
            };
            let url = body.get("url").and_then(|v| v.as_str()).unwrap_or("");
            let playlist = body.get("playlist").and_then(|v| v.as_bool()).unwrap_or(false);
            if let Err(e) = assert_safe_url(url).await {
                return Some(json_error(StatusCode::BAD_REQUEST, e));
            }
            return match self.manager.inspect(url, playlist).await {
                Ok(info) => Some(json_response(StatusCode::OK, &info)),
                Err(e) => Some(json_error(StatusCode::BAD_REQUEST, e)),
            };
        }

        if *method == Method::GET && pathname == "/api/dl/jobs" {
            return Some(json_response(
                StatusCode::OK,
                &json!({ "jobs": self.manager.list_jobs() }),
            ));
        }

        if *method == Method::POST && pathname == "/api/dl/jobs" {
            let body = match parse_json_body_bytes(body_bytes) {
                Ok(v) => v,
                Err(e) => return Some(json_error(StatusCode::BAD_REQUEST, e)),
            };
            let url = body.get("url").and_then(|v| v.as_str()).unwrap_or("");
            let validated = match assert_safe_url(url).await {
                Ok(v) => v,
                Err(e) => return Some(json_error(StatusCode::BAD_REQUEST, e)),
            };
            return match self.manager.enqueue(&body).await {
                Ok(job) => {
                    self.audit.log("download start", validated.parsed.host_str().unwrap_or(""));
                    self.sync_active_count();
                    Some(json_response(
                        StatusCode::OK,
                        &json!({ "id": job.id, "job": job }),
                    ))
                }
                Err(e) => Some(json_error(StatusCode::BAD_REQUEST, e)),
            };
        }

        if *method == Method::POST && pathname == "/api/dl/jobs/clear" {
            self.manager.clear_finished();
            self.sync_active_count();
            return Some(json_response(
                StatusCode::OK,
                &json!({ "jobs": self.manager.list_jobs() }),
            ));
        }

        static ACT_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^/api/dl/jobs/([^/]+)/(cancel|retry)$").unwrap());
        if *method == Method::POST && ACT_RE.is_match(pathname) {
            let caps = ACT_RE.captures(pathname).unwrap();
            let id = &caps[1];
            let act = &caps[2];
            let job = if act == "cancel" {
                self.manager.cancel_job(id)
            } else {
                self.manager.retry_job(id)
            };
            self.sync_active_count();
            return Some(json_response(StatusCode::OK, &json!({ "job": job })));
        }

        static DEL_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^/api/dl/jobs/([^/]+)$").unwrap());
        if *method == Method::DELETE && DEL_RE.is_match(pathname) {
            let id = &DEL_RE.captures(pathname).unwrap()[1];
            self.manager.remove_job(id);
            self.sync_active_count();
            return Some(json_response(StatusCode::OK, &json!({ "ok": true })));
        }

        if *method == Method::GET && pathname == "/api/dl/files" {
            let files = self.manager.list_downloaded_files(60);
            return Some(json_response(StatusCode::OK, &json!({ "files": files })));
        }

        if *method == Method::GET && pathname == "/api/dl/files/thumbnail" {
            let rel = query.get("path").map(String::as_str).unwrap_or("");
            let Some(fp) = self.manager.resolve_thumbnail_file(rel) else {
                return Some(StatusCode::NOT_FOUND.into_response());
            };
            let ext = ext_with_dot(&fp);
            let mime = mime_for_ext(&ext);
            let Ok(file) = tokio::fs::File::open(&fp).await else {
                return Some(StatusCode::NOT_FOUND.into_response());
            };
            return Some(
                Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, mime)
                    .header(header::CACHE_CONTROL, "public, max-age=86400")
                    .body(Body::from_stream(ReaderStream::new(file)))
                    .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()),
            );
        }

        if (*method == Method::GET || *method == Method::HEAD) && pathname == "/api/dl/files/stream" {
            let rel = query.get("path").map(String::as_str).unwrap_or("");
            let Some(fp) = self.manager.resolve_download_file(rel) else {
                return Some(json_error(StatusCode::NOT_FOUND, "File not found."));
            };
            let download = query.get("download").map(String::as_str) == Some("1");
            return Some(
                send_range_file(
                    method,
                    headers,
                    &fp,
                    RangeOptions {
                        download,
                        explicit_content_type: None,
                    },
                )
                .await,
            );
        }

        if *method == Method::POST && pathname == "/api/dl/open-folder" {
            if !ctx.local {
                return Some(json_error(StatusCode::FORBIDDEN, "Localhost only."));
            }
            let dir = self.manager.get_download_root("video");
            #[cfg(windows)]
            {
                let _ = std::process::Command::new("explorer.exe").arg(&dir).spawn();
            }
            return Some(json_response(
                StatusCode::OK,
                &json!({ "ok": true, "folder": dir.to_string_lossy() }),
            ));
        }

        None
    }
}
