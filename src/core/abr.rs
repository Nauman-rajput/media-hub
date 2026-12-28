use crate::core::net::assert_safe_url;
use crate::core::tool_manager::configure_hidden_command;
use crate::modules::bridge::remote_stream::{build_ffmpeg_headers, select_remote_streams, ResolvedRemote};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::AsyncReadExt;
use tokio::process::{Child, Command};
use tokio::sync::{Mutex, Notify};

pub const SEG_DURATION: u64 = 2;
const MAX_CACHE_AHEAD_SEGS: i64 = 6;
const PRODUCER_IDLE_MS: u64 = 45_000;
pub const QUALITY_ORDER: &[&str] = &["360", "480", "720", "1080"];

#[derive(Debug, Clone, Copy)]
pub struct QualityPreset {
    pub width: u32,
    pub height: u32,
    pub crf: &'static str,
    pub maxrate: &'static str,
    pub bufsize: &'static str,
    pub audio: &'static str,
}

pub fn quality_preset(q: &str) -> QualityPreset {
    match q {
        "360" => QualityPreset { width: 640, height: 360, crf: "26", maxrate: "900k", bufsize: "1800k", audio: "96k" },
        "480" => QualityPreset { width: 854, height: 480, crf: "25", maxrate: "1500k", bufsize: "3000k", audio: "128k" },
        "1080" => QualityPreset { width: 1920, height: 1080, crf: "22", maxrate: "5500k", bufsize: "11000k", audio: "192k" },
        _ => QualityPreset { width: 1280, height: 720, crf: "23", maxrate: "3000k", bufsize: "6000k", audio: "160k" },
    }
}

fn find_box_recursive<'a>(buf: &'a [u8], start: usize, end: usize, target: &[u8; 4]) -> Option<&'a [u8]> {
    let mut off = start;
    while off + 8 <= end {
        let mut size = u32::from_be_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]]) as usize;
        let box_type = &buf[off + 4..off + 8];
        let mut header_len = 8usize;
        if size == 1 {
            if off + 16 > end {
                break;
            }
            size = u64::from_be_bytes([
                buf[off + 8], buf[off + 9], buf[off + 10], buf[off + 11],
                buf[off + 12], buf[off + 13], buf[off + 14], buf[off + 15],
            ]) as usize;
            header_len = 16;
        } else if size == 0 {
            size = end - off;
        }
        if size < header_len || off + size > end {
            break;
        }
        let box_end = off + size;
        if box_type == target {
            return Some(&buf[off..box_end]);
        }
        let child_offset: Option<usize> = match box_type {
            b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl" | b"edts" | b"mvex" | b"dinf" => {
                Some(off + header_len)
            }
            b"stsd" => Some(off + header_len + 8),
            b"avc1" | b"avc3" | b"hvc1" | b"hev1" => Some(off + header_len + 78),
            b"mp4a" | b"enca" => Some(off + header_len + 28),
            _ => None,
        };
        if let Some(co) = child_offset {
            if co < box_end {
                if let Some(found) = find_box_recursive(buf, co, box_end, target) {
                    return Some(found);
                }
            }
        }
        off = box_end;
    }
    None
}

pub fn extract_mime_from_init(init_box: &[u8]) -> String {
    if init_box.len() < 16 {
        return "video/mp4; codecs=\"avc1.4d401f, mp4a.40.2\"".to_string();
    }
    let mut video_codec = "avc1.4d401f".to_string();
    if let Some(avcc) = find_box_recursive(init_box, 0, init_box.len(), b"avcC") {
        if avcc.len() >= 12 {
            video_codec = format!("avc1.{:02x}{:02x}{:02x}", avcc[9], avcc[10], avcc[11]);
        }
    }
    let has_mp4a = find_box_recursive(init_box, 0, init_box.len(), b"mp4a").is_some();
    let codecs = if has_mp4a {
        format!("{}, mp4a.40.2", video_codec)
    } else {
        video_codec
    };
    format!("video/mp4; codecs=\"{}\"", codecs)
}

pub struct BoxParserState {
    pub pending: Vec<u8>,
}

impl BoxParserState {
    pub fn new() -> Self {
        Self { pending: Vec::new() }
    }
}

