use media_hub::app::{create_router, AppOptions, AppState};
use media_hub::core::abr::{extract_mime_from_init, parse_top_level_boxes, AbrEntry, AbrManager, BoxParserState};
use media_hub::core::auth::{generate_pin, AuthManager, UnlockResult};
use media_hub::core::config::Config;
use media_hub::core::net::{assert_safe_url_with_resolver, is_blocked_ipv4, is_blocked_remote_ip, open_pinned_http};
use media_hub::core::range::{send_range_file, RangeOptions};
use media_hub::modules::bridge::remote_stream::ResolvedRemote;
use media_hub::modules::downloader::core::{
    assert_safe_download_url, build_ytdlp_args, normalize_job_options, DownloadJob, DownloadManager, ResolvedTools,
};
use media_hub::modules::music::scanner::{audio_mime, scan_music_root, verify_track_path};
use axum::http::{HeaderMap, HeaderValue, Method};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::Arc;
use tempfile::TempDir;

async fn spawn_test_server(options: AppOptions) -> (SocketAddr, Arc<AppState>, tokio::task::JoinHandle<()>) {
    let state = AppState::new(options);
    let router = create_router(state.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        let svc = router.into_make_service_with_connect_info::<SocketAddr>();
        let _ = axum::serve(listener, svc).await;
    });
    (addr, state, handle)
}

fn make_silent_wav(duration_sec: f64, sample_rate: u32) -> Vec<u8> {
    let num_samples = (duration_sec * sample_rate as f64) as u32;
    let data_size = num_samples * 2;
    let mut buf = vec![0u8; (44 + data_size) as usize];
    buf[0..4].copy_from_slice(b"RIFF");
    buf[4..8].copy_from_slice(&(36 + data_size).to_le_bytes());
    buf[8..12].copy_from_slice(b"WAVE");
    buf[12..16].copy_from_slice(b"fmt ");
    buf[16..20].copy_from_slice(&16u32.to_le_bytes());
    buf[20..22].copy_from_slice(&1u16.to_le_bytes());
    buf[22..24].copy_from_slice(&1u16.to_le_bytes());
    buf[24..28].copy_from_slice(&sample_rate.to_le_bytes());
    buf[28..32].copy_from_slice(&(sample_rate * 2).to_le_bytes());
    buf[32..34].copy_from_slice(&2u16.to_le_bytes());
    buf[34..36].copy_from_slice(&16u16.to_le_bytes());
    buf[36..40].copy_from_slice(b"data");
    buf[40..44].copy_from_slice(&data_size.to_le_bytes());
    buf
}

#[test]
fn ssrf_ipv4_and_ipv6_blocklists() {
    let blocked_v4 = [
        "0.0.0.1", "10.0.0.1", "100.64.0.1", "100.127.255.254",
        "127.0.0.1", "169.254.169.254", "172.16.0.1", "172.31.255.255",
        "192.0.0.1", "192.168.1.1", "198.18.0.1", "198.19.255.255", "224.0.0.1",
    ];
    for ip in blocked_v4 {
        assert!(is_blocked_ipv4(ip), "Expected {} to be blocked", ip);
    }
    assert!(!is_blocked_ipv4("8.8.8.8"));
    assert!(!is_blocked_ipv4("1.1.1.1"));

    let blocked_v6 = [
        "::", "::1", "fc00::1", "fd12::1", "fe80::1",
        "::ffff:127.0.0.1", "::ffff:169.254.169.254", "64:ff9b::1", "2002:c0a8:0101::1",
    ];
    for ip in blocked_v6 {
        assert!(is_blocked_remote_ip(ip), "Expected {} to be blocked", ip);
    }
    assert!(!is_blocked_remote_ip("2606:4700:4700::1111"));
}

