# Changelog

All notable changes to **Media Hub** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- **In-App YouTube Cookies Settings (`v41`)** — added localhost-only `GET /api/settings`, `youtubeCookies` status reporting in `/api/status` & `/api/settings`, atomic Netscape `cookies.txt` paste/upload & clear endpoints (`youtubeCookiesText`, `clearYoutubeCookies`, allowlisted `ytdlpCookiesBrowser`), and a **Settings → YouTube Cookies** card with status pill, file uploader, browser selector, and 1-click **Test YouTube** check (never logging or echoing cookie secrets).

### Fixed
- **Downloader Deadlock on Job Start** — released the `DownloadManager.jobs` mutex before calling `self.emit(...)` in `run_job()`, preventing server deadlocks when starting downloads while SSE listeners read the job list.
- **Cookieless YouTube Streaming & Downloads** — passed `youtube:player_client=default,web_embedded` initially when no cookies are configured and restored automatic `web_embedded,android_vr` → `web_embedded` client fallbacks across Bridge resolve, Downloader inspect, and download retries.
- **FFmpeg 9.x Remote ABR Compatibility** — removed `-thread_queue_size 1024` from remote HTTP input arguments in `AbrManager::build_producer_args()` (rejected by FFmpeg 9.1 with HTTP 422).
- **Library Media ID Validation** — enforced strict 16-character lowercase hex ID validation on `POST /api/lib/history` and `POST /api/lib/favorites` (`400 Bad Request` on invalid IDs).
- **HTML & Service Worker Cleanup (`v41`)** — removed stray `</script>` closing tags in `public/index.html` and bumped Service Worker shell cache & asset URLs to `v41`.

## [2.0.3] - 2026-12-29

### Added
- **Self-Contained Tool Installer & Updater in Setup (`SETUP_MEDIA_HUB.bat`, `setup_media_hub.sh`)** — first-time setup and `--update` mode now automatically download and update the latest official **yt-dlp**, **FFmpeg + FFprobe**, and **Deno** (JS runtime for YouTube extraction) directly into the portable `./ffmpeg/` folder with live progress bars, zero WinGet/Python dependency, and priority over outdated system-`PATH` binaries.

## [2.0.2] - 2026-12-29