pub fn parse_top_level_boxes<F>(state: &mut BoxParserState, chunk: &[u8], mut on_box: F)
where
    F: FnMut(&str, &[u8]),
{
    state.pending.extend_from_slice(chunk);
    let mut off = 0usize;
    while off + 8 <= state.pending.len() {
        let mut size = u32::from_be_bytes([
            state.pending[off],
            state.pending[off + 1],
            state.pending[off + 2],
            state.pending[off + 3],
        ]) as usize;
        let mut header_len = 8usize;
        if size == 1 {
            if off + 16 > state.pending.len() {
                break;
            }
            size = u64::from_be_bytes([
                state.pending[off + 8], state.pending[off + 9], state.pending[off + 10], state.pending[off + 11],
                state.pending[off + 12], state.pending[off + 13], state.pending[off + 14], state.pending[off + 15],
            ]) as usize;
            header_len = 16;
        }
        if size < header_len || off + size > state.pending.len() {
            break;
        }
        let type_str = std::str::from_utf8(&state.pending[off + 4..off + 8]).unwrap_or("");
        on_box(type_str, &state.pending[off..off + size]);
        off += size;
    }
    if off > 0 {
        state.pending.drain(..off);
    }
}

#[derive(Clone)]
pub enum AbrEntry {
    File {
        id: String,
        local_path: String,
        title: String,
    },
    Remote {
        id: String,
        resolved: ResolvedRemote,
    },
}

impl AbrEntry {
    pub fn id(&self) -> &str {
        match self {
            AbrEntry::File { id, .. } => id,
            AbrEntry::Remote { id, .. } => id,
        }
    }
    pub fn display_title(&self) -> String {
        match self {
            AbrEntry::File { title, local_path, .. } => {
                if !title.is_empty() {
                    title.clone()
                } else {
                    Path::new(local_path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("stream")
                        .to_string()
                }
            }
            AbrEntry::Remote { resolved, .. } => resolved.title.clone(),
        }
    }
}

#[derive(Debug)]
pub struct AbrError {
    pub status_code: u16,
    pub message: String,
}

impl AbrError {
    pub fn new(status_code: u16, message: impl Into<String>) -> Self {
        Self {
            status_code,
            message: message.into(),
        }
    }
}

pub struct AbrSegmentResult {
    pub eof: bool,
    pub empty: bool,
    pub seg_index: usize,
    pub quality: String,
    pub producer_start: u64,
    pub mime: String,
    pub has_init: bool,
    pub data: Vec<u8>,
}

struct ProducerState {
    entry_id: String,
    quality: String,
    start_seg: usize,
    producer_start: u64,
    emitted_count: usize,
    last_requested_seg: i64,
    init_boxes: Vec<Vec<u8>>,
    init_box: Option<Vec<u8>>,
    mime: String,
    current_moof: Option<Vec<u8>>,
    segments: HashMap<usize, Vec<u8>>,
    eof: bool,
    closed: bool,
    error_message: String,
    last_used: Instant,
    child_alive: bool,
    kill_tx: Option<tokio::sync::oneshot::Sender<()>>,
}

struct ProducerHandle {
    state: Mutex<ProducerState>,
    notify: Notify,
    backpressure: Notify,
}

impl ProducerHandle {
    async fn destroy(&self, reason: &str) {
        let mut st = self.state.lock().await;
        if st.closed {
            return;
        }
        st.closed = true;
        st.child_alive = false;
        if st.error_message.is_empty() && !reason.is_empty() {
            st.error_message = reason.to_string();
        }
        if let Some(tx) = st.kill_tx.take() {
            let _ = tx.send(());
        }
        drop(st);
        self.notify.notify_waiters();
        self.backpressure.notify_waiters();
    }
}

pub struct AbrManager {
    sessions: Mutex<HashMap<String, Arc<ProducerHandle>>>,
    session_locks: Mutex<HashMap<String, Arc<Mutex<()>>>>,
}

impl AbrManager {
    pub fn new() -> Self {
        Self {
            sessions: Mutex::new(HashMap::new()),
            session_locks: Mutex::new(HashMap::new()),
        }
    }

    async fn get_session_lock(&self, key: &str) -> Arc<Mutex<()>> {
        let mut locks = self.session_locks.lock().await;
        locks
            .entry(key.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(())))
            .clone()
    }