#[tokio::test]
async fn assert_safe_url_rejects_private_dns_and_open_pinned_rejects_loopback() {
    let r1 = assert_safe_url_with_resolver("http://rebind.example/video.mp4", |_, _| async {
        Ok(vec![IpAddr::from_str("169.254.169.254").unwrap()])
    })
    .await;
    assert!(r1.is_err());

    let r2 = assert_safe_url_with_resolver("http://rebind.example/video.mp4", |_, _| async {
        Ok(vec![
            IpAddr::from_str("8.8.8.8").unwrap(),
            IpAddr::from_str("127.0.0.1").unwrap(),
        ])
    })
    .await;
    assert!(r2.is_err());

    let r3 = open_pinned_http("http://127.0.0.1:8080/meta", reqwest::Method::GET, &[], 6, 5000).await;
    assert!(r3.is_err());
}

#[test]
fn auth_pin_unlock_and_lockout() {
    let pin = generate_pin(6);
    assert_eq!(pin.len(), 6);
    assert!(pin.chars().all(|c| c.is_ascii_digit()));
    let auth = AuthManager::new(None);

    for _ in 0..4 {
        match auth.unlock("000000", &pin, "192.168.1.50", "") {
            UnlockResult::Err { status, .. } => assert_eq!(status, 401),
            _ => panic!("expected 401"),
        }
    }
    match auth.unlock("000000", &pin, "192.168.1.50", "") {
        UnlockResult::Err { status, .. } => assert_eq!(status, 429),
        _ => panic!("expected 429"),
    }
    match auth.unlock(&pin, &pin, "192.168.1.50", "") {
        UnlockResult::Err { status, .. } => assert_eq!(status, 429),
        _ => panic!("expected 429 while locked out"),
    }
    match auth.unlock(&pin, &pin, "192.168.1.51", "") {
        UnlockResult::Ok { cookie, .. } => {
            assert!(cookie.contains("hub_session="));
            assert!(cookie.contains("HttpOnly; SameSite=Strict"));
        }
        _ => panic!("expected ok on other IP"),
    }
}

#[tokio::test]
async fn range_streaming_supports_rfc9110_suffix_and_rejects_zero() {
    let tmp = TempDir::new().unwrap();
    let sample = tmp.path().join("sample.mp3");
    fs::write(&sample, b"0123456789").unwrap();

    let mut hdrs = HeaderMap::new();
    hdrs.insert("range", HeaderValue::from_static("bytes=-4"));
    let resp = send_range_file(
        &Method::GET,
        &hdrs,
        &sample,
        RangeOptions { download: false, explicit_content_type: None },
    )
    .await;
    assert_eq!(resp.status().as_u16(), 206);
    assert_eq!(resp.headers().get("content-range").unwrap().to_str().unwrap(), "bytes 6-9/10");
    let body = axum::body::to_bytes(resp.into_body(), 1024).await.unwrap();
    assert_eq!(&body[..], b"6789");

    let mut hdrs2 = HeaderMap::new();
    hdrs2.insert("range", HeaderValue::from_static("bytes=-0"));
    let resp2 = send_range_file(
        &Method::GET,
        &hdrs2,
        &sample,
        RangeOptions { download: false, explicit_content_type: None },
    )
    .await;
    assert_eq!(resp2.status().as_u16(), 416);
}

