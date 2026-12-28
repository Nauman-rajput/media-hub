<div align="center">

<img src="public/favicon.svg" alt="Media Hub Logo" width="92" height="92">

# Media Hub

**Self-Hosted Local & LAN Cinema Platform — Adaptive Player · Music Studio · Downloader · Frame Library**

[![CI](https://github.com/Nauman-rajput/media-hub/actions/workflows/ci.yml/badge.svg)](https://github.com/Nauman-rajput/media-hub/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Nauman-rajput/media-hub?color=edb877&label=Release)](https://github.com/Nauman-rajput/media-hub/releases/latest)
[![Rust](https://img.shields.io/badge/Rust-Axum%20%2B%20Tokio-dea584?logo=rust&logoColor=white)](Cargo.toml)
[![Runtime](https://img.shields.io/badge/Runtime-Single%20Native%20Binary-edb877)](Cargo.toml)
[![Platforms](https://img.shields.io/badge/OS-Windows%20%7C%20Linux%20%7C%20Docker-4b5563)](#windows-bat--linux-sh-scripts-guide)
[![Tests](https://img.shields.io/badge/Rust%20Tests-Passing-10b981)](tests/rust_suite.rs)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

*One unified web app powered by a fast native Rust backend (~5 MB standalone binary, ~6 MB RAM under load). Built for adaptive video streaming, live-visualized music playback with an 8-band interactive EQ, fast downloads with embedded cover art, unified local media, and secure Wi-Fi LAN sharing.*

<br>

<img src="docs/assets/metrics-strip.svg" alt="Media Hub Key Metrics — 0 Dependencies, 2s ABR, 8-Band Live EQ, 12 Security Layers & 19 Tests" width="920">

<br><br>

<img src="docs/screenshots/media-hub-tour.gif" alt="Media Hub Live UI Tour — Interactive Overview, Mirror & Orb Visualizers, 8-Band Live EQ, Ctrl+K Command Palette, Library, Settings & Light Mode" width="860">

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
- [Keyboard Shortcuts & Interactive Gestures](#keyboard-shortcuts--interactive-gestures)
- [Security Architecture](#security-architecture)
- [Configuration & API Reference](#configuration--api-reference)
- [Troubleshooting & FAQ](#troubleshooting--faq)
- [Testing, CI & License](#testing-ci--license)

---

## Introduction

**Media Hub** is a lightweight, self-hosted media platform designed to bring **online video streaming**, **live-visualized audio & music playback**, **media downloading**, and **unified local video & audio library management** together inside one clean cinema-inspired interface.

Instead of juggling separate command-line downloaders, heavy desktop media servers, and browser streaming tools, Media Hub runs as a single native **Rust** (`axum` + `tokio`) binary (~5 MB, no Node.js runtime required) paired with a pure **vanilla HTML/CSS/JavaScript** frontend. You can watch YouTube/HLS/direct video streams, listen to online audio streams or local lossless music with a real-time Web Audio visualizer, download videos or MP3/FLAC/Opus audio straight into dedicated folders, and share the entire hub safely over your home Wi-Fi with phones, tablets, or TVs protected by a **one-time disposable PIN**.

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

### Music Studio (Mirror / Bars / Wave / Orb · Circular Thumbnails · 8-Band Live EQ)
Paste and inspect any online audio URL (stream directly or queue an MP3/M4A/FLAC/Opus download with **automatic thumbnail download & embedded cover art**) or play local audio from **Library → Audios**. Features **Mirror** as the default visualizer alongside **Bars**, **Wave**, and **Orb**, rendering circular track/video thumbnails inside both the spinning vinyl disc and the Orb center circle — powered by an **8-band interactive Web Audio EQ & analyzer** (`Sub` to `Air`, click any band for live `+5.5dB` boost), **multi-band Spectral-Flux beat glow + median-filtered BPM lock**, canvas hover frequency HUD (`Hz`/`kHz`), and server-persisted **Recent audio streams**:

| Music Studio — Mirror Mode (Default) & 8-Band Live EQ | Music Studio — Orb Mode with Circular Thumbnail |
| :---: | :---: |
| ![Media Hub Music Studio Mirror Visualizer & 8-Band EQ](docs/screenshots/music-visualizer.png) | ![Media Hub Music Studio Orb Mode with Circular Artwork](docs/screenshots/music-orb.png) |

### Interactive Quick Jump (`Ctrl+K`) & Settings
Navigate views, trigger actions, or jump straight into any local video or audio track via the **`Ctrl+K` Command Palette** — paired with a full-viewport reactive ambient background (cursor aura, dot constellation grid, orb parallax, illuminated sidebar rail & topbar filament, and spotlight surfaces across every page):

| Quick Jump Command Palette (`Ctrl+K`) | Settings, Appearance & Controls |
| :---: | :---: |
| ![Media Hub Command Palette](docs/screenshots/command-palette.png) | ![Media Hub Settings & Appearance](docs/screenshots/settings.png) |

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

### How the Music Studio Visualizer, 8-Band EQ & Beat Engine Works

<div align="center">
<img src="docs/assets/music-visualizer-pipeline.svg" alt="Media Hub Music Studio 8-Band Live EQ, Spectral-Flux Beat Detector, and 4-Mode Visualizer Pipeline" width="920">
</div>

```mermaid
flowchart LR
    Src["Audio Source<br/>Local Range 206 · Online Stream"] --> EQ["8-Band Peaking EQ<br/>40Hz → 14kHz (+5.5dB click boost)"]
    EQ --> FFT["Web Audio AnalyserNode<br/>fftSize 2048 · Log Bin Averaging"]
    FFT --> Flux["Multi-Band Spectral Flux<br/>0.68·Low (30–180Hz) + 0.32·Mid (180–2.4kHz)"]
    Flux --> Beat["Adaptive Threshold (μ + 1.42σ)<br/>Proportional Glow · Median 8-Beat BPM"]
    FFT --> Canvas["60fps Canvas + Circular Artwork<br/>Mirror (Default) · Bars · Wave · Orb"]
    Beat --> Canvas
    Beat --> Ambient["Synced Stage, Disc, Card &amp;<br/>Page Ambient Glow (--music-beat)"]
```

### Core Feature Modules

| Module | Key Capabilities |
| ------ | ---------------- |
| **Adaptive Player** *(Media Bridge + Local)* | YouTube, HLS/M3U8, direct MP4/WebM/MKV & local files · **MSE 2s fMP4 ABR** · seamless mid-stream quality switch (`Auto`, `Original`, `1080p`–`240p`) · ~10s buffer target · visible buffered seek bar · floating action OSD + left/right double-click `±10s` seek · global drag-and-drop file playback · server-persisted **Recent video streams** · SRT/VTT subtitles · PiP · frame screenshots |
| **Music Studio** *(Web Audio + Live EQ)* | Separate `modules/music/` audio engine (`MP3`, `FLAC`, `M4A`, `AAC`, `Opus`, `OGG`, `WAV`, `WebM`) · `Paste` + `Inspect` metadata preview · exact MIME + HTTP `206` Range streaming + `/api/music/thumb/:id` cover-art serving · **Mirror (default) / Bars / Wave / Orb** visualizer with circular thumbnails in both disc & Orb center · **8-band clickable live Web Audio EQ (`+5.5dB` per band + `Flat EQ`)** · multi-band **Spectral-Flux beat glow + median BPM lock** · hover frequency HUD & click shockwaves · persistent sidebar mini-player |
| **Downloader** *(`yt-dlp` + `FFmpeg`)* | Pre-download metadata & thumbnail inspection · video (`MKV`/`MP4`/`WebM`) or audio-only (`MP3`/`M4A`/`Opus`/`FLAC`/`WAV`) saved to separate `Videos` & `Audios` folders · **automatic `.jpg` thumbnail download, embedded cover art (`--embed-thumbnail`) & metadata (`--add-metadata`) on audio downloads** · live SSE progress bar, speed & ETA · scrolling log drawer · cancel/retry/remove/clear controls · automatic sync straight into Library |
| **Unified Local Library** *(Frame)* | **`All \| Videos \| Audios`** switcher · uniform 16:9 video poster grid with cached FFmpeg thumbnails, shimmer skeleton loaders, format/duration badges & watch-progress resume bars · dedicated **Local Audios & Playlists** section with track artwork thumbnails (create/filter/delete playlists without touching files, favorites with heart-pop feedback, resume) · instant search (`/`, `Esc` to blur) · source filters & sorting |
| **Interactive Cinema UI** *(Zero-Deps)* | **`Ctrl+K` Quick Jump Command Palette** (search views, actions, videos & audios) · **`?` Keyboard Shortcuts dialog** · live cursor-tracking background aura, dot constellation grid & orb parallax · illuminated sidebar rail & topbar light filament · spotlight glow on all cards, inputs & Settings rows · stacked toast notifications · floating back-to-top button · Dark & Light cinema themes |
| **Wi-Fi LAN & Disposable PIN** | Live zero-restart LAN toggle · **one-time disposable PIN** that auto-rotates immediately after every device connects · live **Connected LAN Devices** panel in Sidebar & Settings · 1-click host-only device revocation · live SSE sync of Recent Streams across PC & mobile |
| **Brand Splash, Offline & Dual-Boot** | Custom golden SVG startup splash animation · Service Worker (`public/sw.js`) caches shell & offline screen (`Connection lost.`) with 5-second auto-reconnect · automatic Windows ↔ Linux (`MEDIA_MOUNT_ROOT` / auto-detected mounts) dual-boot path translation |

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
    Start["Extract Media Hub & Run SETUP_MEDIA_HUB.bat (Win) or ./setup_media_hub.sh (Linux)"] --> OS{"Detect OS & Package Manager"}
    OS -->|Windows| WinCheck["Check Node.js >= 22, FFmpeg, FFprobe, yt-dlp<br/>Offer 1-click winget install if missing"]
    OS -->|Linux / macOS| LinCheck["Detect pacman / apt / dnf / zypper / apk / brew<br/>Offer native install if missing + chmod +x"]
    WinCheck --> Scan["Run node scripts/setup.js"]
    LinCheck --> Scan
    Scan --> Locate["Detect Current Media Hub Folder Location (BASE_DIR)"]
    Locate --> Create["Create Self-Contained Folders Inside Media Hub:<br/>Videos/ · Audios/ · ffmpeg/ · thumbnails/"]
    Create --> Save["Atomically Write config.json (0600) Pointing to Local Folders<br/>Preserves Existing config.json & LAN PIN on Re-Runs"]
    Save --> Launch["Ready! Launch via START_MEDIA_HUB.bat or ./start_media_hub.sh"]
```

### Script Summary

| Script | Platform | Purpose | When to Use |
| ------ | -------- | ------- | ----------- |
| **[`SETUP_MEDIA_HUB.bat`](SETUP_MEDIA_HUB.bat)** | Windows | Checks/installs `Node.js 22+`, `FFmpeg`, `FFprobe`, `yt-dlp` via `winget`, creates `Videos/`, `Audios/`, `ffmpeg/`, `thumbnails/` inside Media Hub, and generates `config.json`. | Run **once** after extracting ZIP / cloning. |
| **[`START_MEDIA_HUB.bat`](START_MEDIA_HUB.bat)** | Windows | Daily launcher: verifies Node.js, auto-runs setup if `config.json` is missing, reads configured port, opens browser, and runs `node server.js`. | Double-click anytime to start Media Hub. |
| **[`setup_media_hub.sh`](setup_media_hub.sh)** | Linux / macOS | Detects package manager, offers to install missing tools, creates `Videos/`, `Audios/`, `ffmpeg/`, `thumbnails/` inside Media Hub, sets `+x`, and generates `config.json`. | Run **once** after extracting ZIP / cloning on Linux/macOS. |
| **[`start_media_hub.sh`](start_media_hub.sh)** | Linux / macOS | Daily launcher: verifies Node.js, auto-runs setup if `config.json` is missing, reads configured port, opens browser (`xdg-open`/`open`), and starts the server. | Run `./start_media_hub.sh` anytime to launch. |
| **[`scripts/setup.js`](scripts/setup.js)** | Cross-Platform | Shared zero-dependency self-contained setup utility invoked by both `.bat` and `.sh` (also runnable via `npm run setup`). | Direct CLI usage, automation, or `--check` diagnostics. |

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

| Windows | Linux / macOS | Docker | Cloud (Render) |
| ------- | ------------- | ------ | -------------- |
| `SETUP_MEDIA_HUB.bat` | `chmod +x setup_media_hub.sh start_media_hub.sh`<br>`./setup_media_hub.sh` | `docker build -t media-hub .` | [![Deploy to Render](https://render.com/images/deploy-to-render-button.svg)](https://render.com/deploy?repo=https://github.com/Nauman-rajput/media-hub) |
| `START_MEDIA_HUB.bat` | `./start_media_hub.sh` | `docker run --rm -p 8080:8080 -e MODE=public -e PUBLIC_TOKEN=strong-token media-hub` | Uses [`render.yaml`](render.yaml) (`MODE=public` + auto `PUBLIC_TOKEN`) |

> [!TIP]
> **Portable ZIP Release:** Prefer not to use `git`? Download the latest ready-to-run **`Media-Hub-v*.zip`** from [GitHub Releases](https://github.com/Nauman-rajput/media-hub/releases/latest), extract it anywhere, and double-click `SETUP_MEDIA_HUB.bat` (Windows) or `./setup_media_hub.sh` (Linux/macOS).

Open **`http://localhost:8080`** in your browser.

---

## Architecture & Workflows

### System Architecture

```mermaid
flowchart LR
    Browser["Browser / Mobile LAN Client<br/>(Interactive Ambient UI · Ctrl+K · MSE ABR · 8-Band Web Audio EQ · SW)"]
    Server["Media Hub Server (Rust · Axum + Tokio)<br/>CSP · CSRF · SSRF Pinning · Proxy Guard · Disposable PIN"]
    Bridge["Bridge Module<br/>/api/bridge/* (+ recent-streams.json &amp; thumbnails)"]
    Music["Music Module<br/>/api/music/* (Range 206 · /thumb/:id · Playlists)"]
    Downloader["Downloader Module<br/>/api/dl/* (+ Audio Cover-Art Embedding)"]
    Library["Library Module<br/>/api/lib/*"]
    ABR["Shared ABR Engine<br/>core/abr.js (2s fMP4)"]
    Tools["FFmpeg · FFprobe · yt-dlp"]
    Storage["Local Videos, Audios &amp; Thumbnails"]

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
│   ├── assets/               # Vector SVG infographics (metrics, ABR model, Music EQ/visualizer, security)
│   ├── screenshots/          # Clean sample-only UI screenshots (Dark/Light, Mirror/Orb, Ctrl+K) & tour GIF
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

## Keyboard Shortcuts & Interactive Gestures

| Context | Shortcut / Gesture | Action |
| ------- | :----------------: | ------ |
| **Global** | `Ctrl+K` / `⌘K` | Open Quick Jump Command Palette (views, actions, videos & audios) |
| **Global** | `?` | Toggle Keyboard Shortcuts help dialog |
| **Global** | Drag & Drop file | Drop any local video or audio file anywhere to play instantly |
| **Player** | `Space` / `K` | Play / Pause (with floating OSD feedback) |
| **Player** | `←` / `→` | Seek backward / forward `5s` |
| **Player** | `J` / `L` · Double-click edges | Seek backward / forward `10s` (center double-click toggles fullscreen) |
| **Player** | `↑` / `↓` | Volume up / down (`10%`) |
| **Player** | `M` · `F` · `P` | Mute · Fullscreen · Picture-in-Picture |
| **Music Studio** | `Space` · Click stage/disc | Play / Pause audio (with canvas ripple) |
| **Music Studio** | Double-click stage | Cycle visualizer mode (`Mirror → Bars → Wave → Orb`) |
| **Music Studio** | Click any of 8 meter bands | Toggle live `+5.5dB` Web Audio EQ boost on that frequency band |
| **Music Studio** | `N` / `P` | Next / Previous track in queue |
| **Music Studio** | `←` / `→` · `M` | Seek audio `±5s` · Mute / Unmute |
| **Library** | `/` · `Esc` | Focus Library search box · Blur search box |
| **Splash / Modals / Nav** | `Esc` | Dismiss startup splash, close open dialog, or close mobile sidebar |

---

## Security Architecture

<div align="center">
<img src="docs/assets/security-pipeline.svg" alt="Media Hub 6-Stage Defense-in-Depth Security Request Pipeline" width="920">
</div>

> [!IMPORTANT]
> **Full Threat Model:** See [SECURITY.md](SECURITY.md) for the complete 12-control security matrix, vulnerability disclosure policy, and reverse-proxy deployment checklist.

| Control | Protection |
| ------- | ---------- |
| **Native Rust Backend** | Memory-safe compiled Rust binary (`axum` + `tokio`) with no Node.js runtime or JS dependency tree on the server. |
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
| `PUBLIC_TOKEN` | `""` | Required `Authorization: Bearer` / `X-Public-Token` when `MODE=public` (bridge fails closed `403` if unset) |
| `TRUST_PROXY` | `0` | Set to `1` only behind a trusted reverse proxy; otherwise forwarded loopback headers never grant localhost admin rights |
| `MEDIA_MOUNT_ROOT` | auto | Optional Linux mount root override for dual-boot Windows ↔ Linux path translation |
| `LIBRARY_FOLDER` | `config.json` | Local video library directory |
| `DOWNLOAD_FOLDER` | `config.json` | Downloader output directory |
| `MUSIC_FOLDER` | `config.json` | Local music library directory (MP3, FLAC, M4A, AAC, Opus, OGG, WAV) |
| `AUDIO_DOWNLOAD_FOLDER` | `config.json` | Audio-only downloader output directory |
| `THUMBNAIL_FOLDER` | `./thumbnails` | Cached video thumbnails directory |
| `TOOLS_FOLDER` | `./tools` | Optional portable directory containing `ffmpeg`, `ffprobe`, `yt-dlp` |

<details>
<summary><strong>View Full HTTP & SSE API Reference (22 Endpoints)</strong></summary>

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
| `GET /api/music/thumb/:id` | Local / LAN | Serve local audio sidecar/cached thumbnail or extract embedded cover art via FFmpeg |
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
cargo test -- --nocapture       # Run all unit, security, SSRF, CSRF, CSP, PIN, Range, ABR, Music & integration tests
cargo build --release           # Compile optimized standalone media-hub binary
./media-hub --setup --check     # Dry-run environment & media path check
```

Every push and pull request runs automated GitHub Actions CI ([`.github/workflows/ci.yml`](.github/workflows/ci.yml)) verifying secret/runtime file hygiene, `< 5 MB` repo file limits, pure LF endings + `bash -n` syntax on `*.sh` scripts, the full Rust test suite, and release compilation.

- **Contributing:** [CONTRIBUTING.md](CONTRIBUTING.md) · [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)
- **Security:** [SECURITY.md](SECURITY.md)
- **Changelog:** [CHANGELOG.md](CHANGELOG.md)
- **License:** [MIT License](LICENSE)