    async fn build_producer_args(
        entry: &AbrEntry,
        quality: &str,
        start_seg: usize,
        max_streams: usize,
    ) -> Result<Vec<String>, AbrError> {
        let preset = quality_preset(quality);
        let start_sec = (start_seg as u64) * SEG_DURATION;
        let threads = if max_streams == 1 { "0" } else { "2" };
        let scale_expr = format!(
            "scale=w=min(if(gte(iw\\,ih)\\,{}\\,{})\\,iw):h=min(if(gte(iw\\,ih)\\,{}\\,{})\\,ih):force_original_aspect_ratio=decrease:force_divisible_by=2",
            preset.width, preset.height, preset.height, preset.width
        );

        let encode_tail: Vec<String> = vec![
            "-sn".into(),
            "-vf".into(), scale_expr,
            "-c:v".into(), "libx264".into(),
            "-profile:v".into(), "high".into(),
            "-level:v".into(), "4.1".into(),
            "-preset".into(), "veryfast".into(),
            "-tune".into(), "zerolatency".into(),
            "-g".into(), "240".into(),
            "-keyint_min".into(), "240".into(),
            "-sc_threshold".into(), "0".into(),
            "-force_key_frames".into(), format!("expr:gte(t,n_forced*{})", SEG_DURATION),
            "-crf".into(), preset.crf.into(),
            "-maxrate".into(), preset.maxrate.into(),
            "-bufsize".into(), preset.bufsize.into(),
            "-threads".into(), threads.into(),
            "-pix_fmt".into(), "yuv420p".into(),
            "-c:a".into(), "aac".into(),
            "-ar".into(), "48000".into(),
            "-ac".into(), "2".into(),
            "-b:a".into(), preset.audio.into(),
            "-flush_packets".into(), "1".into(),
            "-movflags".into(), "frag_keyframe+empty_moov+default_base_moof".into(),
            "-f".into(), "mp4".into(),
            "pipe:1".into(),
        ];

        match entry {
            AbrEntry::File { local_path, .. } => {
                let mut args = vec![
                    "-hide_banner".into(), "-loglevel".into(), "error".into(), "-nostats".into(),
                    "-probesize".into(), "1000000".into(), "-analyzeduration".into(), "1500000".into(),
                ];
                if start_sec > 0 {
                    args.push("-ss".into());
                    args.push(start_sec.to_string());
                }
                args.push("-i".into());
                args.push(local_path.clone());
                args.push("-map".into());
                args.push("0:v:0".into());
                args.push("-map".into());
                args.push("0:a:0?".into());
                args.extend(encode_tail);
                Ok(args)
            }
            AbrEntry::Remote { resolved, .. } => {
                let selected = select_remote_streams(resolved, quality)
                    .map_err(|e| AbrError::new(422, e))?;
                assert_safe_url(&selected.video_url)
                    .await
                    .map_err(|e| AbrError::new(400, e))?;
                if let Some(ref au) = selected.audio_url {
                    assert_safe_url(au)
                        .await
                        .map_err(|e| AbrError::new(400, e))?;
                }
                let headers_arg = build_ffmpeg_headers(&selected.headers);
                let add_input = |url: &str| -> Vec<String> {
                    let mut part = vec![
                        "-protocol_whitelist".into(), "http,https,tcp,tls,crypto".into(),
                        "-thread_queue_size".into(), "1024".into(),
                        "-probesize".into(), "1000000".into(),
                        "-analyzeduration".into(), "1500000".into(),
                    ];
                    if !headers_arg.is_empty() {
                        part.push("-headers".into());
                        part.push(headers_arg.clone());
                    }
                    if !selected.is_hls {
                        part.extend([
                            "-reconnect".into(), "1".into(),
                            "-reconnect_streamed".into(), "1".into(),
                            "-reconnect_on_network_error".into(), "1".into(),
                            "-reconnect_delay_max".into(), "5".into(),
                        ]);
                    }
                    if start_sec > 0 && !resolved.is_live {
                        part.push("-ss".into());
                        part.push(start_sec.to_string());
                    }
                    part.push("-i".into());
                    part.push(url.to_string());
                    part
                };
                let mut args = vec![
                    "-hide_banner".into(), "-loglevel".into(), "error".into(), "-nostats".into(),
                ];
                args.extend(add_input(&selected.video_url));
                if let Some(ref au) = selected.audio_url {
                    args.extend(add_input(au));
                }
                args.push("-map".into());
                args.push("0:v:0".into());
                args.push("-map".into());
                args.push(if selected.audio_url.is_some() { "1:a:0?".into() } else { "0:a:0?".into() });
                args.extend(encode_tail);
                Ok(args)
            }
        }
    }