#[tokio::test]
async fn abr_parser_extracts_mime_boxes_and_enforces_cap() {
    fn make_box(t: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let len = (8 + payload.len()) as u32;
        let mut v = Vec::with_capacity(len as usize);
        v.extend_from_slice(&len.to_be_bytes());
        v.extend_from_slice(t);
        v.extend_from_slice(payload);
        v
    }
    let avcc = make_box(b"avcC", &[1, 0x64, 0x00, 0x28, 0xff, 0xe1, 0, 0, 0]);
    let mut init = make_box(b"ftyp", b"isom0000");
    init.extend_from_slice(&make_box(b"moov", &avcc));
    assert_eq!(extract_mime_from_init(&init), "video/mp4; codecs=\"avc1.640028\"");

    let mut st = BoxParserState::new();
    let mut seen: Vec<String> = Vec::new();
    let moof = make_box(b"moof", &[1, 2, 3, 4]);
    let mdat = make_box(b"mdat", &[5, 6, 7, 8]);
    parse_top_level_boxes(&mut st, &init[..5], |t, _| seen.push(t.to_string()));
    assert!(seen.is_empty());
    let mut rest = init[5..].to_vec();
    rest.extend_from_slice(&moof);
    rest.extend_from_slice(&mdat);
    parse_top_level_boxes(&mut st, &rest, |t, _| seen.push(t.to_string()));
    assert_eq!(seen, vec!["ftyp", "moov", "moof", "mdat"]);

    let abr = Arc::new(AbrManager::new());
    let entry = AbrEntry::Remote {
        id: "1".into(),
        resolved: ResolvedRemote {
            mode: "direct".into(),
            source_url: "https://example.com/v.mp4".into(),
            direct_url: "https://example.com/v.mp4".into(),
            title: "t".into(),
            uploader: String::new(),
            thumbnail: String::new(),
            duration: 0.0,
            width: 0,
            height: 0,
            codec: String::new(),
            is_live: false,
            headers: HashMap::new(),
            formats: Vec::new(),
            host: "example.com".into(),
        },
    };
    let err = abr.get_segment("k1", &entry, "720", 0, false, "ffmpeg", 2, 2).await.err().unwrap();
    assert_eq!(err.status_code, 429);
}

#[tokio::test]
async fn downloader_confinement_and_audio_thumbnail_defaults() {
    assert!(assert_safe_download_url("http://100.64.0.1/file").await.is_err());
    assert!(assert_safe_download_url("http://[::ffff:7f00:1]/file").await.is_err());

    let tmp = TempDir::new().unwrap();
    let dl_dir = tmp.path().join("downloads");
    let thumb_dir = tmp.path().join("thumbs");
    fs::create_dir_all(&dl_dir).unwrap();
    fs::create_dir_all(&thumb_dir).unwrap();
    fs::write(tmp.path().join("secret.txt"), "top-secret").unwrap();
    fs::write(dl_dir.join("clip.mp4"), "mp4data").unwrap();
    fs::write(dl_dir.join("notes.txt"), "not-media").unwrap();
    fs::write(thumb_dir.join("thumb.jpg"), "jpgdata").unwrap();

    let mut cfg = Config::default();
    cfg.download_folder = dl_dir.to_string_lossy().to_string();
    cfg.thumbnail_folder = thumb_dir.to_string_lossy().to_string();
    let mgr = DownloadManager::new(
        tmp.path().to_path_buf(),
        tmp.path().join("hist.json"),
        Arc::new(move || cfg.clone()),
    );
    assert!(mgr.resolve_download_file("clip.mp4").is_some());
    assert!(mgr.resolve_download_file("notes.txt").is_none());
    assert!(mgr.resolve_download_file("../secret.txt").is_none());
    assert!(mgr.resolve_thumbnail_file("clip.mp4").is_none());
    assert!(mgr.resolve_thumbnail_file("thumb.jpg").is_some());

    let fake_ffmpeg = std::env::current_exe().unwrap().to_string_lossy().to_string();
    let tools = ResolvedTools {
        ytdlp: "yt-dlp".into(),
        ffmpeg: fake_ffmpeg,
        ffprobe: String::new(),
        js_runtime: None,
    };
    for fmt in ["mp3", "m4a", "flac", "opus"] {
        let opt = normalize_job_options(&json!({ "mode": "audio", "container": fmt })).unwrap();
        assert!(opt.save_thumbnail);
        assert!(opt.embed_thumbnail);
        let job = DownloadJob {
            id: "1".into(),
            url: "https://example.com/v".into(),
            title: String::new(),
            thumbnail: String::new(),
            uploader: String::new(),
            duration_string: String::new(),
            mode: opt.mode,
            container: opt.container,
            quality: opt.quality,
            format_id: opt.format_id,
            subtitles: opt.subtitles,
            sub_langs: opt.sub_langs,
            save_thumbnail: opt.save_thumbnail,
            embed_thumbnail: opt.embed_thumbnail,
            playlist: opt.playlist,
            playlist_items: opt.playlist_items,
            subfolder: opt.subfolder,
            custom_filename: opt.custom_filename,
            status: "queued".into(),
            phase: String::new(),
            percent: 0.0,
            total_size: String::new(),
            speed: String::new(),
            eta: String::new(),
            playlist_progress: String::new(),
            output_file: String::new(),
            relative_path: String::new(),
            error: String::new(),
            created_at: 0,
            completed_at: 0,
            logs: Vec::new(),
        };
        let args = build_ytdlp_args(&job, tmp.path(), &tools, Some(&thumb_dir), &[]);
        assert!(args.iter().any(|a| a == "--write-thumbnail"));
        assert!(args.iter().any(|a| a == "--convert-thumbnails"));
        assert!(args.iter().any(|a| a == "--embed-thumbnail"));
        assert!(args.iter().any(|a| a == "--add-metadata"));
    }

    let wav_opt = normalize_job_options(&json!({ "mode": "audio", "container": "wav" })).unwrap();
    assert!(wav_opt.save_thumbnail);
    assert!(!wav_opt.embed_thumbnail);
}

