# Changelog

All notable changes to **Media Hub** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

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
