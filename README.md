<div align="center">

<img src="public/favicon.svg" alt="Media Hub Logo" width="88" height="88">

# Media Hub

**Self-hosted Local & LAN Cinema Platform — Player · Downloader · Library**

[![CI](https://github.com/Nauman-rajput/media-hub/actions/workflows/ci.yml/badge.svg)](https://github.com/Nauman-rajput/media-hub/actions/workflows/ci.yml)
[![Node.js](https://img.shields.io/badge/Node.js-22%2B-339933?logo=node.js&logoColor=white)](https://nodejs.org/)
[![Dependencies](https://img.shields.io/badge/npm%20dependencies-0-edb877)](package.json)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

*One clean interface. Zero npm dependencies. Built with defense-in-depth security.*

</div>

---

## Overview

**Media Hub** unifies three complete self-hosted media workflows into a single lightweight Node.js 22+ server and vanilla HTML/CSS/JS web app:

- **Player (Media Bridge)** — Stream YouTube, HLS/M3U8, direct MP4/WebM/MKV links, and local files with **Segmented Adaptive Bitrate Streaming (MSE + 2-second aligned fMP4 segments)**, seamless quality switching without restart, real `dB/dt = C/R − 1` auto bitrate adaptation, targeted ~10s buffer ahead, visible buffered seek bar, SRT/VTT subtitles, PiP, and frame screenshots.
- **Downloader** — Powered by `yt-dlp` and `FFmpeg` with metadata preview cards, quality/format selection (video & audio-only), live queue progress, auto-scrolling logs, cancel/retry/remove controls, and automatic Library sync.
- **Library (Frame)** — Responsive 16:9 poster grid for local and downloaded videos with format/duration badges, bottom-edge resume progress bars, instant search (`/`), sorting, favorites, and keyboard-accessible playback.
- **LAN Access & One-Time Disposable PIN** — Toggle Wi-Fi LAN access live without restarting, auto-rotate the numeric PIN immediately after each device connects, monitor live connected LAN devices in both the Sidebar and Settings, and disconnect devices in one click from the host PC.
- **Animated SVG Intro & Offline App Shell** — Custom golden SVG brand emblem with a smooth startup splash animation and Service Worker shell caching (`public/sw.js`), so opening the app while the server is stopped still renders the intro animation, header, sidebar, and an auto-reconnecting offline screen.

---

## Architecture

```mermaid
flowchart LR
    Browser["Browser / Mobile LAN Client<br/>(Vanilla HTML/CSS/JS + MSE ABR + Service Worker)"]
    Server["Media Hub Server (Node.js 22+)<br/>CSP · CSRF · SSRF Guard · Rate Limits · Disposable PIN"]
    Bridge["Bridge Module<br/>/api/bridge/*"]
    Downloader["Downloader Module<br/>/api/dl/*"]
    Library["Library Module<br/>/api/lib/*"]
    ABR["Shared ABR Engine<br/>core/abr.js (2s fMP4)"]
    Tools["FFmpeg · FFprobe · yt-dlp"]
    Storage["Local Videos & Thumbnails"]

    Browser <-->|"HTTP / MSE Segments / SSE"| Server
    Server --> Bridge
    Server --> Downloader
    Server --> Library
    Bridge --> ABR
    Library --> ABR
    ABR --> Tools
    Downloader --> Tools
    Library --> Storage
    Downloader --> Storage
```

---

## Security Highlights

Media Hub is built around a strict security boundary (see [SECURITY.md](SECURITY.md) for the full threat model):

| Control | Protection |
| ------- | ---------- |
| **Zero npm Dependencies** | Pure Node.js 22+ standard library — eliminates third-party dependency supply-chain risk. |
| **SSRF & DNS Rebinding Guard** | Blocks private/loopback/CGNAT/link-local/metadata IPv4 & IPv6 targets, pins resolved IPs, and re-validates every redirect hop. |
| **One-Time Disposable LAN PIN** | Constant-time `crypto.timingSafeEqual` verification, 5-attempt lockout (5 min), `HttpOnly; SameSite=Strict` cookies, and instant PIN rotation after every device unlock. |
| **Localhost Admin Isolation** | Settings changes, PIN reveal, audit log, folder paths, and device disconnection are restricted strictly to loopback (`127.0.0.1` / `::1`). |
| **CSRF & Browser Headers** | Enforces `Origin`/`Host` + `Sec-Fetch-Site` + `application/json` on mutations, strict CSP (`script-src 'self'`, `worker-src 'self'`, `object-src 'none'`, `frame-ancestors 'none'`), `Permissions-Policy`, `COOP`, `CORP`, and conditional `HSTS`. |
| **Filesystem & Symlink Safety** | `path.relative` + `fs.realpathSync` confinement prevents `..`, URL-encoded, null-byte, and symlink escapes. |
| **FFmpeg Protocol Whitelist** | Remote transcoding restricts inputs to `-protocol_whitelist http,https,tcp,tls,crypto`. |
| **Slowloris & Resource Limits** | HTTP `headersTimeout`, `keepAliveTimeout`, `maxHeadersCount`, bounded JSON payloads, per-IP rate limits, and stream/download concurrency caps. |

---

## Quick Start

### Prerequisites
- **Node.js 22+**
- **`ffmpeg`**, **`ffprobe`**, and **`yt-dlp`** (available on `PATH` or inside `toolsFolder`)

### 1. Clone & First-Time Auto Setup
```bash
git clone https://github.com/Nauman-rajput/media-hub.git
cd media-hub
```

Run the first-time setup script once — it automatically checks **Node.js 22+**, **`ffmpeg`**, **`ffprobe`**, and **`yt-dlp`** (offering one-click install via `winget` on Windows or `pacman`/`apt`/`dnf`/`zypper`/`brew` on Linux), scans your local & mounted drives to locate where your video files and tools live, creates missing cache folders, and writes `config.json`:

**Windows:**
```bat
SETUP_MEDIA_HUB.bat
```

**Linux / macOS:**
```bash
chmod +x setup_media_hub.sh start_media_hub.sh
./setup_media_hub.sh
```

*(Non-interactive flags supported on both OSes: `--auto` to accept detected paths automatically, `--check` for a read-only environment scan, or `npm run setup:check`.)*

### 2. Run

**Windows:**
```bat
START_MEDIA_HUB.bat
```
*(or `node server.js`)*

**Linux / macOS:**
```bash
./start_media_hub.sh
```
*(Custom port: `PORT=9090 ./start_media_hub.sh`)*

**Docker:**
```bash
docker build -t media-hub .
docker run --rm -p 8080:8080 -e MODE=public -e PUBLIC_TOKEN=change-me-strong-token media-hub
```

Open **`http://localhost:8080`** in your browser.

---

## Configuration

Settings live in `config.json` (git-ignored, `0600` permissions) and can be overridden via environment variables:

| Environment Variable | Default | Description |
| -------------------- | ------- | ----------- |
| `PORT` | `8080` | HTTP listen port |
| `MODE` | `local` | `local` (full hub + optional Wi-Fi LAN) or `public` (bridge-only with token) |
| `PUBLIC_TOKEN` | `""` | Required bearer/`X-Public-Token` when `MODE=public` |
| `LIBRARY_FOLDER` | `config.json` | Local video library directory |
| `DOWNLOAD_FOLDER` | `config.json` | Downloader output directory |
| `THUMBNAIL_FOLDER` | `./thumbnails` | Cached video thumbnails directory |
| `TOOLS_FOLDER` | `./tools` | Optional directory containing `ffmpeg`, `ffprobe`, `yt-dlp` |

---

## API Reference

| Endpoint | Auth Scope | Purpose |
| -------- | ---------- | ------- |
| `GET /healthz` | Public | Lightweight healthcheck (`{ "ok": true }`) |
| `GET /auth` | LAN | Unlock LAN session via `X-HUB-PIN` header (rotates disposable PIN) |
| `GET /api/status` | Local / LAN | Runtime status, counts, LAN URLs, connected devices (host-only fields gated) |
| `GET /api/events` | Local / LAN | Live SSE stream (download jobs, library refresh, LAN devices, PIN rotation notice) |
| `GET /api/tools` | Local / LAN | Tool availability & versions (`ffmpeg`, `ffprobe`, `yt-dlp`) |
| `POST /api/settings` | **Localhost only** | Update folders, defaults, LAN toggle, PIN length/regeneration |
| `GET /api/audit` | **Localhost only** | Recent redacted security audit log entries |
| `GET /api/lan/devices` | Local / LAN | List connected LAN sessions (no secret tokens) |
| `DELETE /api/lan/devices/:id` | **Localhost only** | Immediately revoke a connected LAN device |
| `POST /api/bridge/resolve` | Local / LAN / Public | Resolve remote URL (YouTube, HLS, direct media) |
| `GET /api/bridge/abr/:id/segment` | Local / LAN / Public | Serve aligned 2s fMP4 ABR segment for online streams |
| `GET /api/lib/videos` | Local / LAN | Scan local & downloaded video collection |
| `GET /api/lib/abr/:id/segment` | Local / LAN | Serve aligned 2s fMP4 ABR segment for local library videos |
| `POST /api/dl/inspect` | Local / LAN | Inspect remote video metadata & available qualities |
| `POST /api/dl/jobs` | Local / LAN | Enqueue a video or audio download job |

---

## Testing & Verification

```bash
npm run check   # Syntax-check every JavaScript file
npm test        # Run unit, SSRF, CSRF, CSP, Disposable PIN & integration tests
```

---

## Contributing & License

- Contributions are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md) and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).
- Security reports — see [SECURITY.md](SECURITY.md).
- Release history — see [CHANGELOG.md](CHANGELOG.md).
- Licensed under the [MIT License](LICENSE).