    async fn evict_excess_producers(
        &self,
        keep_key: &str,
        max_streams: usize,
        external_streams: usize,
    ) -> Result<(), AbrError> {
        let limit = max_streams.max(1);
        let allowed = limit.saturating_sub(external_streams);
        let mut to_destroy = Vec::new();
        {
            let mut sessions = self.sessions.lock().await;
            if allowed == 0 {
                let keys: Vec<String> = sessions.keys().filter(|k| k.as_str() != keep_key).cloned().collect();
                for k in keys {
                    if let Some(p) = sessions.remove(&k) {
                        to_destroy.push(p);
                    }
                }
                if external_streams >= limit {
                    drop(sessions);
                    for p in to_destroy {
                        p.destroy("Replaced by a newer stream.").await;
                    }
                    return Err(AbrError::new(429, "Max concurrent streams reached."));
                }
            } else if sessions.len() >= allowed {
                let mut entries: Vec<(String, Instant)> = Vec::new();
                for (k, p) in sessions.iter() {
                    let lu = p.state.lock().await.last_used;
                    entries.push((k.clone(), lu));
                }
                entries.sort_by_key(|(_, lu)| *lu);
                for (k, _) in entries {
                    if sessions.len() < allowed {
                        break;
                    }
                    if k == keep_key {
                        continue;
                    }
                    if let Some(p) = sessions.remove(&k) {
                        to_destroy.push(p);
                    }
                }
            }
        }
        for p in to_destroy {
            p.destroy("Replaced by a newer stream.").await;
        }
        Ok(())
    }