### Fixed
- **Prevent Infinite `Buffering stream...` Hang on Failed FFmpeg Streams** — `spawn_ffmpeg_response` now captures FFmpeg `stderr`, logs stream failures to the console, and waits for the first non-empty output chunk before returning `200 OK`; if upstream rejects the stream (e.g., YouTube `403 Forbidden`), the server returns `502 Bad Gateway` immediately instead of an empty `200 OK`.
- **Fixed 15-Second Media Proxy Cutoff (`open_pinned_http_stream`)** — removed the total request timeout on `/api/bridge/media/:id` streaming proxy connections (using `connect_timeout` + `read_timeout` instead) so long songs/videos never abort mid-playback; added `HEAD` support on `/api/bridge/media/:id`.
- **Fixed Audio-Only Format & Header Selection** — `/api/bridge/resolve` with `audioOnly: true` now uses `select_remote_audio` (inspecting the actual audio format's extension, HLS flag, and HTTP headers instead of the 720p video format).
- **Faster YouTube Sign-In Error Reporting** — when YouTube explicitly returns a bot/sign-in challenge, Bridge resolve and Downloader inspect fail fast with actionable `cookies.txt` / `ytdlpCookiesBrowser` guidance instead of spending +5s on a fallback client that emits 403-gated URLs.
- **Pre-Compiled Route & Parser Regexes** — moved remaining per-request `Regex::new` calls in Bridge, Downloader, and Tool Manager to `once_cell::sync::Lazy`.

## [2.0.1] - 2026-12-29

### Fixed
- **YouTube Sign-In / Bot-Check Support** — added automatic `cookies.txt` detection (drop `cookies.txt` in the Media Hub folder) plus `ytdlpCookiesFile` / `ytdlpCookiesBrowser` (`YTDLP_COOKIES` / `YTDLP_COOKIES_BROWSER`) support across Bridge streaming, Downloader inspect, and Downloads, with allowlisted browser validation and clear actionable error messages.
- **Eliminated 15–30s YouTube Request Delays** — skipped redundant HTTP `HEAD`/HTML scraping probes and `--impersonate Chrome` retries on YouTube URLs; collapsed fallback to a single fast `web_embedded,android_vr` attempt when no cookies are configured.
- **Non-Blocking Disk Scans** — offloaded Library and Music directory scans to `tokio::task::spawn_blocking` so slow HDDs never delay concurrent HTTP/API requests.
- **Windows `START_MEDIA_HUB.bat` Parser Fix** — replaced the PowerShell `for /f` port check (which tripped `cmd.exe` on parentheses/pipes) with a fast, pure-`cmd` `findstr` parser and normalized `.bat` files to CRLF.

## [2.0.0] - 2026-12-28

### Changed
- **Full Rust Backend Migration (`axum` + `tokio`)** — replaced the Node.js 22 backend (`server.js`, `core/`, `modules/`, `scripts/setup.js`) with a native, standalone compiled **Rust** binary (`media-hub` / `media-hub.exe`, ~4.8 MB) with **zero Node.js runtime dependency** and 100% API, frontend (`public/`), and JSON store (`config.json`, `music-store.json`, `download-history.json`, `library-history.json`, `library-favorites.json`, `recent-streams.json`, `audit.log`) compatibility.
- **Performance & Memory Gains** (benchmarked head-to-head on a 36-video / 6-track library under concurrent load):
  - **12x–15x lower private RAM** (~1.7 MB idle / ~6 MB under load vs. ~27 MB / ~74 MB on Node.js)
  - **~6x faster cold startup** (~95 ms vs. ~580–685 ms)
  - **20x faster `/api/status`** (2,581 req/s vs. 129 req/s with 10s LAN address cache)
  - **2.1x–2.9x faster** static serving (`index.html`, `app.js`), cached library API, cold disk scans, and SSE first-event delivery
  - **64 KB streaming buffers + fast small-range path** for HTTP `206` Range media streaming with 33% tighter p99 latency
- **Built-in CLI Setup (`media-hub --setup`)** — self-contained folder creation (`Videos/`, `Audios/`, `ffmpeg/`, `thumbnails/`) and `config.json` generation built directly into the Rust binary; updated `START_MEDIA_HUB.bat`, `SETUP_MEDIA_HUB.bat`, `start_media_hub.sh`, `setup_media_hub.sh`, multi-stage Rust `Dockerfile`, and GitHub Actions CI/Release workflows (producing prebuilt Windows x64 `.zip` & Linux x64 `.tar.gz` binaries).

### Fixed
- **LAN IP Detection** — filtered out link-local APIPA IPv4 addresses (`169.254.0.0/16`) from `get_lan_addresses()` so disconnected/virtual adapters never appear in LAN URLs.
- **Windows Path & SHA-1 Compatibility** — stripped Windows `\\?\` verbatim prefixes on `canonicalize()` so video/audio IDs match existing JSON stores and thumbnails identically.

## [1.1.2] - 2026-12-15

### Added
- **Urdu Typography — Jameel Noori Nastaleeq (`v40`)** — added `unicode-range`-scoped (`U+0600–06FF`, `U+0750–077F`, `U+08A0–08FF`, `U+FB50–FDFF`, `U+FE70–FEFF`) **`Jameel Noori Nastaleeq`** `@font-face` (`size-adjust: 122%`) so Urdu/Arabic titles, library cards, Recent Streams, Local Audios, player headings, search inputs, and Command Palette entries render in authentic calligraphic Nastaleeq while English/Latin UI labels stay crisp.
- **3-Layer Zero-Bloat Font Delivery** — instant local Windows/system font (`local('Jameel Noori Nastaleeq')`), host-served read-only `GET /fonts/jameel-noori-nastaleeq` endpoint (serves local `public/fonts/JameelNooriNastaleeq.{woff2,ttf}` or installed system font offline to Wi-Fi LAN devices with 7-day caching), and pinned jsDelivr `.woff2` fallback (`font-src 'self' data: https://cdn.jsdelivr.net`), plus `.woff2/.woff/.ttf/.otf` MIME types and Nastaleeq-safe line-heights (`1.45`–`1.65`) to prevent ascender/descender clipping.

## [1.1.1] - 2026-12-14

### Fixed
- **Public mode hardening** — `/api/events` and `/api/lan/*` now return `403` in `public` mode; `/api/status` no longer exposes LAN URLs, connected devices, folder paths, or the PIN; bridge endpoints fail closed (`403`) until `PUBLIC_TOKEN` is configured instead of silently running unauthenticated.
- **Reverse-proxy safety** — loopback requests carrying `X-Forwarded-For` / `X-Real-IP` / `Forwarded` / `CF-Connecting-IP` no longer gain localhost admin rights unless `TRUST_PROXY=1` is explicitly set.
- **Downloader file endpoints** — `/api/dl/files/stream` & `/api/dl/files/thumbnail` now enforce `fs.realpathSync` confinement, reject symlinks, and apply media/thumbnail extension allowlists before serving.
- **SSRF guard deduplication** — `remote-stream.js` and `downloader-core.js` now reuse the hardened `core/net.js` blocklists (adds CGNAT `100.64.0.0/10`, `192.0.0.0/24`, `198.18.0.0/15`, hex-encoded IPv4-mapped IPv6, NAT64, 6to4); remote HTTP fetches pin the validated IP (`openPinnedHttp`) to defeat DNS rebinding.
- **Stream error handling** — every `fs.createReadStream` pipe now attaches an `error` handler and destroys on client close, preventing process crashes when media files vanish or fail mid-stream.
- **RFC 9110 suffix ranges** — `Range: bytes=-N` requests are served correctly (previously mis-read as byte 0); `bytes=-0` and zero-byte files return proper `416`/empty responses.
- **Combined stream cap** — MSE ABR sessions now account for direct FFmpeg streams via `getExternalStreams`, enforcing a single `maxStreams` budget across both paths and answering `429` when saturated.
- **Performance** — tool binary resolution cached (10s TTL) instead of synchronous disk walks per segment request; library scans cached for 5s (`?refresh=1` forces a rescan); rate-limiter map prunes stale IPs once above 500 keys.
- **Shutdown durability** — debounced library history/favorite JSON writes are now flushed on `app.close()` so progress saved right before exit is never lost.
- **Visualizer efficiency** — the Music canvas `requestAnimationFrame` loop now starts/stops with the Music view and tab visibility instead of running continuously in the background.
- **Config portability** — removed hardcoded machine-specific default paths (`D:\You Tube downladed Videos\...`, `/run/media/nauman-rajput/...`); Linux mount root is auto-detected across `/run/media`, `/media`, `/mnt` or set via `MEDIA_MOUNT_ROOT`; `start_media_hub.sh` no longer references a personal mount path. Relative default folders resolve against the repo directory.
- **Misc** — `core/abr.js` now uses `node:`-prefixed module imports; `package.json` version synced with the changelog; Music module resolves relative config folders against the app directory.

### Added
- **Self-Contained Portable Setup (`scripts/setup.js`, `SETUP_MEDIA_HUB.bat`, `START_MEDIA_HUB.bat`, `setup_media_hub.sh`)** — fresh ZIP/clone installs now inspect only the `media-hub` folder location and automatically create `Videos/`, `Audios/`, `ffmpeg/`, and `thumbnails/` directly inside it, writing exact paths to `config.json` (while preserving existing `config.json` paths on re-runs); `START_MEDIA_HUB.bat` now checks Node.js and reads the configured port dynamically.
- **Audio Download Thumbnails & Embedded Cover Art (`v39`)** — audio downloads (`MP3`, `M4A`, `FLAC`, `Opus`) now automatically save a `.jpg` thumbnail (`--write-thumbnail --convert-thumbnails jpg`), embed cover art directly inside the audio file (`--embed-thumbnail`), and attach track metadata (`--add-metadata`); `resolveThumbnailFile` now also resolves audio download folders, and **Library → Local Audios** rows display each track's artwork thumbnail.
- **Mirror Default Mode & Circular Disc / Orb Thumbnails (`v38` assets)** — made **Mirror** the default Music visualizer style (`Mirror | Bars | Wave | Orb`); added `/api/music/thumb/:id` (serves sidecar/cached thumbnails or extracts embedded cover art via FFmpeg) and bridge stream `thumbnail` persistence + YouTube thumbnail fallback; renders the track/video thumbnail inside the spinning vinyl disc (`.disc`) across `Mirror`, `Bars`, and `Wave` modes and centered inside the glowing frequency ring in `Orb` mode (`.orb-art`).
- **Spectral-Flux Beat Engine & Full-Ambient Beat Glow (`v37` assets)** — upgraded beat detection from single-band bass threshold to **half-wave rectified multi-band spectral flux** (`30–180Hz` kick/low weight `0.68` + `180–2400Hz` percussion/vocal attack weight `0.32`) with a rolling 42-frame **mean + standard-deviation dynamic threshold**, proportional beat strength (`0.45–1.0`), median-filtered 8-beat BPM lock, dual-stage exponential decay (`--beat` crisp punch + `--beat-glow` ambient trail), automatic harmonic shockwave rings on strong hits in `Orb`/`Mirror` modes, and synchronized glow across the stage, vinyl disc aura, `.music-card` halo, `#beatDot`, and page background ambient orbs.
- **Full-App Interactive Background, Sidebar & Surfaces (`v36` assets)** — extended cursor interactivity across the entire viewport: smooth rAF-lerped global background cursor aura (`.cursor-aura`), cursor-masked ambient dot grid (`.ambient-grid`), and eased ambient orb parallax; interactive sidebar spotlight, illuminated right rail, and magnetic left-accent `.nav-item` pills; topbar cursor light filament; and unified cursor spotlight + hover elevation across Settings sections & individual `.setting` rows, Downloader composer/URL bar/jobs, Player welcome/deck/URL bar, Music card/EQ rack, Library search/track rows, and Command Palette (with flex-column rows and synced URL hash navigation).
- **Interactive UI Suite (`v35` assets)** — added a global **Command Palette** (`Ctrl+K` / header **Quick jump** button) to jump across views, run actions, or play any library video/audio instantly; added a topbar `?` shortcuts button; made all **8 Music meter bands interactive live Web Audio EQ toggles** (`+5.5dB` `BiquadFilterNode` peaking boost per band + 1-click **Flat EQ** reset); added interactive Music canvas hover frequency HUD (`Hz`/`kHz`), pointer bar-lift, click shockwave ripples, double-click mode cycling, and clickable vinyl disc; added cursor-tracking spotlight glow on cards, Overview hero parallax, smooth view entrance animations, Library favorite heart-pop + toasts, Video Player floating OSD + left/right double-click ±10s seek, global drag-and-drop media player overlay, and a floating back-to-top button.
- **Upgraded Music Visualizer & 8-Band Studio Meters (`v34` assets)** — expanded the 3-bar level strip into an **8-band studio frequency analyzer** (`Sub 40Hz`, `Bass 100Hz`, `Low Mid 250Hz`, `Mids 600Hz`, `Vocals 1.5k`, `Presence 3.5k`, `Brilliance 7k`, `Air 14k`) with LED-segmented gradient fills, gravity peak-hold markers, live percentage readouts, and `BEAT` + live `BPM` estimator; added a 4th **Mirror** visualizer mode (persisted across reloads) and upgraded **Bars**, **Wave**, and **Orb** with logarithmic bin-range averaging, smooth attack/decay physics, multi-stop gradients, and reflections.
- **UI & UX polish (`v33` assets)** — stacked toast notifications (`.toast-stack`, up to 3 visible with smooth enter/exit transitions), Library shimmer skeleton cards while initial media loads, `?` keyboard shortcuts help dialog (`#shortcutsDialog`, toggleable with `?` and modal-guarded against background shortcuts, plus `Esc` to blur `/` library search), slim themed scrollbars, `tabular-nums` timeline digits, comfortable mobile/touch targets, flush Settings sticky subnav, centered Music playback speed select, and accessible label for the Music URL inspect button.
- Regression tests: suffix-byte Range handling, fMP4 box parsing/MIME extraction + combined ABR stream cap, downloader symlink & extension confinement, public-mode endpoint isolation, and reverse-proxy admin guard.

## [1.1.0] - 2026-12-13

### Added
- **Music Studio Module (`modules/music/`)** — Dedicated zero-dependency audio engine supporting `MP3`, `FLAC`, `M4A`, `AAC`, `Opus`, `OGG`, `WAV`, and `WebM` with exact MIME types, HTTP `206` Range streaming, `ffprobe` metadata/duration scanning, symlink confinement, and `audioOnly` online stream resolution.
- **Live Web Audio Visualizer & Persistent Mini-Player** — `AnalyserNode` (`fftSize: 2048`) with **Bars**, **Wave**, and **Orb** visualizer modes, Bass/Voice/Treble meters, beat pulse, `prefers-reduced-motion` safety, background-tab rAF pausing, buffered seek bar with hover tooltip, 1-click repeat (`off → one → all`), and persistent sidebar mini-player.
- **Music URL Bar (`Paste` + `Inspect` + `Stream`)** — Pre-stream metadata/thumbnail inspection card with 1-click **Stream** or **Download MP3** directly into the dedicated `Audios` folder.
- **Unified Library (`All | Videos | Audios`)** — Moved Local Audios, Favorites, and Playlists (JSON-only store that never deletes audio files) into **Library** alongside Videos, keeping **Music** clean and focused on online streaming.
- **Separate Audios Folder Settings** — Independent `musicFolder` & `audioDownloadFolder` configuration in **Settings → Storage** with automatic Windows (`D:\...\Audios`) ↔ Linux (`/run/media/.../Audios`) dual-boot translation.
- **Server-Persisted Recent Streams (`modules/bridge/recent-store.js`)** — Recent video and audio streams persist on disk (`recent-streams.json` via `/api/bridge/recent`) across browser/server restarts and live-sync across PC & LAN devices via SSE, with `public`-mode privacy isolation.
- **Non-Blocking Player Buffering Pill & Seamless Loop** — Video buffering overlay no longer blocks transport controls, and both MSE ABR and piped streams loop cleanly.

## [1.0.0] - 2026-12-13

### Added
- **Unified Media Hub Architecture** built exclusively on Node.js 22+ built-in modules (zero npm dependencies) with vanilla HTML/CSS/JS frontend.
- **Segmented Adaptive Bitrate Streaming (MSE + ABR)** for both Online Streams (`/api/bridge/abr/:id/segment`) and Local Library videos (`/api/lib/abr/:id/segment`) using aligned 2-second fMP4 segments, `dB/dt = C/R − 1` auto quality adaptation, seamless quality switching without restart, targeted ~10s buffer ahead, and live buffered progress bar.
- **Downloader Module** (`yt-dlp` + `FFmpeg`) with metadata inspection preview card, quality/format selection (video & audio-only), live queue progress, auto-scrolling logs, cancel/retry/remove, and clear finished.
- **Frame Library Module** with uniform 16:9 poster grid, format/duration badges, bottom-edge resume progress bar, `/` search shortcut, sorting, favorites, and resume playback.
- **LAN Access with One-Time Disposable PIN** — live LAN toggle without server restart, automatic PIN rotation immediately after each device connects, real-time Connected LAN Devices panel in both Sidebar and Settings, and 1-click host disconnect.
- **Custom SVG Logo, Animated Splash Intro & Offline Shell** — Service Worker (`sw.js`) caches the intro animation, header, sidebar, and offline connection error view (`Connection lost.`) with automatic 5-second reconnect.
- **Dual-Boot & First-Time Auto Setup (Windows + Linux)** with `SETUP_MEDIA_HUB.bat`, `setup_media_hub.sh`, `scripts/setup.js` (automatic Node.js/FFmpeg/yt-dlp requirement verification, native package install prompts, and media/drive video folder discovery), `START_MEDIA_HUB.bat`, `start_media_hub.sh`, and automatic Windows/Linux path adaptation.
- **Defense-in-Depth Security Suite** — SSRF IPv4/IPv6 + pinned-IP redirect protection, strict CSP (`script-src 'self'`, `worker-src 'self'`, `object-src 'none'`), CSRF checks, `Permissions-Policy`, `COOP`/`CORP`, symlink-safe static/library serving, HTTP Slowloris timeouts, `/healthz` endpoint, rotating audit log, Docker support, and automated CI test suite.
