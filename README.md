<div align="center">

<img src="public/favicon.svg" alt="Media Hub Logo" width="92" height="92">

# Media Hub

**Self-Hosted Local & LAN Cinema Platform — Adaptive Player · Music Studio · Downloader · Frame Library**

[![CI](https://github.com/Nauman-rajput/media-hub/actions/workflows/ci.yml/badge.svg)](https://github.com/Nauman-rajput/media-hub/actions/workflows/ci.yml)
[![Node.js](https://img.shields.io/badge/Node.js-22%2B-339933?logo=node.js&logoColor=white)](https://nodejs.org/)
[![Dependencies](https://img.shields.io/badge/npm%20dependencies-0-edb877)](package.json)
[![Platforms](https://img.shields.io/badge/OS-Windows%20%7C%20Linux%20%7C%20Docker-4b5563)](#windows-bat--linux-sh-scripts-guide)
[![Tests](https://img.shields.io/badge/Automated%20Tests-14%20Passing-10b981)](tests/)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

*One unified web app. Zero npm dependencies. Built for adaptive video streaming, live-visualized music playback, fast downloads, unified local media, and secure Wi-Fi LAN sharing.*

<br>

<img src="docs/assets/metrics-strip.svg" alt="Media Hub Key Metrics — 0 Dependencies, 2s ABR, 12 Security Layers, Win/Linux Auto-Setup" width="920">

<br><br>

<img src="docs/screenshots/media-hub-tour.gif" alt="Media Hub Live UI Tour — Overview, ABR Player, Library, Downloader, Settings & Light Mode" width="860">

**[Watch / Download HD Sample Showcase Video (`docs/media/media-hub-showcase.mp4`, 640 KB)](docs/media/media-hub-showcase.mp4)**

</div>

---

## Table of Contents

- [Introduction](#introduction)
- [Visual Showcase & Sample Video](#visual-showcase--sample-video)
- [Features & ABR Visualization](#features--abr-visualization)
- [Media Hub vs. Standalone Projects](#media-hub-vs-standalone-projects)
- [Windows (`.bat`) & Linux (`.sh`) Scripts Guide](#windows-bat--linux-sh-scripts-guide)
- [Quick Start](#quick-start)
- [Architecture & Workflows](#architecture--workflows)
- [Keyboard Shortcuts](#keyboard-shortcuts)
- [Security Architecture](#security-architecture)
- [Configuration & API Reference](#configuration--api-reference)
- [Troubleshooting & FAQ](#troubleshooting--faq)
- [Testing, CI & License](#testing-ci--license)

---

## Introduction

**Media Hub** is a lightweight, self-hosted media platform designed to bring **online video streaming**, **live-visualized audio & music playback**, **media downloading**, and **unified local video & audio library management** together inside one clean cinema-inspired interface.

Instead of juggling separate command-line downloaders, heavy desktop media servers, and browser streaming tools, Media Hub runs as a single **Node.js 22+** process with **zero third-party npm packages** and a pure **vanilla HTML/CSS/JavaScript** frontend. You can watch YouTube/HLS/direct video streams, listen to online audio streams or local lossless music with a real-time Web Audio visualizer, download videos or MP3/FLAC/Opus audio straight into dedicated folders, and share the entire hub safely over your home Wi-Fi with phones, tablets, or TVs protected by a **one-time disposable PIN**.

> [!TIP]
> **Resource-Conscious Design:** Switching away from the **Video Player** automatically pauses video decoding to keep CPU/GPU load low, while **Music Studio** continues playing smoothly via the persistent sidebar mini-player (and auto-pauses when a video starts), and background **Downloads** keep running uninterrupted until completion.

---

## Visual Showcase & Sample Video

### Adaptive Bitrate Player (MSE · 2s Aligned fMP4 Segments)
Seamless quality switching (`Auto`, `Original`, `1080p`–`240p`) without restarting playback, visible buffered seek range, playback speed, subtitles, PiP, and screenshots:

![Media Hub Adaptive Bitrate Video Player](docs/screenshots/player-abr.png)

### Interface Gallery (Dark & Light Cinema Themes)

| Overview Dashboard (Dark) | Overview Dashboard (Light) |
| :---: | :---: |
| ![Overview Dashboard Dark Theme](docs/screenshots/overview-dark.png) | ![Overview Dashboard Light Theme](docs/screenshots/overview-light.png) |

| Unified Local Library (Videos + Audios & Playlists) | Video & Audio Downloader (`yt-dlp`) |
| :---: | :---: |
| ![Frame Unified Local Library](docs/screenshots/library-grid.png) | ![Downloader Live Queue](docs/screenshots/downloader-queue.png) |

### Music Studio (Live Web Audio Visualizer · Bars / Wave / Orb)
Paste and inspect any online audio URL (stream directly or queue an MP3/FLAC download to your `Audios` folder) or play local audio from **Library → Audios** with `fftSize: 2048` spectrum analysis, Bass/Voice/Treble meters, beat pulse, buffered seek bar with time tooltip, 1-click repeat (`off → one → all`), persistent sidebar mini-player, and server-persisted **Recent audio streams** synced across every session and LAN device:

![Media Hub Music Visualizer](docs/screenshots/music-visualizer.png)

### Settings, Appearance & Controls
![Media Hub Settings & Appearance](docs/screenshots/settings.png)

> [!NOTE]
> **Included Sample Video:** Need a quick clean file to test playback right after cloning? Open [`docs/media/media-hub-showcase.mp4`](docs/media/media-hub-showcase.mp4) (`1280×800`, H.264 + AAC, `640 KB`) directly via **Player → File** (or copy it into your `Videos` folder) to verify local playback, seeking, buffered ABR segments, and thumbnail generation immediately.

---

## Features & ABR Visualization

### How the Segmented MSE ABR Engine Works

<div align="center">
<img src="docs/assets/abr-model.svg" alt="Media Hub Segmented MSE ABR Engine — 2s Aligned fMP4 Segments and dB/dt = C/R - 1 Buffer Model" width="920">
</div>

```mermaid
xychart-beta
    title "Auto ABR Buffer Stability (dB/dt = C/R - 1) Over Playback Time"
    x-axis "Playback Time (sec)" [0, 2, 4, 6, 8, 10, 12, 14, 16]
    y-axis "Forward Buffer (seconds)" 0 --> 14
    bar [2, 4, 6, 8, 10, 10, 10, 10, 10]
    line [2, 4, 6, 8, 10, 10, 10, 10, 10]
```

### Core Feature Modules

| Module | Key Capabilities |
| ------ | ---------------- |
| **Adaptive Player** *(Media Bridge + Local)* | YouTube, HLS/M3U8, direct MP4/WebM/MKV & local files · **MSE 2s fMP4 ABR** · seamless mid-stream quality switch (`Auto`, `Original`, `1080p`–`240p`) · ~10s buffer target · visible buffered seek bar · non-blocking buffering pill · seamless stream loop · server-persisted **Recent video streams** · SRT/VTT subtitles · PiP · frame screenshots |
| **Music Studio** *(Web Audio + Range)* | Separate `modules/music/` audio engine (`MP3`, `FLAC`, `M4A`, `AAC`, `Opus`, `OGG`, `WAV`, `WebM`) · `Paste` + `Inspect` metadata preview (stream or download to `Audios`) · exact MIME + HTTP `206` Range streaming · Web Audio `AnalyserNode` (`fftSize 2048`) with **Bars / Wave / Orb** visualizer, Bass/Voice/Treble meters & beat pulse · buffered seek bar + hover tooltip · 1-click loop (`off → one → all`) · persistent sidebar mini-player · server-persisted **Recent audio streams** + `Local audios →` jump |
| **Downloader** *(`yt-dlp` + `FFmpeg`)* | Pre-download metadata & thumbnail inspection · video (`MKV`/`MP4`/`WebM`) or audio-only (`MP3`/`M4A`/`Opus`/`FLAC`/`WAV`) saved to separate `Videos` & `Audios` folders · live SSE progress bar, speed & ETA · scrolling log drawer · cancel/retry/remove/clear controls · automatic sync straight into Library |
| **Unified Local Library** *(Frame)* | **`All \| Videos \| Audios`** switcher · uniform 16:9 video poster grid with cached FFmpeg thumbnails, format/duration badges & watch-progress resume bars · dedicated **Local Audios & Playlists** section (create/filter/delete playlists without touching files, favorites, resume) · instant search (`/`) · source filters & sorting |
| **Wi-Fi LAN & Disposable PIN** | Live zero-restart LAN toggle · **one-time disposable PIN** that auto-rotates immediately after every device connects · live **Connected LAN Devices** panel in Sidebar & Settings · 1-click host-only device revocation · live SSE sync of Recent Streams across PC & mobile |
| **Brand Splash & Offline Shell** | Custom golden SVG startup splash animation (LAN PIN modal waits cleanly until splash completes) · Service Worker (`public/sw.js`) caches intro, header, sidebar & offline screen (`Connection lost.`) with automatic 5-second reconnect |
| **Overview, Themes & Dual-Boot** | Real-time dashboard stats, combined Recently Streamed (Video `Play →` + Audio `Listen →`) & tool readiness (`FFmpeg`, `FFprobe`, `yt-dlp`) · Dark & Light cinema themes · responsive Desktop/Tablet/Mobile layout · automatic Windows (`D:\...`) ↔ Linux (`/run/media/...`) dual-boot path translation for both Videos & Audios |

---

## Media Hub vs. Standalone Projects

**Media Hub** unifies three independent zero-dependency projects into a single platform. If you prefer to install **just one specific tool** instead of the all-in-one hub, each standalone repository is also maintained separately:

### Visual Feature Comparison Matrix

| Capability | **Media Hub** *(All-in-One)* | **[FRAME Player](https://github.com/Nauman-rajput/frame-player)** | **[Media Bridge](https://github.com/Nauman-rajput/Media-Bridge)** | **[Media Downloader](https://github.com/Nauman-rajput/media-downloader)** |
| ---------- | :--: | :--: | :--: | :--: |
| Local Library (Videos + Local Audios & Playlists) | ✅ | ✅ *(videos)* | — | ✅ *(downloads)* |
| Online Streaming (YouTube / HLS / URL) | ✅ | — | ✅ | — |
| Music Studio & Web Audio Visualizer | ✅ | — | — | — |
| `yt-dlp` + `FFmpeg` Downloader Queue | ✅ | — | — | ✅ |
| Unified 2s MSE ABR (Stream + Local) | ✅ | — | ✅ | — |
| Server-Persisted Recent Streams (Video + Audio) | ✅ | — | — | — |
| One-Time Disposable LAN PIN + Devices | ✅ | PIN *(static)* | — | — |
| Animated SVG Splash & Offline Shell | ✅ | — | — | — |
| Zero npm Dependencies (Node 22+) | ✅ | ✅ | ✅ | ✅ |

### Install Any Project Separately

| Project | Best For | Short Introduction | Links |
| ------- | -------- | ------------------ | ----- |
| **[FRAME — Local Video Player](https://github.com/Nauman-rajput/frame-player)** | Local video library & cinema playback | Minimal, zero-dependency local cinema video player with theater UI, ambient lighting, cached FFmpeg thumbnails, resume tracking, `.srt`/`.vtt` subtitles, screenshots, PIN-protected LAN streaming, and zero-install **Browser Local Mode**. | [GitHub Repo](https://github.com/Nauman-rajput/frame-player) · [Live Demo](https://nauman-rajput.github.io/frame-player/) |
| **[Media Bridge](https://github.com/Nauman-rajput/Media-Bridge)** | Online streaming & direct video links | Lightweight, self-hosted streaming player for YouTube/open video pages, HLS/M3U8 streams, direct video URLs, and local files — with adaptive quality selection, FFmpeg compatibility, subtitles, Picture-in-Picture, and frame screenshots. | [GitHub Repo](https://github.com/Nauman-rajput/Media-Bridge) · [Live Demo](https://nauman-rajput.github.io/Media-Bridge/) |
| **[Media Downloader](https://github.com/Nauman-rajput/media-downloader)** | Video & audio downloading (`yt-dlp`) | Standalone, zero-dependency Node.js web UI for `yt-dlp` and `FFmpeg` with pre-download format/quality inspection (`2160p`–`144p`, playlists, subtitles), merged video or audio extraction (`MP3`/`M4A`/`Opus`/`FLAC`/`WAV`), concurrent queue, and live SSE progress logs. | [GitHub Repo](https://github.com/Nauman-rajput/media-downloader) |

---

## Windows (`.bat`) & Linux (`.sh`) Scripts Guide

Media Hub ships with dedicated **first-time auto-setup** and **daily launcher** scripts for both Windows and Linux/macOS, backed by a shared zero-dependency analyzer ([scripts/setup.js](scripts/setup.js)).

### First-Time Setup Auto-Analysis Flow

```mermaid
flowchart TD
    Start["Run SETUP_MEDIA_HUB.bat (Win) or ./setup_media_hub.sh (Linux)"] --> OS{"Detect OS & Package Manager"}
    OS -->|Windows| WinCheck["Check Node.js >= 22, FFmpeg, FFprobe, yt-dlp<br/>Offer 1-click winget install if missing"]
    OS -->|Linux / macOS| LinCheck["Detect pacman / apt / dnf / zypper / apk / brew<br/>Offer native install if missing + chmod +x"]
    WinCheck --> Scan["Run node scripts/setup.js"]
    LinCheck --> Scan
    Scan --> Drives["Scan Existing Config, Sibling Folders, Home Folders &<br/>Mounted Drives (C:-Z: or /run/media, /media, /mnt)"]
    Drives --> Count["Count Real Video Files (.mp4, .mkv, .webm, etc.)<br/>Rank Folders & Locate Exact Tool Binary Paths"]
    Count --> Save["Create Missing Folders & Atomically Write config.json (0600)<br/>Preserves Existing LAN PIN & Custom Settings"]
    Save --> Launch["Ready! Launch via START_MEDIA_HUB.bat or ./start_media_hub.sh"]
```

### Script Summary

| Script | Platform | Purpose | When to Use |
| ------ | -------- | ------- | ----------- |
| **[`SETUP_MEDIA_HUB.bat`](SETUP_MEDIA_HUB.bat)** | Windows | Checks/installs `Node.js 22+`, `FFmpeg`, `FFprobe`, `yt-dlp` via `winget`, scans drives for videos/tools, and generates `config.json`. | Run **once** after cloning (or after moving folders/drives). |
| **[`START_MEDIA_HUB.bat`](START_MEDIA_HUB.bat)** | Windows | Daily launcher: auto-runs setup if `config.json` is missing, opens `http://localhost:8080`, and runs `node server.js` with live logs. | Double-click anytime to start Media Hub. |
| **[`setup_media_hub.sh`](setup_media_hub.sh)** | Linux / macOS | Detects package manager, offers to install missing tools, scans local & mounted drives, sets `+x`, and generates `config.json`. | Run **once** after cloning on Linux/macOS. |
| **[`start_media_hub.sh`](start_media_hub.sh)** | Linux / macOS | Daily launcher: verifies Node.js, auto-runs setup if `config.json` is missing, opens browser (`xdg-open`/`open`), and starts the server. | Run `./start_media_hub.sh` anytime to launch. |
| **[`scripts/setup.js`](scripts/setup.js)** | Cross-Platform | Shared zero-dependency analyzer invoked by both `.bat` and `.sh` (also runnable directly via `npm run setup`). | Direct CLI usage, automation, or `--check` diagnostics. |

<details>
<summary><strong>View Step-by-Step Script Details & CLI Flags</strong></summary>

#### Windows: `SETUP_MEDIA_HUB.bat` & `START_MEDIA_HUB.bat`
- **`SETUP_MEDIA_HUB.bat`** refreshes `Node.js` and `WinGet` in `PATH`, verifies `Node.js >= 22`, `ffmpeg.exe`, `ffprobe.exe`, and `yt-dlp.exe` (offering `winget` installs for `OpenJS.NodeJS.LTS`, `Gyan.FFmpeg`, `yt-dlp.yt-dlp`), runs `scripts/setup.js` to rank all video folders across drives `C:\`–`Z:\`, writes `config.json`, and offers to launch immediately.
- **`START_MEDIA_HUB.bat`** checks if `config.json` exists (auto-running `node scripts\setup.js --auto` on first launch), opens `http://localhost:8080`, and starts `node server.js`.

#### Linux / macOS: `setup_media_hub.sh` & `start_media_hub.sh`
- **`setup_media_hub.sh`** detects `pacman`, `apt-get`, `dnf`, `zypper`, `apk`, or `brew`, verifies `node >= 22`, `ffmpeg`, `ffprobe`, and `yt-dlp`, enforces `chmod +x` on both `.sh` scripts, scans `/run/media/$USER/*`, `/media/*`, `/mnt/*`, `/Volumes/*`, `$HOME/Videos`, and sibling directories, writes `config.json` (`0600`), and offers to launch immediately.
- **`start_media_hub.sh`** resolves the repo directory cleanly from any working directory, auto-runs `scripts/setup.js --auto` if `config.json` is missing, reads the configured port, opens the desktop browser (`xdg-open` / `open`), and runs `exec node server.js`.

#### CLI Flags & npm Commands
```bash
npm run setup                 # Interactive setup (press Enter to accept detected paths)
npm run setup:check           # Read-only dry-run environment & media scan
node scripts/setup.js --auto  # Non-interactive auto-configuration
node scripts/setup.js --json  # Structured JSON environment report
# Same flags work directly on SETUP_MEDIA_HUB.bat and ./setup_media_hub.sh
```

</details>

---

## Quick Start

### 1. Clone & First-Time Auto Setup
```bash
git clone https://github.com/Nauman-rajput/media-hub.git
cd media-hub
```

| Windows | Linux / macOS | Docker |
| ------- | ------------- | ------ |
| `SETUP_MEDIA_HUB.bat` | `chmod +x setup_media_hub.sh start_media_hub.sh`<br>`./setup_media_hub.sh` | `docker build -t media-hub .` |
| `START_MEDIA_HUB.bat` | `./start_media_hub.sh` | `docker run --rm -p 8080:8080 -e MODE=public -e PUBLIC_TOKEN=strong-token media-hub` |

Open **`http://localhost:8080`** in your browser.

---

## Architecture & Workflows

### System Architecture

```mermaid
flowchart LR
    Browser["Browser / Mobile LAN Client<br/>(Vanilla HTML/CSS/JS + MSE ABR + Web Audio + SW)"]
    Server["Media Hub Server (Node.js 22+)<br/>CSP · CSRF · SSRF Guard · Rate Limits · Disposable PIN"]
    Bridge["Bridge Module<br/>/api/bridge/* (+ recent-streams.json)"]
    Music["Music Module<br/>/api/music/* (Range 206 + Playlists)"]
    Downloader["Downloader Module<br/>/api/dl/*"]
    Library["Library Module<br/>/api/lib/*"]
    ABR["Shared ABR Engine<br/>core/abr.js (2s fMP4)"]
    Tools["FFmpeg · FFprobe · yt-dlp"]
    Storage["Local Videos, Audios & Thumbnails"]

    Browser <-->|"HTTP / Range 206 / MSE / SSE"| Server
    Server --> Bridge
    Server --> Music
    Server --> Downloader
    Server --> Library
    Bridge --> ABR
    Library --> ABR
    ABR --> Tools
    Music --> Tools
    Music --> Storage
    Downloader --> Tools
    Library --> Storage
    Downloader --> Storage
```

### Disposable LAN PIN & Segmented ABR Sequence

```mermaid
sequenceDiagram
    autonumber
    participant Phone as Phone / LAN Browser
    participant Server as Media Hub Server
    participant ABR as core/abr.js + FFmpeg
    participant Host as Host PC (localhost)

    Phone->>Server: GET /auth (Header: X-HUB-PIN)
    Server->>Server: timingSafeEqual() check
    Server-->>Phone: 200 OK + Set-Cookie (HttpOnly; SameSite=Strict)
    Server->>Server: Immediately rotate to new random PIN
    Server-->>Host: SSE pinRotated + lanDevices update
    Phone->>Server: GET /api/bridge/abr/:id/segment?seq=N&q=720p
    Server->>ABR: Encode aligned 2s fMP4 chunk
    ABR-->>Server: fMP4 Init + Media Segment
    Server-->>Phone: Append into MSE SourceBuffer (zero restart)
```

<details>
<summary><strong>View Complete Repository File Tree</strong></summary>

```text
media-hub/
├── server.js                 # Main HTTP server, routing, security middleware, LAN/host gating
├── package.json              # Metadata & npm scripts (zero runtime dependencies)
├── config.example.json       # Safe template for config.json (actual config.json is git-ignored)
├── SETUP_MEDIA_HUB.bat       # Windows first-time requirement checker, installer & path analyzer
├── START_MEDIA_HUB.bat       # Windows daily launcher (auto-configures on first run)
├── setup_media_hub.sh        # Linux/macOS first-time setup & package installer (LF, executable)
├── start_media_hub.sh        # Linux/macOS daily launcher (LF, executable)
├── Dockerfile                # Hardened production container with /healthz check
├── docs/
│   ├── assets/               # Vector SVG infographics (metrics, ABR model, security pipeline)
│   ├── screenshots/          # Clean sample-only UI screenshots (Dark/Light) & animated tour GIF
│   └── media/                # Playable HD sample showcase video (media-hub-showcase.mp4)
├── core/
│   ├── abr.js                # Shared 2-second aligned fMP4 MSE ABR segment engine
│   ├── audit.js              # Rotating, redacted security audit logger
│   ├── auth.js               # Disposable LAN PIN, timingSafeEqual, lockout, session registry
│   ├── config.js             # Config loader/saver (0600) + Windows/Linux path adaptation
│   ├── events.js             # Server-Sent Events (SSE) hub for real-time UI updates
│   ├── http.js               # Static file serving with symlink/traversal guard & JSON parser
│   ├── jobs.js               # Concurrency-bounded download & stream job tracker
│   ├── net.js                # SSRF IPv4/IPv6 blocklist, pinned-IP HTTP client & redirect checks
│   ├── range.js              # Safe HTTP Range streaming for direct media playback
│   ├── security.js           # Strict CSP, CSRF, COOP/CORP, Permissions-Policy & rate limiter
│   └── tool-manager.js       # Resolves & inspects ffmpeg, ffprobe, and yt-dlp binaries
├── modules/
│   ├── bridge/               # Online stream resolution (video & audioOnly), ABR & recent-store.js
│   ├── downloader/           # yt-dlp metadata inspector, queue worker & live log streaming
│   ├── library/              # Local video scanner, FFmpeg thumbnail cache, resume & favorites
│   └── music/                # Separate audio module: scanner, ffprobe metadata, playlists & Range audio
├── public/
│   ├── index.html            # Single-page app shell, splash overlay, offline view & modals
│   ├── css/app.css           # Responsive cinema Dark/Light theme styles
│   ├── js/app.js             # Vanilla JS UI controller, MSE ABR player, Web Audio visualizer & SSE
│   ├── sw.js                 # Service Worker caching the app shell & offline error view
│   └── favicon.svg           # Custom golden Media Hub brand logo
├── scripts/
│   └── setup.js              # Cross-platform system, tool & media folder analyzer
├── tests/
│   ├── core.test.js          # SSRF, auth lockout, and setup analyzer unit tests
│   ├── music.test.js         # Audio scanner, Range 206, playlists, favorites & recent streams tests
│   ├── security.test.js      # CSRF, Public mode, CSP/headers, traversal & disposable PIN tests
│   └── integration.test.js   # Live ephemeral HTTP server API integration tests
└── .github/workflows/ci.yml  # Automated CI: zero-deps, secret/binary guard, LF check, tests
```

</details>

---

## Keyboard Shortcuts

| Context | Shortcut | Action |
| ------- | :------: | ------ |
| **Player** | `Space` / `K` | Play / Pause |
| **Player** | `←` / `→` | Seek backward / forward `5s` |
| **Player** | `J` / `L` | Seek backward / forward `10s` |
| **Player** | `↑` / `↓` | Volume up / down (`10%`) |
| **Player** | `M` · `F` · `P` | Mute · Fullscreen · Picture-in-Picture |
| **Music Studio** | `Space` | Play / Pause audio |
| **Music Studio** | `N` / `P` | Next / Previous track in queue |
| **Music Studio** | `←` / `→` | Seek audio backward / forward `5s` |
| **Music Studio** | `M` | Mute / Unmute audio |
| **Library** | `/` | Focus Library search box (Videos & Audios) |
| **Splash / Mobile Nav** | `Esc` | Dismiss startup splash (`Esc`/`Enter`/`Space`) or close mobile sidebar |

---

## Security Architecture

<div align="center">
<img src="docs/assets/security-pipeline.svg" alt="Media Hub 6-Stage Defense-in-Depth Security Request Pipeline" width="920">
</div>

> [!IMPORTANT]
> **Full Threat Model:** See [SECURITY.md](SECURITY.md) for the complete 12-control security matrix, vulnerability disclosure policy, and reverse-proxy deployment checklist.

| Control | Protection |
| ------- | ---------- |
| **Zero npm Dependencies** | Pure Node.js 22+ standard library — eliminates third-party JS supply-chain risk. |
| **SSRF & DNS Rebinding Guard** | Blocks private/loopback/CGNAT/link-local/metadata IPv4 & IPv6 targets, pins resolved IPs, and re-validates every redirect hop. |
| **One-Time Disposable LAN PIN** | `crypto.timingSafeEqual` check, 5-attempt lockout (5 min), `HttpOnly; SameSite=Strict` cookies, and instant PIN rotation after every device unlock. |
| **Localhost Admin Isolation** | Settings changes, PIN reveal, audit log, folder paths, and device disconnection are strictly restricted to loopback (`127.0.0.1` / `::1`). |
| **CSRF & Browser Headers** | Enforces `Origin`/`Host` + `Sec-Fetch-Site` + `application/json` on mutations, strict CSP (`script-src 'self'`, `worker-src 'self'`, `object-src 'none'`, `frame-ancestors 'none'`), `Permissions-Policy`, `COOP`, `CORP`, and conditional `HSTS`. |
| **Filesystem & Symlink Safety** | `path.relative` + `fs.realpathSync` confinement prevents `..`, URL-encoded, null-byte, and symlink escapes. |
| **FFmpeg Protocol Whitelist** | Remote transcoding restricts inputs to `-protocol_whitelist http,https,tcp,tls,crypto`. |
| **Slowloris & Resource Limits** | HTTP `headersTimeout`, `keepAliveTimeout`, `maxHeadersCount`, bounded JSON payloads, per-IP rate limits, and stream/download concurrency caps. |

---

## Configuration & API Reference

Settings live in `config.json` (git-ignored, `0600` permissions — template in [`config.example.json`](config.example.json)) and support environment overrides:

| Environment Variable | Default | Description |
| -------------------- | ------- | ----------- |
| `PORT` | `8080` | HTTP listen port |
| `MODE` | `local` | `local` (full hub + optional Wi-Fi LAN) or `public` (bridge-only with token) |
| `PUBLIC_TOKEN` | `""` | Required `Authorization: Bearer` / `X-Public-Token` when `MODE=public` |
| `LIBRARY_FOLDER` | `config.json` | Local video library directory |
| `DOWNLOAD_FOLDER` | `config.json` | Downloader output directory |
| `MUSIC_FOLDER` | `config.json` | Local music library directory (MP3, FLAC, M4A, AAC, Opus, OGG, WAV) |
| `AUDIO_DOWNLOAD_FOLDER` | `config.json` | Audio-only downloader output directory |
| `THUMBNAIL_FOLDER` | `./thumbnails` | Cached video thumbnails directory |
| `TOOLS_FOLDER` | `./tools` | Optional portable directory containing `ffmpeg`, `ffprobe`, `yt-dlp` |

<details>
<summary><strong>View Full HTTP & SSE API Reference (21 Endpoints)</strong></summary>

| Endpoint | Auth Scope | Purpose |
| -------- | ---------- | ------- |
| `GET /healthz` | Public | Lightweight healthcheck (`{ "ok": true }`) |
| `GET /auth` | LAN | Unlock LAN session via `X-HUB-PIN` header (auto-rotates disposable PIN) |
| `GET /api/status` | Local / LAN | Runtime status, counts, LAN URLs, connected devices (host-only fields gated) |
| `GET /api/events` | Local / LAN | Live SSE stream (download jobs, library/music refresh, recent streams, LAN devices, PIN rotation) |
| `GET /api/tools` | Local / LAN | Tool availability & versions (`ffmpeg`, `ffprobe`, `yt-dlp`) |
| `POST /api/settings` | **Localhost only** | Update folders (Videos, Downloads, Audios), defaults, LAN toggle, PIN length/regeneration |
| `GET /api/audit` | **Localhost only** | Recent redacted security audit log entries |
| `GET /api/lan/devices` | Local / LAN | List connected LAN sessions (no secret tokens exposed) |
| `DELETE /api/lan/devices/:id` | **Localhost only** | Immediately revoke a connected LAN device |
| `POST /api/bridge/resolve` | Local / LAN / Public | Resolve remote URL (YouTube, HLS, direct media, `audioOnly: true`) |
| `GET /api/bridge/abr/:id/segment` | Local / LAN / Public | Serve aligned 2s fMP4 ABR segment for online streams |
| `GET/POST/DELETE /api/bridge/recent` | Local / LAN | Persist, sync & clear recent video & audio streams across sessions and LAN devices |
| `GET /api/lib/videos` | Local / LAN | Scan local & downloaded video collection |
| `GET /api/lib/abr/:id/segment` | Local / LAN | Serve aligned 2s fMP4 ABR segment for local library videos |
| `POST /api/dl/inspect` | Local / LAN | Inspect remote video metadata & available qualities |
| `POST /api/dl/jobs` | Local / LAN | Enqueue a video or audio download job |
| `GET /api/music/tracks` | Local / LAN | Search, filter, sort & paginate local/downloaded audio tracks |
| `GET /api/music/audio/:id` | Local / LAN | Stream audio track with HTTP `206` Range, exact MIME & realpath confinement |
| `GET/POST/PATCH/DELETE /api/music/playlists` | Local / LAN | Manage audio playlists (JSON store only — never deletes files) |
| `GET/POST /api/music/favorites` | Local / LAN | Explicit `add` / `remove` music track favorites |
| `POST /api/music/history` | Local / LAN | Record audio resume position & completion |

</details>

---

## Troubleshooting & FAQ

<details>
<summary><strong>Common Issues & Quick Fixes (Port, LAN Firewall, FFmpeg, Codecs, PowerShell)</strong></summary>

- **Port `8080` is already in use:** Change `"port"` in `config.json`, re-run `SETUP_MEDIA_HUB.bat` / `./setup_media_hub.sh`, or launch with `PORT=9090 ./start_media_hub.sh`.
- **Phone on the same Wi-Fi cannot open the LAN link:**
  1. Enable **LAN Access** in **Settings** on the host PC (`http://localhost:8080`).
  2. Allow inbound TCP traffic on port `8080` (Private/Home network) in Windows Defender Firewall or Linux `ufw`/`firewalld`.
  3. Enter the current disposable PIN shown on the host PC — remember the PIN rotates automatically after every device connects.
- **FFmpeg or `yt-dlp` shows `[MISSING]`:** Run `SETUP_MEDIA_HUB.bat` (Windows) or `./setup_media_hub.sh` (Linux) to install them automatically, or place the binaries inside `./tools` (or your configured `toolsFolder`).
- **A local `.mkv` or HEVC video won't decode natively in the browser:** Click **Try 720p compatible stream** (or pick an ABR quality in the player menu) to let FFmpeg transcode H.264/AAC fMP4 segments on the fly.
- **Windows PowerShell blocks `npm` scripts:** Use `npm.cmd run check` / `npm.cmd test`, or run `node scripts/setup.js` and `node server.js` directly.

</details>

---

## Testing, CI & License

```bash
npm run check         # Syntax-check every JavaScript file
npm run setup:check   # Dry-run environment & media path analyzer
npm test              # Run all 14 unit, music, recent-streams, SSRF, CSRF, CSP, PIN, setup & integration tests
```

Every push and pull request runs automated GitHub Actions CI ([`.github/workflows/ci.yml`](.github/workflows/ci.yml)) verifying zero npm dependencies, secret/runtime file hygiene, `< 5 MB` binary limits, pure LF endings + `bash -n` syntax on `*.sh` scripts, JS syntax, and the full test suite.

- **Contributing:** [CONTRIBUTING.md](CONTRIBUTING.md) · [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)
- **Security:** [SECURITY.md](SECURITY.md)
- **Changelog:** [CHANGELOG.md](CHANGELOG.md)
- **License:** [MIT License](LICENSE)