    async fn spawn_producer(
        self: &Arc<Self>,
        session_key: &str,
        entry: &AbrEntry,
        quality: &str,
        start_seg: usize,
        ffmpeg_bin: &str,
        max_streams: usize,
        external_streams: usize,
    ) -> Result<Arc<ProducerHandle>, AbrError> {
        self.evict_excess_producers(session_key, max_streams, external_streams).await?;
        let args = Self::build_producer_args(entry, quality, start_seg, max_streams.max(1)).await?;

        let mut cmd = Command::new(ffmpeg_bin);
        cmd.args(&args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        configure_hidden_command(&mut cmd);

        let mut child: Child = cmd
            .spawn()
            .map_err(|e| AbrError::new(422, format!("Failed to start FFmpeg: {}", e)))?;

        let stdout = child.stdout.take().ok_or_else(|| AbrError::new(422, "FFmpeg stdout unavailable."))?;
        let stderr = child.stderr.take();
        let (kill_tx, mut kill_rx) = tokio::sync::oneshot::channel::<()>();

        let producer = Arc::new(ProducerHandle {
            state: Mutex::new(ProducerState {
                entry_id: entry.id().to_string(),
                quality: quality.to_string(),
                start_seg,
                producer_start: (start_seg as u64) * SEG_DURATION,
                emitted_count: 0,
                last_requested_seg: (start_seg as i64) - 1,
                init_boxes: Vec::new(),
                init_box: None,
                mime: "video/mp4; codecs=\"avc1.4d401f, mp4a.40.2\"".to_string(),
                current_moof: None,
                segments: HashMap::new(),
                eof: false,
                closed: false,
                error_message: String::new(),
                last_used: Instant::now(),
                child_alive: true,
                kill_tx: Some(kill_tx),
            }),
            notify: Notify::new(),
            backpressure: Notify::new(),
        });

        self.sessions.lock().await.insert(session_key.to_string(), producer.clone());

        let prod_for_task = producer.clone();
        let mgr_for_idle = self.clone();
        let key_for_idle = session_key.to_string();

        // Idle watchdog
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(5)).await;
                let (closed, idle_elapsed) = {
                    let st = prod_for_task.state.lock().await;
                    (st.closed || st.eof, st.last_used.elapsed())
                };
                if closed {
                    break;
                }
                if idle_elapsed >= Duration::from_millis(PRODUCER_IDLE_MS) {
                    {
                        let mut sessions = mgr_for_idle.sessions.lock().await;
                        if let Some(cur) = sessions.get(&key_for_idle) {
                            if Arc::ptr_eq(cur, &prod_for_task) {
                                sessions.remove(&key_for_idle);
                            }
                        }
                    }
                    prod_for_task.destroy("ABR producer idle timeout.").await;
                    break;
                }
            }
        });

        // Reader + stderr + child lifecycle task
        let prod_reader = producer.clone();
        tokio::spawn(async move {
            let stderr_handle = tokio::spawn(async move {
                let mut err_buf = String::new();
                if let Some(mut se) = stderr {
                    let mut chunk = [0u8; 2048];
                    while let Ok(n) = se.read(&mut chunk).await {
                        if n == 0 { break; }
                        err_buf.push_str(&String::from_utf8_lossy(&chunk[..n]));
                        if err_buf.len() > 2000 {
                            let start = err_buf.len() - 1500;
                            err_buf = err_buf[start..].to_string();
                        }
                    }
                }
                err_buf
            });

            let mut stdout = stdout;
            let mut parse_state = BoxParserState::new();
            let mut read_buf = [0u8; 32 * 1024];

            loop {
                // Backpressure: pause reading if too far ahead
                loop {
                    let should_wait = {
                        let st = prod_reader.state.lock().await;
                        if st.closed {
                            false
                        } else {
                            let highest = (st.start_seg as i64) + (st.emitted_count as i64) - 1;
                            highest - st.last_requested_seg >= MAX_CACHE_AHEAD_SEGS
                        }
                    };
                    if !should_wait {
                        break;
                    }
                    tokio::select! {
                        _ = prod_reader.backpressure.notified() => {},
                        _ = &mut kill_rx => {
                            let _ = child.kill().await;
                            let mut st = prod_reader.state.lock().await;
                            st.closed = true;
                            st.child_alive = false;
                            prod_reader.notify.notify_waiters();
                            return;
                        }
                    }
                }

                let read_res = tokio::select! {
                    r = stdout.read(&mut read_buf) => r,
                    _ = &mut kill_rx => {
                        let _ = child.kill().await;
                        let mut st = prod_reader.state.lock().await;
                        st.closed = true;
                        st.child_alive = false;
                        prod_reader.notify.notify_waiters();
                        return;
                    }
                };

                match read_res {
                    Ok(0) => break,
                    Ok(n) => {
                        let mut st = prod_reader.state.lock().await;
                        if st.closed {
                            break;
                        }
                        let mut woke = false;
                        parse_top_level_boxes(&mut parse_state, &read_buf[..n], |box_type, box_bytes| {
                            if box_type == "ftyp" || box_type == "moov" {
                                st.init_boxes.push(box_bytes.to_vec());
                                if box_type == "moov" {
                                    let mut full = Vec::new();
                                    for b in &st.init_boxes {
                                        full.extend_from_slice(b);
                                    }
                                    st.mime = extract_mime_from_init(&full);
                                    st.init_box = Some(full);
                                }
                            } else if box_type == "moof" {
                                st.current_moof = Some(box_bytes.to_vec());
                            } else if box_type == "mdat" {
                                if let Some(moof) = st.current_moof.take() {
                                    let seg_idx = st.start_seg + st.emitted_count;
                                    st.emitted_count += 1;
                                    let mut data = Vec::with_capacity(moof.len() + box_bytes.len());
                                    data.extend_from_slice(&moof);
                                    data.extend_from_slice(box_bytes);
                                    st.segments.insert(seg_idx, data);
                                    woke = true;
                                }
                            }
                        });
                        drop(st);
                        if woke {
                            prod_reader.notify.notify_waiters();
                        }
                    }
                    Err(_) => break,
                }
            }

            let status = child.wait().await;
            let stderr_text = stderr_handle.await.unwrap_or_default();
            let mut st = prod_reader.state.lock().await;
            st.child_alive = false;
            if !st.closed {
                let code = status.ok().and_then(|s| s.code()).unwrap_or(-1);
                if code == 0 || st.emitted_count > 0 {
                    st.eof = true;
                } else {
                    st.error_message = if !stderr_text.trim().is_empty() {
                        stderr_text.trim().to_string()
                    } else {
                        format!("FFmpeg exited with code {}", code)
                    };
                    st.closed = true;
                }
            }
            drop(st);
            prod_reader.notify.notify_waiters();
        });

        Ok(producer)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn get_segment(
        self: &Arc<Self>,
        session_key: &str,
        entry: &AbrEntry,
        quality: &str,
        seg_index: usize,
        need_init: bool,
        ffmpeg_bin: &str,
        max_streams: usize,
        external_streams: usize,
    ) -> Result<AbrSegmentResult, AbrError> {
        if !QUALITY_ORDER.contains(&quality) {
            return Err(AbrError::new(400, "Invalid ABR quality."));
        }

        let lock = self.get_session_lock(session_key).await;
        let mut force_init = false;
        let producer = {
            let _guard = lock.lock().await;
            let existing = self.sessions.lock().await.get(session_key).cloned();
            let is_hit_or_near = if let Some(ref prod) = existing {
                let st = prod.state.lock().await;
                let highest_produced = (st.start_seg as i64) + (st.emitted_count as i64) - 1;
                !st.closed
                    && st.quality == quality
                    && (st.segments.contains_key(&seg_index)
                        || (seg_index >= st.start_seg
                            && (seg_index as i64) <= highest_produced + 4
                            && !st.eof))
            } else {
                false
            };

            if is_hit_or_near {
                existing.unwrap()
            } else {
                if let Some(old) = self.sessions.lock().await.remove(session_key) {
                    old.destroy("ABR switched quality or seek position.").await;
                }
                force_init = true;
                self.spawn_producer(
                    session_key,
                    entry,
                    quality,
                    seg_index,
                    ffmpeg_bin,
                    max_streams,
                    external_streams,
                )
                .await?
            }
        };

        {
            let mut st = producer.state.lock().await;
            st.last_used = Instant::now();
            if (seg_index as i64) > st.last_requested_seg {
                st.last_requested_seg = seg_index as i64;
            }
        }
        producer.backpressure.notify_waiters();

        loop {
            let notified = producer.notify.notified();
            {
                let mut st = producer.state.lock().await;
                if let Some(seg_data) = st.segments.get(&seg_index).cloned() {
                    st.segments.retain(|&k, _| k + 1 >= seg_index);
                    let include_init = (need_init || force_init || seg_index == st.start_seg) && st.init_box.is_some();
                    let data = if include_init {
                        let init = st.init_box.as_ref().unwrap();
                        let mut out = Vec::with_capacity(init.len() + seg_data.len());
                        out.extend_from_slice(init);
                        out.extend_from_slice(&seg_data);
                        out
                    } else {
                        seg_data
                    };
                    let is_last = st.eof && st.emitted_count > 0 && seg_index == st.start_seg + st.emitted_count - 1;
                    return Ok(AbrSegmentResult {
                        eof: is_last,
                        empty: false,
                        seg_index,
                        quality: quality.to_string(),
                        producer_start: st.producer_start,
                        mime: st.mime.clone(),
                        has_init: include_init,
                        data,
                    });
                }
                if st.eof {
                    return Ok(AbrSegmentResult {
                        eof: true,
                        empty: true,
                        seg_index,
                        quality: quality.to_string(),
                        producer_start: st.producer_start,
                        mime: st.mime.clone(),
                        has_init: false,
                        data: Vec::new(),
                    });
                }
                if st.closed || !st.error_message.is_empty() {
                    let msg = if st.error_message.is_empty() {
                        "ABR stream interrupted.".to_string()
                    } else {
                        st.error_message.clone()
                    };
                    return Err(AbrError::new(422, msg));
                }
            }
            notified.await;
        }
    }

    pub async fn active_count(&self) -> usize {
        let prods: Vec<Arc<ProducerHandle>> = self.sessions.lock().await.values().cloned().collect();
        let mut n = 0;
        for p in prods {
            let st = p.state.lock().await;
            if !st.closed && st.child_alive {
                n += 1;
            }
        }
        n
    }

    pub async fn close_session_prefix(&self, entry_id: &str) {
        let mut to_destroy = Vec::new();
        {
            let mut sessions = self.sessions.lock().await;
            let mut remove_keys = Vec::new();
            for (k, p) in sessions.iter() {
                if p.state.lock().await.entry_id == entry_id {
                    remove_keys.push(k.clone());
                }
            }
            for k in remove_keys {
                if let Some(p) = sessions.remove(&k) {
                    to_destroy.push(p);
                }
            }
        }
        for p in to_destroy {
            p.destroy("Stream entry removed.").await;
        }
    }

    pub async fn close_all(&self) {
        let all: Vec<Arc<ProducerHandle>> = {
            let mut sessions = self.sessions.lock().await;
            sessions.drain().map(|(_, v)| v).collect()
        };
        for p in all {
            p.destroy("Server closed.").await;
        }
    }
}

impl Default for AbrManager {
    fn default() -> Self {
        Self::new()
    }
}
