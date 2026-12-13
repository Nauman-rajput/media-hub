# Changelog

All notable changes to **Media Hub** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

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
