<div align="center">

<img src="public/favicon.svg" alt="Media Hub Logo" width="92" height="92">

# Media Hub

**Self-Hosted Local & LAN Cinema Platform — Adaptive Player · Downloader · Frame Library**

[![CI](https://github.com/Nauman-rajput/media-hub/actions/workflows/ci.yml/badge.svg)](https://github.com/Nauman-rajput/media-hub/actions/workflows/ci.yml)
[![Node.js](https://img.shields.io/badge/Node.js-22%2B-339933?logo=node.js&logoColor=white)](https://nodejs.org/)
[![Dependencies](https://img.shields.io/badge/npm%20dependencies-0-edb877)](package.json)
[![Platforms](https://img.shields.io/badge/OS-Windows%20%7C%20Linux%20%7C%20Docker-4b5563)](#windows-bat--linux-sh-scripts-guide)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

*One unified web app. Zero npm dependencies. Built for local playback, seamless ABR streaming, fast downloads, and secure Wi-Fi LAN sharing.*

<br>

<img src="docs/screenshots/media-hub-tour.gif" alt="Media Hub Live UI Tour — Overview, ABR Player, Library, Downloader, Settings & Light Mode" width="860">

**[Watch / Download HD Sample Showcase Video (`docs/media/media-hub-showcase.mp4`, 720 KB)](docs/media/media-hub-showcase.mp4)**

</div>

---

## Table of Contents

- [Introduction](#introduction)
- [Visual Showcase & Sample Video](#visual-showcase--sample-video)
- [Features](#features)
- [Standalone Projects (Install Separately)](#standalone-projects-install-separately)
- [Windows (`.bat`) & Linux (`.sh`) Scripts Guide](#windows-bat--linux-sh-scripts-guide)
- [Quick Start](#quick-start)
- [Architecture & Project Structure](#architecture--project-structure)
- [Keyboard Shortcuts](#keyboard-shortcuts)
- [Security Highlights](#security-highlights)
- [Configuration & Environment Variables](#configuration--environment-variables)
- [API Reference](#api-reference)
- [Troubleshooting & FAQ](#troubleshooting--faq)
- [Testing, CI & Contributing](#testing-ci--contributing)
- [License](#license)

---

## Introduction

**Media Hub** is a lightweight, self-hosted media platform designed to bring **online streaming**, **media downloading**, and **local video library management** together inside one clean cinema-inspired interface.

Instead of juggling separate command-line downloaders, heavy desktop media servers, and browser streaming tools, Media Hub runs as a single **Node.js 22+** process with **zero third-party npm packages** and a pure **vanilla HTML/CSS/JavaScript** frontend. You can watch YouTube/HLS/direct streams or your local video collection on your PC, download new videos directly into your library, and share the entire hub safely over your home Wi-Fi with phones, tablets, or TVs protected by a **one-time disposable PIN**.

### Why Media Hub?
- **Zero npm Dependencies:** Runs entirely on Node.js built-in modules (`node:http`, `node:fs`, `node:crypto`, `node:dns`, `node:child_process`) — fast cold starts, zero `node_modules` bloat, and no third-party JS supply-chain surface.
- **YouTube-Style Segmented ABR:** Both online streams and local library videos can stream via **Media Source Extensions (MSE)** using aligned 2-second fMP4 segments so quality switches happen seamlessly without restarting playback.
- **Resource-Conscious Design:** Switching away from the Player pauses active playback to keep CPU/GPU usage low, while active background downloads continue uninterrupted until finished.
- **Cross-Platform & Dual-Boot Ready:** Includes first-time auto-setup and launcher scripts for both **Windows (`.bat`)** and **Linux/macOS (`.sh`)**, plus automatic path adaptation for shared dual-boot drives.
- **Defense-in-Depth Security:** Built from the ground up with SSRF protection, strict Content Security Policy (CSP), CSRF validation, symlink-safe file serving, Slowloris timeouts, and localhost-only admin isolation.

---

## Visual Showcase & Sample Video

### Adaptive Bitrate Player (MSE · 2s Aligned fMP4 Segments)
Seamless quality switching (`Auto`, `Original`, `1080p`–`240p`) without restarting playback, visible buffered seek range, playback speed, subtitles, PiP, and screenshots:

![Media Hub Adaptive Bitrate Video Player](docs/screenshots/player-abr.png)

### Interface Gallery (Dark & Light Cinema Themes)

| Overview Dashboard (Dark) | Overview Dashboard (Light) |
| :---: | :---: |
| ![Overview Dashboard Dark Theme](docs/screenshots/overview-dark.png) | ![Overview Dashboard Light Theme](docs/screenshots/overview-light.png) |

| Local Video Library (Frame) | Video & Audio Downloader (`yt-dlp`) |
| :---: | :---: |
| ![Frame Local Video Library](docs/screenshots/library-grid.png) | ![Downloader Live Queue](docs/screenshots/downloader-queue.png) |

### Settings, Appearance & Controls
![Media Hub Settings & Appearance](docs/screenshots/settings.png)

### Sample Demo Video
Need a quick sample file to preview Media Hub or test playback right after cloning?
- **HD Showcase Sample (`1280×800`, H.264 + AAC, ~720 KB):** [`docs/media/media-hub-showcase.mp4`](docs/media/media-hub-showcase.mp4)
- **Inline Animated Tour GIF:** [`docs/screenshots/media-hub-tour.gif`](docs/screenshots/media-hub-tour.gif)

You can open `docs/media/media-hub-showcase.mp4` directly via **Player → File** (or copy it into your `Videos` folder) to verify local playback, seeking, buffered ABR segments, and thumbnail generation immediately.

---

## Features

### 1. Adaptive Bitrate Video Player (Media Bridge + Local)
- **Universal Sources:** Play YouTube links, HLS/M3U8 streams, direct MP4/WebM/MKV URLs, and local library files from one unified player.
- **Segmented MSE ABR Engine (`core/abr.js`):** Encodes aligned 2-second fragmented MP4 (`fMP4`) chunks on the fly for both **Online Streams** and **Local Library** videos.
- **Seamless Quality Switching:** Switch between `Auto`, `Original`, `1080p`, `720p`, `480p`, `360p`, or `240p` mid-playback without restarting from `00:00`, with a live on-screen quality change notice.
- **Smart Auto Bitrate (`dB/dt = C/R − 1`):** Dynamically monitors throughput vs. bitrate and maintains a targeted ~10-second forward buffer ahead of the playhead.
- **Visual Buffered Progress Bar:** Clearly displays the buffered range ahead of the current playback position on the seek bar.
- **Playback Extras:** Variable playback speed, SRT/VTT subtitle loading, Picture-in-Picture (PiP), one-click video frame screenshot capture, automatic codec fallback (`720p` compatible stream), and full keyboard shortcut control.

### 2. Video & Audio Downloader (`yt-dlp` + `FFmpeg`)
- **Metadata Preview Before Downloading:** Paste any supported URL to inspect title, channel, duration, thumbnail, and available video/audio qualities before queuing.
- **Flexible Formats:** Download full video (`mkv`, `mp4`, `webm`, etc.) or audio-only tracks with configurable quality and concurrency limits.
- **Live Queue & Real-Time Logs:** Track exact download percentage, speed, and ETA over Server-Sent Events (SSE) alongside a live terminal log viewer.
- **Full Queue Controls:** Cancel active jobs, retry failed jobs, remove entries, or clear finished downloads — completed files automatically appear in your Library.

### 3. Local Video Library (Frame)
- **Cinema Poster Grid:** Clean 16:9 responsive card layout with automatically generated cached FFmpeg thumbnails (`./thumbnails`).
- **Rich Metadata & Resume Tracking:** Format/duration badges on every poster plus bottom-edge resume progress bars so you can pick up right where you left off.
- **Fast Discovery:** Instant search (`/` shortcut), sorting (newest, name, size, duration), favorites filtering, and optional recursive subfolder scanning.

### 4. Wi-Fi LAN Sharing & One-Time Disposable PIN
- **Zero-Restart LAN Toggle:** Enable or disable Wi-Fi LAN access live from **Settings** on the host PC without restarting the server.
- **One-Time Disposable PIN:** Every time a phone, tablet, or second PC unlocks Media Hub with the LAN PIN, the server immediately rotates to a fresh random PIN so old codes cannot be reused. The host PC automatically refreshes the displayed PIN over localhost.
- **Live Connected LAN Devices Panel:** View every connected LAN device (device label, browser, IP, connection time) live in both the **Sidebar** and **Settings**, and revoke/disconnect any device in one click from the host PC.

### 5. Brand Intro Animation & Offline App Shell
- **Animated SVG Startup Splash:** Opens with Media Hub's custom golden SVG emblem animation (skippable with `Esc`, `Enter`, or `Space`). On LAN devices, the PIN prompt waits cleanly until the splash finishes so it never obscures the animation.
- **Offline Service Worker (`public/sw.js`):** Caches the intro screen, header, sidebar, and offline view (`Connection lost.`) inside the browser. If the server is offline, the app still opens cleanly with navigation chrome visible and automatically reconnects every 5 seconds once the server comes back online.

### 6. Overview Dashboard, Themes & Responsive UI
- **Live Overview Dashboard:** Quick-glance stats for library count, active downloads, active streams, tool readiness (`FFmpeg`, `FFprobe`, `yt-dlp`), and recent activity.
- **Dark & Light Themes:** Polished cinema-dark and high-contrast light themes with persistent user preference.
- **Responsive Across Devices:** Audited across desktop, tablet, and mobile viewports with a collapsible navigation drawer.
- **Localhost Audit Viewer:** Inspect redacted security & authentication events directly from Settings on the host machine.

### 7. Dual-Boot Windows & Linux Compatibility
- **Automatic Path Translation:** If you dual-boot Windows and Linux using a shared media drive, `core/config.js` automatically adapts Windows drive paths (`D:\...`) and Linux mount paths (`/run/media/...`) so the same `config.json` keeps working on both OSes.

---

## Standalone Projects (Install Separately)

**Media Hub** unifies three independent zero-dependency projects into a single platform. If you only need **one specific tool** instead of the complete all-in-one hub, you can install and run any of the standalone repositories separately:

| Project | Best For | Short Introduction | Links |
| ------- | -------- | ------------------ | ----- |
| **[FRAME — Local Video Player](https://github.com/Nauman-rajput/frame-player)** | Local video library & cinema playback | A minimal, zero-dependency local cinema video player with theater UI, ambient lighting, cached FFmpeg thumbnails, resume tracking, `.srt`/`.vtt` subtitles, screenshots, and PIN-protected home Wi-Fi LAN streaming — also supports zero-install **Browser Local Mode**. | [GitHub Repo](https://github.com/Nauman-rajput/frame-player) · [Live Demo](https://nauman-rajput.github.io/frame-player/) |
| **[Media Bridge](https://github.com/Nauman-rajput/Media-Bridge)** | Online streaming & direct video links | A lightweight, self-hosted streaming player for YouTube/open video pages, HLS/M3U8 streams, direct video URLs, and local files — featuring adaptive quality selection, FFmpeg stream compatibility, subtitles, Picture-in-Picture, and frame screenshots. | [GitHub Repo](https://github.com/Nauman-rajput/Media-Bridge) · [Live Demo](https://nauman-rajput.github.io/Media-Bridge/) |
| **[Media Downloader](https://github.com/Nauman-rajput/media-downloader)** | Video & audio downloading (`yt-dlp`) | A standalone, zero-dependency Node.js web UI for `yt-dlp` and `FFmpeg` with pre-download format/quality inspection (`2160p`–`144p`, playlists, subtitles), merged video (`MKV`/`MP4`/`WebM`) or audio extraction (`MP3`/`M4A`/`Opus`/`FLAC`/`WAV`), concurrent queue, and live SSE progress logs. | [GitHub Repo](https://github.com/Nauman-rajput/media-downloader) |

> **Tip:** Want all three together in one unified interface with shared MSE ABR streaming, automatic tab pausing, a disposable LAN PIN, and an offline app shell? Stick with **Media Hub** right here.

---

## Windows (`.bat`) & Linux (`.sh`) Scripts Guide

Media Hub ships with dedicated **first-time setup** and **daily launcher** scripts for both Windows and Linux/macOS, backed by a shared zero-dependency analyzer ([scripts/setup.js](scripts/setup.js)).

### Script Summary

| Script | Platform | Purpose | When to Use |
| ------ | -------- | ------- | ----------- |
| **[`SETUP_MEDIA_HUB.bat`](SETUP_MEDIA_HUB.bat)** | Windows | First-time setup: checks/installs `Node.js 22+`, `FFmpeg`, `FFprobe`, `yt-dlp` via `winget`, scans all drives for videos/tools, and writes `config.json`. | Run **once** after cloning (or anytime you move drives/folders). |
| **[`START_MEDIA_HUB.bat`](START_MEDIA_HUB.bat)** | Windows | Daily launcher: auto-runs setup if `config.json` is missing, opens `http://localhost:8080`, and starts the server. | Double-click every time you want to use Media Hub. |
| **[`setup_media_hub.sh`](setup_media_hub.sh)** | Linux / macOS | First-time setup: detects package manager (`pacman`/`apt`/`dnf`/`zypper`/`apk`/`brew`), offers to install missing tools, scans local & mounted drives, sets `+x` permissions, and writes `config.json`. | Run **once** after cloning on Linux/macOS (or after mounting new drives). |
| **[`start_media_hub.sh`](start_media_hub.sh)** | Linux / macOS | Daily launcher: verifies Node.js, auto-runs setup if `config.json` is missing, reads configured port, opens the browser (`xdg-open`/`open`), and starts the server. | Run `./start_media_hub.sh` anytime to launch Media Hub. |
| **[`scripts/setup.js`](scripts/setup.js)** | Cross-Platform | Core environment & path analyzer invoked by both `.bat` and `.sh` scripts (also runnable directly via `npm run setup`). | Direct CLI usage, automation, or dry-run diagnostics. |

### What Each Script Does in Detail

#### Windows: `SETUP_MEDIA_HUB.bat`
1. **PATH Refresh:** Adds standard `Node.js` (`%ProgramFiles%\nodejs`) and `WinGet` (`%LOCALAPPDATA%\Microsoft\WinGet\Links`) folders to the active session PATH.
2. **Requirement Verification & Auto-Install:**
   - Checks that **Node.js `>= 22`** is installed. If missing or outdated, offers to install `OpenJS.NodeJS.LTS` automatically via `winget`.
   - Checks for **`ffmpeg.exe`**, **`ffprobe.exe`**, and **`yt-dlp.exe`** in `./tools`, `../ffmpeg`, and system `PATH`. If missing, offers one-click install via `winget` (`Gyan.FFmpeg` and `yt-dlp.yt-dlp`).
3. **Smart Drive & Folder Analysis:** Runs `node scripts\setup.js` to scan existing config paths, sibling folders (`..\Videos`), user folders (`Videos`, `Downloads`), and mounted drives (`C:\`–`Z:\`), counting real video files in each candidate directory.
4. **Safe Configuration & Launch:** Creates missing directories (`libraryFolder`, `downloadFolder`, `thumbnailFolder`), writes `config.json` while preserving any existing LAN PIN or custom settings, and offers to launch `START_MEDIA_HUB.bat` right away.

#### Windows: `START_MEDIA_HUB.bat`
1. Switches into the Media Hub directory (`cd /d "%~dp0"`).
2. If `config.json` does not exist yet (first run), automatically executes `node scripts\setup.js --auto` so paths are configured before boot.
3. Opens `http://localhost:8080` in your default browser and starts `node server.js` in the console window so you can see live request & job logs.

#### Linux / macOS: `setup_media_hub.sh`
1. **Package Manager Auto-Detection:** Automatically detects `pacman` (Arch/Manjaro), `apt-get` (Debian/Ubuntu), `dnf` (Fedora), `zypper` (openSUSE), `apk` (Alpine), or `brew` (macOS).
2. **Requirement Verification & Auto-Install:** Checks **Node.js `>= 22`**, **`ffmpeg`**, **`ffprobe`**, and **`yt-dlp`** across `PATH`, `./tools`, `../ffmpeg`, and `~/.local/bin`. Offers to install any missing packages through your native package manager (with `y/N` confirmation).
3. **Executable Permissions:** Ensures both `setup_media_hub.sh` and `start_media_hub.sh` have executable (`+x`) permissions.
4. **Linux Mount & Folder Analysis:** Runs `node scripts/setup.js` to scan `/run/media/$USER/*`, `/media/*`, `/mnt/*`, `/Volumes/*`, `$HOME/Videos`, `$HOME/Downloads`, and sibling folders — automatically locating your video collection and external drives without manual path editing.
5. **Safe Configuration & Launch:** Creates missing cache/media directories, writes `config.json` (`0600` permissions, preserving custom settings), and offers to start `./start_media_hub.sh` immediately.

#### Linux / macOS: `start_media_hub.sh`
1. Resolves the project directory cleanly regardless of where the script was invoked from.
2. Verifies Node.js is available (pointing you to `./setup_media_hub.sh` if not).
3. If `config.json` is missing on first launch, runs `node ./scripts/setup.js --auto` automatically.
4. Reads your configured `port` from `config.json` (or `PORT` environment override), opens the browser automatically on desktop sessions (`xdg-open` on Linux, `open` on macOS), and starts `exec node server.js`.

#### Supported Setup Flags & npm Commands

```bash
# Interactive setup (shows detected video folders & tool paths, press Enter to accept)
npm run setup

# Dry-run scan only (inspects tools & folders without modifying config.json)
npm run setup:check
# Windows: SETUP_MEDIA_HUB.bat --check
# Linux:   ./setup_media_hub.sh --check

# Non-interactive auto-configuration (accepts all best detected paths automatically)
# Windows: SETUP_MEDIA_HUB.bat --auto
# Linux:   ./setup_media_hub.sh --auto

# Structured JSON environment report (for scripts/debugging)
node scripts/setup.js --json
```

---

## Quick Start

### Prerequisites
- **Node.js 22+** (required)
- **`ffmpeg`**, **`ffprobe`**, and **`yt-dlp`** (recommended — required for ABR transcoding, thumbnails, and downloads; the setup scripts can install these for you automatically)

### 1. Clone the Repository
```bash
git clone https://github.com/Nauman-rajput/media-hub.git
cd media-hub
```

### 2. Run First-Time Setup
**Windows:**
```bat
SETUP_MEDIA_HUB.bat
```

**Linux / macOS:**
```bash
chmod +x setup_media_hub.sh start_media_hub.sh
./setup_media_hub.sh
```

### 3. Launch Media Hub
**Windows:**
```bat
START_MEDIA_HUB.bat
```
*(or `npm start`)*

**Linux / macOS:**
```bash
./start_media_hub.sh
```
*(Custom port: `PORT=9090 ./start_media_hub.sh`)*

**Docker (Public Bridge Mode or Containerized Deployment):**
```bash
docker build -t media-hub .
docker run --rm -p 8080:8080 -e MODE=public -e PUBLIC_TOKEN=change-me-strong-token media-hub
```

Open **`http://localhost:8080`** in your browser.

---

## Architecture & Project Structure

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

### How Segmented MSE ABR & Disposable LAN PIN Work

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

### Repository Layout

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
│   ├── screenshots/          # UI screenshots (Dark/Light) & inline animated tour GIF
│   └── media/                # Sample HD showcase video (media-hub-showcase.mp4)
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
│   ├── bridge/               # Online stream resolution (YouTube, HLS, direct) & ABR streaming
│   ├── downloader/           # yt-dlp metadata inspector, queue worker & live log streaming
│   └── library/              # Local video scanner, FFmpeg thumbnail cache, resume & favorites
├── public/
│   ├── index.html            # Single-page app shell, splash overlay, offline view & modals
│   ├── css/style.css         # Responsive cinema Dark/Light theme styles
│   ├── js/app.js             # Vanilla JS UI controller, MSE ABR player, SSE & offline handler
│   ├── sw.js                 # Service Worker caching the app shell & offline error view
│   └── favicon.svg           # Custom golden Media Hub brand logo
├── scripts/
│   └── setup.js              # Cross-platform system, tool & media folder analyzer
├── tests/
│   ├── core.test.js          # SSRF, auth lockout, and setup analyzer unit tests
│   ├── security.test.js      # CSRF, Public mode, CSP/headers, traversal & disposable PIN tests
│   └── integration.test.js   # Live ephemeral HTTP server API integration tests
└── .github/workflows/ci.yml  # Automated CI: zero-deps, secret/binary guard, LF check, tests
```

---

## Keyboard Shortcuts

| Context | Key | Action |
| ------- | --- | ------ |
| **Player** | `Space` or `K` | Play / Pause |
| **Player** | `←` / `→` | Seek backward / forward 5 seconds |
| **Player** | `J` / `L` | Seek backward / forward 10 seconds |
| **Player** | `↑` / `↓` | Increase / decrease volume by 10% |
| **Player** | `M` | Mute / Unmute |
| **Player** | `F` | Toggle Fullscreen |
| **Player** | `P` | Toggle Picture-in-Picture (PiP) |
| **Library** | `/` | Focus Library search box |
| **Splash / Mobile Nav** | `Esc` | Dismiss startup splash (`Esc`/`Enter`/`Space`) or close mobile sidebar |

---

## Security Highlights

Media Hub is built around a strict defense-in-depth boundary (see [SECURITY.md](SECURITY.md) for the complete threat model and deployment checklist):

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

## Configuration & Environment Variables

Runtime settings are stored in `config.json` (git-ignored, `0600` file mode — see [`config.example.json`](config.example.json)) and can be edited via `SETUP_MEDIA_HUB.bat` / `./setup_media_hub.sh`, **Settings → Storage** on localhost, or overridden with environment variables:

| Environment Variable | Default | Description |
| -------------------- | ------- | ----------- |
| `PORT` | `8080` | HTTP listen port |
| `MODE` | `local` | `local` (full hub + optional Wi-Fi LAN) or `public` (bridge-only with token) |
| `PUBLIC_TOKEN` | `""` | Required `Authorization: Bearer` / `X-Public-Token` when `MODE=public` |
| `LIBRARY_FOLDER` | `config.json` | Local video library directory |
| `DOWNLOAD_FOLDER` | `config.json` | Downloader output directory |
| `THUMBNAIL_FOLDER` | `./thumbnails` | Cached video thumbnails directory |
| `TOOLS_FOLDER` | `./tools` | Optional portable directory containing `ffmpeg`, `ffprobe`, `yt-dlp` |

---

## API Reference

| Endpoint | Auth Scope | Purpose |
| -------- | ---------- | ------- |
| `GET /healthz` | Public | Lightweight healthcheck (`{ "ok": true }`) |
| `GET /auth` | LAN | Unlock LAN session via `X-HUB-PIN` header (auto-rotates disposable PIN) |
| `GET /api/status` | Local / LAN | Runtime status, counts, LAN URLs, connected devices (host-only fields gated) |
| `GET /api/events` | Local / LAN | Live SSE stream (download jobs, library refresh, LAN devices, PIN rotation notice) |
| `GET /api/tools` | Local / LAN | Tool availability & versions (`ffmpeg`, `ffprobe`, `yt-dlp`) |
| `POST /api/settings` | **Localhost only** | Update folders, defaults, LAN toggle, PIN length/regeneration |
| `GET /api/audit` | **Localhost only** | Recent redacted security audit log entries |
| `GET /api/lan/devices` | Local / LAN | List connected LAN sessions (no secret tokens exposed) |
| `DELETE /api/lan/devices/:id` | **Localhost only** | Immediately revoke a connected LAN device |
| `POST /api/bridge/resolve` | Local / LAN / Public | Resolve remote URL (YouTube, HLS, direct media) |
| `GET /api/bridge/abr/:id/segment` | Local / LAN / Public | Serve aligned 2s fMP4 ABR segment for online streams |
| `GET /api/lib/videos` | Local / LAN | Scan local & downloaded video collection |
| `GET /api/lib/abr/:id/segment` | Local / LAN | Serve aligned 2s fMP4 ABR segment for local library videos |
| `POST /api/dl/inspect` | Local / LAN | Inspect remote video metadata & available qualities |
| `POST /api/dl/jobs` | Local / LAN | Enqueue a video or audio download job |

---

## Troubleshooting & FAQ

- **Port `8080` is already in use:** Change `"port"` in `config.json`, run `SETUP_MEDIA_HUB.bat` / `./setup_media_hub.sh`, or start with `PORT=9090 ./start_media_hub.sh`.
- **Phone on the same Wi-Fi cannot open the LAN link:**
  1. Enable **LAN Access** in **Settings** on the host PC (`http://localhost:8080`).
  2. Allow inbound TCP traffic on port `8080` (Private/Home network) in Windows Defender Firewall or Linux `ufw`/`firewalld`.
  3. Enter the current disposable PIN shown on the host PC — remember that the PIN rotates automatically after every device connects.
- **FFmpeg or `yt-dlp` shows `[MISSING]`:** Run `SETUP_MEDIA_HUB.bat` (Windows) or `./setup_media_hub.sh` (Linux) to install them automatically, or place the binaries inside `./tools` (or your configured `toolsFolder`).
- **A local `.mkv` or HEVC video won't decode natively in the browser:** Click **Try 720p compatible stream** (or pick an ABR quality in the player menu) to let FFmpeg transcode H.264/AAC fMP4 segments on the fly.
- **Windows PowerShell blocks `npm` scripts:** Use `npm.cmd run check` / `npm.cmd test`, or run `node scripts/setup.js` and `node server.js` directly.

---

## Testing, CI & Contributing

### Run Local Verification
```bash
npm run check         # Syntax-check every JavaScript file
npm run setup:check   # Dry-run environment & media path analyzer
npm test              # Run unit, SSRF, CSRF, CSP, Disposable PIN, setup & integration tests
```

Every push and pull request runs automated GitHub Actions CI ([`.github/workflows/ci.yml`](.github/workflows/ci.yml)) verifying zero npm dependencies, secret/runtime file hygiene, `< 5 MB` binary limits, pure LF endings + `bash -n` syntax on `*.sh` scripts, JS syntax, and the full test suite.

### Community & Policies
- Contributions are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md) and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).
- Responsible security disclosure — see [SECURITY.md](SECURITY.md).
- Version history — see [CHANGELOG.md](CHANGELOG.md).

---

## License

Released under the [MIT License](LICENSE).
