# Media Hub

Unified self-hosted local & LAN media platform built with **Node.js 22+ built-in modules only** (zero npm dependencies, vanilla HTML/CSS/JS).

Combines three modules in one clean shell:
- **Player (Media Bridge)** — Online URL streaming (YouTube, HLS/M3U8, direct MP4/WebM/MKV) and local playback with **Segmented Adaptive Bitrate Streaming (MSE + 2s aligned fMP4 segments)**, seamless quality switching, targeted buffer ahead, subtitles (SRT/VTT), and screenshot capture.
- **Downloader** — `yt-dlp` + `FFmpeg` metadata inspection, quality/format selection (video & audio-only), live queue progress, logs, cancel/retry/clear.
- **Library (Frame)** — Local & downloaded collection grid with 16:9 thumbnails, search (`/`), sort, favorites, and resume playback.

## Highlights
- **Zero npm dependencies** — pure Node.js 22+ standard library + vanilla frontend.
- **Security first** — strict CSP (`script-src 'self'`, `worker-src 'self'`), CSRF checks, SSRF IPv4/IPv6 blocklist + pinned-IP HTTP redirects, localhost-only settings/audit.
- **LAN Access with One-Time Disposable PIN** — toggle LAN access live, auto-rotate PIN after each device connects, view connected LAN devices live in Sidebar & Settings, and disconnect devices from the host PC.
- **Animated SVG Logo Splash + Offline App Shell** — Service Worker caches the logo intro, header, sidebar, and offline connection error page with automatic reconnect.
- **Dual-Boot Ready (Windows + Linux)** — includes `START_MEDIA_HUB.bat` (Windows) and `start_media_hub.sh` (Linux).

## Quick Start

### Prerequisites
- Node.js 22+
- `ffmpeg`, `ffprobe`, and `yt-dlp` (in `PATH` or configured via `toolsFolder`)

### Setup
Copy `config.example.json` to `config.json` and adjust folder paths as needed:

```bash
cp config.example.json config.json
```

### Run
- **Windows:** Double-click `START_MEDIA_HUB.bat` or run `node server.js`
- **Linux:**
  ```bash
  chmod +x start_media_hub.sh
  ./start_media_hub.sh
  ```
- Open `http://localhost:8080`

### Tests
```bash
node --test tests/core.test.js tests/security.test.js tests/integration.test.js
```