#[tokio::test]
async fn security_csrf_public_mode_proxy_headers_traversal_and_disposable_pin() {
    let base_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let client = reqwest::Client::new();

    // 1. CSRF & CSP & traversal & /healthz
    let (addr, state, h) = spawn_test_server(AppOptions {
        base_dir: base_dir.clone(),
        config_override: Some(Config::default()),
        quiet: true,
        no_save_config: true,
    })
    .await;

    let csrf = client
        .post(format!("http://{}/api/settings", addr))
        .header("Origin", "https://evil.example")
        .header("Sec-Fetch-Site", "cross-site")
        .header("Content-Type", "text/plain")
        .body(r#"{"downloadFolder":"C:\\Windows"}"#)
        .send()
        .await
        .unwrap();
    assert!(csrf.status().as_u16() == 403 || csrf.status().as_u16() == 415);
    let csp = csrf.headers().get("content-security-policy").unwrap().to_str().unwrap();
    assert!(csp.contains("script-src 'self'"));
    assert!(csp.contains("frame-ancestors 'none'"));

    let bad_ct = client
        .post(format!("http://{}/api/settings", addr))
        .header("Origin", format!("http://{}", addr))
        .header("Content-Type", "text/plain")
        .body("{}")
        .send()
        .await
        .unwrap();
    assert_eq!(bad_ct.status().as_u16(), 415);

    let hz = client.get(format!("http://{}/healthz", addr)).send().await.unwrap();
    assert_eq!(hz.status().as_u16(), 200);
    assert_eq!(hz.headers().get("x-content-type-options").unwrap(), "nosniff");
    assert_eq!(hz.headers().get("x-frame-options").unwrap(), "DENY");
    assert_eq!(hz.headers().get("cross-origin-opener-policy").unwrap(), "same-origin");
    assert_eq!(hz.headers().get("cross-origin-resource-policy").unwrap(), "same-origin");
    assert!(hz.headers().get("permissions-policy").is_some());
    assert_eq!(hz.json::<Value>().await.unwrap(), json!({ "ok": true }));

    let t1 = client.get(format!("http://{}/%2e%2e/Cargo.toml", addr)).send().await.unwrap();
    assert_eq!(t1.status().as_u16(), 404);

    // Reverse proxy headers over loopback do not grant admin
    let proxied = client
        .get(format!("http://{}/api/audit", addr))
        .header("X-Forwarded-For", "203.0.113.5")
        .send()
        .await
        .unwrap();
    assert_eq!(proxied.status().as_u16(), 403);

    let local_audit = client.get(format!("http://{}/api/audit", addr)).send().await.unwrap();
    assert_eq!(local_audit.status().as_u16(), 200);

    state.close().await;
    h.abort();

    // 2. Public mode
    let mut pub_cfg = Config::default();
    pub_cfg.mode = "public".into();
    pub_cfg.public_token = "secret-pub-token-123".into();
    let (paddr, pstate, ph) = spawn_test_server(AppOptions {
        base_dir: base_dir.clone(),
        config_override: Some(pub_cfg),
        quiet: true,
        no_save_config: true,
    })
    .await;
    assert_eq!(client.get(format!("http://{}/api/dl/jobs", paddr)).send().await.unwrap().status().as_u16(), 403);
    assert_eq!(client.get(format!("http://{}/api/lib/videos", paddr)).send().await.unwrap().status().as_u16(), 403);
    assert_eq!(client.get(format!("http://{}/api/audit", paddr)).send().await.unwrap().status().as_u16(), 403);
    assert_eq!(client.get(format!("http://{}/api/events", paddr)).send().await.unwrap().status().as_u16(), 403);
    assert_eq!(client.get(format!("http://{}/api/lan/devices", paddr)).send().await.unwrap().status().as_u16(), 403);
    let no_tok = client
        .post(format!("http://{}/api/bridge/resolve", paddr))
        .header("Content-Type", "application/json")
        .body(r#"{"url":"https://example.com/a.mp4"}"#)
        .send()
        .await
        .unwrap();
    assert_eq!(no_tok.status().as_u16(), 401);
    let with_tok = client
        .post(format!("http://{}/api/bridge/resolve", paddr))
        .header("Content-Type", "application/json")
        .header("Authorization", "Bearer secret-pub-token-123")
        .body(r#"{"url":"http://127.0.0.1/blocked"}"#)
        .send()
        .await
        .unwrap();
    assert_ne!(with_tok.status().as_u16(), 401);
    assert_ne!(with_tok.status().as_u16(), 403);
    pstate.close().await;
    ph.abort();

    // 3. Disposable PIN rotation + device list/revoke
    let mut lan_cfg = Config::default();
    lan_cfg.lan_access = true;
    lan_cfg.lan_pin = "246810".into();
    let (laddr, lstate, lh) = spawn_test_server(AppOptions {
        base_dir,
        config_override: Some(lan_cfg),
        quiet: true,
        no_save_config: true,
    })
    .await;
    let u1 = client
        .get(format!("http://{}/auth", laddr))
        .header("X-HUB-PIN", "246810")
        .header("User-Agent", "Mozilla/5.0 (Linux; Android 14; Pixel 8) Chrome/125.0.0.0 Mobile Safari/537.36")
        .send()
        .await
        .unwrap();
    assert_eq!(u1.status().as_u16(), 200);
    let set_cookie = u1.headers().get("set-cookie").unwrap().to_str().unwrap();
    assert!(set_cookie.contains("hub_session="));
    assert!(set_cookie.contains("HttpOnly"));
    let rotated = lstate.get_config().lan_pin;
    assert_ne!(rotated, "246810");
    assert_eq!(rotated.len(), 6);

    let reuse = client
        .get(format!("http://{}/auth", laddr))
        .header("X-HUB-PIN", "246810")
        .send()
        .await
        .unwrap();
    assert_eq!(reuse.status().as_u16(), 401);

    let devs: Value = client
        .get(format!("http://{}/api/lan/devices", laddr))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let dev_arr = devs["devices"].as_array().unwrap();
    assert_eq!(dev_arr.len(), 1);
    assert!(dev_arr[0]["name"].as_str().unwrap().contains("Pixel 8"));
    let dev_id = dev_arr[0]["id"].as_str().unwrap();

    let kick: Value = client
        .delete(format!("http://{}/api/lan/devices/{}", laddr, dev_id))
        .header("Content-Type", "application/json")
        .body("{}")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(kick["devices"].as_array().unwrap().len(), 0);

    lstate.close().await;
    lh.abort();
}

#[tokio::test]
async fn music_scanner_api_and_recent_streams_persistence() {
    let tmp = TempDir::new().unwrap();
    let music_dir = tmp.path().join("Music");
    let dl_dir = tmp.path().join("Downloads");
    let secret_dir = tmp.path().join("Secret");
    let base_dir = tmp.path().join("app");
    fs::create_dir_all(&music_dir).unwrap();
    fs::create_dir_all(&dl_dir).unwrap();
    fs::create_dir_all(&secret_dir).unwrap();
    fs::create_dir_all(base_dir.join("public")).unwrap();

    let wav_path = music_dir.join("Synth Artist - Midnight Pulse.wav");
    let wav_buf = make_silent_wav(0.25, 8000);
    fs::write(&wav_path, &wav_buf).unwrap();
    fs::write(music_dir.join("notes.txt"), "not audio").unwrap();
    let secret_wav = secret_dir.join("private.wav");
    fs::write(&secret_wav, &wav_buf).unwrap();

    let scanned = scan_music_root(&music_dir, "local", true);
    assert_eq!(scanned.len(), 1);
    assert_eq!(scanned[0].mime, audio_mime(".wav").unwrap());
    assert_eq!(scanned[0].id.len(), 16);
    assert!(verify_track_path(&secret_wav, &[music_dir.clone()]).is_none());
    assert!(verify_track_path(&wav_path, &[music_dir.clone()]).is_some());

    let mut cfg = Config::default();
    cfg.library_folder = dl_dir.to_string_lossy().to_string();
    cfg.download_folder = dl_dir.to_string_lossy().to_string();
    cfg.music_folder = music_dir.to_string_lossy().to_string();
    cfg.audio_download_folder = music_dir.to_string_lossy().to_string();
    cfg.thumbnail_folder = tmp.path().join("thumbs").to_string_lossy().to_string();

    let (addr, state, h) = spawn_test_server(AppOptions {
        base_dir: base_dir.clone(),
        config_override: Some(cfg.clone()),
        quiet: true,
        no_save_config: true,
    })
    .await;
    let client = reqwest::Client::new();

    // Music tracks list
    let list: Value = client
        .get(format!("http://{}/api/music/tracks?q=Midnight", addr))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(list["total"], 1);
    let track = &list["tracks"][0];
    let tid = track["id"].as_str().unwrap();
    assert_eq!(track["mime"], "audio/wav");

    // Range 206 audio
    let r206 = client
        .get(format!("http://{}/api/music/audio/{}", addr, tid))
        .header("Range", "bytes=0-63")
        .send()
        .await
        .unwrap();
    assert_eq!(r206.status().as_u16(), 206);
    assert_eq!(r206.headers().get("content-type").unwrap(), "audio/wav");
    assert_eq!(r206.bytes().await.unwrap().len(), 64);

    // Favorites
    let fav: Value = client
        .post(format!("http://{}/api/music/favorites", addr))
        .json(&json!({ "trackId": tid, "action": "add" }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(fav["favorites"], json!([tid]));

    // Playlists create/patch/delete (never deletes file)
    let pl_res = client
        .post(format!("http://{}/api/music/playlists", addr))
        .json(&json!({ "name": "Late Night", "trackIds": [tid] }))
        .send()
        .await
        .unwrap();
    assert_eq!(pl_res.status().as_u16(), 201);
    let pl_json: Value = pl_res.json().await.unwrap();
    let pl_id = pl_json["playlist"]["id"].as_str().unwrap();

    let pl_patch: Value = client
        .patch(format!("http://{}/api/music/playlists/{}", addr, pl_id))
        .json(&json!({ "name": "Late Night Mix" }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(pl_patch["playlist"]["name"], "Late Night Mix");

    let pl_del = client
        .delete(format!("http://{}/api/music/playlists/{}", addr, pl_id))
        .header("Content-Type", "application/json")
        .body("{}")
        .send()
        .await
        .unwrap();
    assert_eq!(pl_del.status().as_u16(), 200);
    assert!(wav_path.exists());

    // Recent streams persistence across restarts
    let s1 = client
        .post(format!("http://{}/api/bridge/recent", addr))
        .json(&json!({
            "kind": "video",
            "items": [
                { "url": "https://www.youtube.com/watch?v=jNQXAC9IVRw", "title": "Me at the zoo", "duration": 19 },
                { "url": "javascript:alert(1)", "title": "Bad URL" }
            ]
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(s1.status().as_u16(), 200);

    state.close().await;
    h.abort();

    let (addr2, state2, h2) = spawn_test_server(AppOptions {
        base_dir,
        config_override: Some(cfg),
        quiet: true,
        no_save_config: true,
    })
    .await;
    let snap: Value = client
        .get(format!("http://{}/api/bridge/recent", addr2))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(snap["video"].as_array().unwrap().len(), 1);
    assert_eq!(snap["video"][0]["title"], "Me at the zoo");

    state2.close().await;
    h2.abort();
}

#[test]
fn ytdlp_cookie_resolution_supports_auto_file_and_allowlisted_browser() {
    use media_hub::core::tool_manager::resolve_ytdlp_cookie_args;

    let tmp = TempDir::new().unwrap();
    let mut cfg = Config::default();
    assert!(resolve_ytdlp_cookie_args(&cfg, tmp.path()).is_empty());

    // Rejects invalid/injection browser values
    cfg.ytdlp_cookies_browser = "firefox; rm -rf /".into();
    assert!(resolve_ytdlp_cookie_args(&cfg, tmp.path()).is_empty());

    // Accepts allowlisted browser
    cfg.ytdlp_cookies_browser = "firefox".into();
    assert_eq!(
        resolve_ytdlp_cookie_args(&cfg, tmp.path()),
        vec!["--cookies-from-browser", "firefox"]
    );

    // Auto-detected cookies.txt in base_dir takes priority
    let auto_cookie = tmp.path().join("cookies.txt");
    fs::write(&auto_cookie, "# Netscape HTTP Cookie File\n.youtube.com\tTRUE\t/\tTRUE\t0\tA\tB\n").unwrap();
    let args = resolve_ytdlp_cookie_args(&cfg, tmp.path());
    assert_eq!(args.len(), 2);
    assert_eq!(args[0], "--cookies");
    assert!(args[1].ends_with("cookies.txt"));
}

#[tokio::test]
async fn settings_get_library_id_validation_and_youtube_cookies_api() {
    let tmp = TempDir::new().unwrap();
    let base_dir = tmp.path().join("app");
    fs::create_dir_all(base_dir.join("public")).unwrap();

    let (addr, state, h) = spawn_test_server(AppOptions {
        base_dir: base_dir.clone(),
        config_override: Some(Config::default()),
        quiet: true,
        no_save_config: true,
    })
    .await;
    let client = reqwest::Client::new();

    // 1. GET /api/settings: 200 on localhost, 403 on spoofed X-Forwarded-For
    let settings_ok = client
        .get(format!("http://{}/api/settings", addr))
        .send()
        .await
        .unwrap();
    assert_eq!(settings_ok.status().as_u16(), 200);
    let settings_json: Value = settings_ok.json().await.unwrap();
    assert_eq!(settings_json["mode"], "local");
    assert!(settings_json["folders"].is_object());
    assert_eq!(settings_json["youtubeCookies"]["configured"], false);
    assert_eq!(settings_json["youtubeCookies"]["source"], "none");

    let settings_proxied = client
        .get(format!("http://{}/api/settings", addr))
        .header("X-Forwarded-For", "203.0.113.9")
        .send()
        .await
        .unwrap();
    assert_eq!(settings_proxied.status().as_u16(), 403);

    // 2. Library POST /api/lib/history and POST /api/lib/favorites reject invalid IDs with 400
    for bad_id in ["../../evil", "", "not-hex-id-12345", "ABCDEF0123456789", "0123456789abcde"] {
        let hist_bad = client
            .post(format!("http://{}/api/lib/history", addr))
            .json(&json!({ "id": bad_id, "time": 10.0, "duration": 100.0 }))
            .send()
            .await
            .unwrap();
        assert_eq!(hist_bad.status().as_u16(), 400, "history should reject {:?}", bad_id);

        let fav_bad = client
            .post(format!("http://{}/api/lib/favorites", addr))
            .json(&json!({ "id": bad_id }))
            .send()
            .await
            .unwrap();
        assert_eq!(fav_bad.status().as_u16(), 400, "favorites should reject {:?}", bad_id);
    }

    // 3. YouTube cookies settings API
    // Invalid cookies text -> 400
    let bad_cookies = client
        .post(format!("http://{}/api/settings", addr))
        .json(&json!({ "youtubeCookiesText": "not a valid netscape file\nstill invalid" }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_cookies.status().as_u16(), 400);

    // Valid #HttpOnly_ Netscape cookies -> 200, stored privately, zero secret leak in audit.log
    let secret_token = "SUPER_SECRET_YT_COOKIE_VALUE_987654";
    let netscape = format!(
        "# Netscape HTTP Cookie File\n#HttpOnly_.youtube.com\tTRUE\t/\tTRUE\t1800000000\tSID\t{}\n.youtube.com\tTRUE\t/\tTRUE\t1800000000\tPREF\tf6=400\n",
        secret_token
    );
    let save_cookies = client
        .post(format!("http://{}/api/settings", addr))
        .json(&json!({ "youtubeCookiesText": netscape }))
        .send()
        .await
        .unwrap();
    assert_eq!(save_cookies.status().as_u16(), 200);
    let save_json: Value = save_cookies.json().await.unwrap();
    assert_eq!(save_json["youtubeCookies"]["configured"], true);
    assert_eq!(save_json["youtubeCookies"]["source"], "file");
    assert_eq!(save_json["youtubeCookies"]["fileExists"], true);
    assert_eq!(save_json["youtubeCookies"]["cookieLines"], 2);
    assert!(base_dir.join("cookies.txt").exists());
    assert!(!save_json.to_string().contains(secret_token));

    // Verify audit.log never contains the secret cookie value
    let audit_raw = fs::read_to_string(base_dir.join("audit.log")).unwrap_or_default();
    assert!(audit_raw.contains("youtube cookies saved"));
    assert!(!audit_raw.contains(secret_token));

    // Invalid browser -> 400
    let bad_browser = client
        .post(format!("http://{}/api/settings", addr))
        .json(&json!({ "ytdlpCookiesBrowser": "firefox; whoami" }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_browser.status().as_u16(), 400);

    // Valid browser "firefox" -> 200
    let ok_browser = client
        .post(format!("http://{}/api/settings", addr))
        .json(&json!({ "ytdlpCookiesBrowser": "firefox" }))
        .send()
        .await
        .unwrap();
    assert_eq!(ok_browser.status().as_u16(), 200);
    let ok_browser_json: Value = ok_browser.json().await.unwrap();
    assert_eq!(ok_browser_json["youtubeCookies"]["browser"], "firefox");
    // cookies.txt still takes priority while file exists
    assert_eq!(ok_browser_json["youtubeCookies"]["source"], "file");

    // clearYoutubeCookies -> 200, removes cookies.txt and clears browser
    let cleared = client
        .post(format!("http://{}/api/settings", addr))
        .json(&json!({ "clearYoutubeCookies": true }))
        .send()
        .await
        .unwrap();
    assert_eq!(cleared.status().as_u16(), 200);
    let cleared_json: Value = cleared.json().await.unwrap();
    assert_eq!(cleared_json["youtubeCookies"]["configured"], false);
    assert_eq!(cleared_json["youtubeCookies"]["source"], "none");
    assert_eq!(cleared_json["youtubeCookies"]["fileExists"], false);
    assert_eq!(cleared_json["youtubeCookies"]["browser"], "");
    assert!(!base_dir.join("cookies.txt").exists());

    // Setting browser alone activates source="browser"
    let browser_only = client
        .post(format!("http://{}/api/settings", addr))
        .json(&json!({ "ytdlpCookiesBrowser": "firefox" }))
        .send()
        .await
        .unwrap();
    assert_eq!(browser_only.status().as_u16(), 200);
    let browser_only_json: Value = browser_only.json().await.unwrap();
    assert_eq!(browser_only_json["youtubeCookies"]["configured"], true);
    assert_eq!(browser_only_json["youtubeCookies"]["source"], "browser");
    assert_eq!(browser_only_json["youtubeCookies"]["browser"], "firefox");

    state.close().await;
    h.abort();
}
