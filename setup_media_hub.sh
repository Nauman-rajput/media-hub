#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

AUTO_MODE=0
DRY_RUN=0
UPDATE_MODE=0
for arg in "$@"; do
  case "$arg" in
    --auto|--yes|-y) AUTO_MODE=1 ;;
    --check|--dry-run) DRY_RUN=1 ;;
    --update|-u) UPDATE_MODE=1 ;;
  esac
done

TOOLS_DIR="${SCRIPT_DIR}/ffmpeg"
ARCH="$(uname -m)"

echo ""
echo "=============================================================="
echo "      Media Hub (Rust) - Linux Setup & Tool Updater"
echo "=============================================================="
echo "Checking Media Hub binary, FFmpeg, yt-dlp, Deno, and folders..."
echo "Tip: Run \"./setup_media_hub.sh --update\" anytime to update all tools."
echo ""

if [[ ! -x "./media-hub" ]]; then
  if ! command -v cargo >/dev/null 2>&1; then
    echo "[MISSING] media-hub binary not found and Rust (cargo) is not installed." >&2
    echo "Download the Linux release tarball from GitHub Releases or install Rust from https://rustup.rs." >&2
    exit 1
  fi
  if [[ "$DRY_RUN" -eq 0 ]]; then
    echo "Building Media Hub Rust binary (release)..."
    cargo build --release
    cp "./target/release/media-hub" "./media-hub"
    chmod +x "./media-hub"
  fi
else
  echo "[OK] media-hub ready"
fi

download_file() {
  local url="$1"
  local out="$2"
  if command -v curl >/dev/null 2>&1; then
    curl -fL --retry 2 --progress-bar -o "$out" "$url"
  elif command -v wget >/dev/null 2>&1; then
    wget -O "$out" "$url"
  else
    echo "[WARN] Neither curl nor wget is installed; cannot download $url" >&2
    return 1
  fi
}

install_ytdlp() {
  local url="https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux"
  if [[ "$ARCH" == "aarch64" || "$ARCH" == "arm64" ]]; then
    url="https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux_aarch64"
  fi
  echo ""
  echo "[DOWNLOAD] Fetching latest yt-dlp..."
  local tmp="${TOOLS_DIR}/yt-dlp.tmp"
  if download_file "$url" "$tmp"; then
    chmod +x "$tmp"
    mv -f "$tmp" "${TOOLS_DIR}/yt-dlp"
    echo "[OK] Installed latest yt-dlp in ./ffmpeg/"
  else
    rm -f "$tmp"
    echo "[WARN] Failed to download yt-dlp." >&2
  fi
}

install_ffmpeg() {
  local url=""
  if [[ "$ARCH" == "x86_64" || "$ARCH" == "amd64" ]]; then
    url="https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linux64-gpl.tar.xz"
  elif [[ "$ARCH" == "aarch64" || "$ARCH" == "arm64" ]]; then
    url="https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linuxarm64-gpl.tar.xz"
  fi
  if [[ -z "$url" ]]; then
    echo "[WARN] Unsupported architecture ($ARCH) for static FFmpeg. Install ffmpeg via your package manager." >&2
    return 1
  fi
  echo ""
  echo "[DOWNLOAD] Fetching latest static FFmpeg & FFprobe..."
  local tmp_dir
  tmp_dir="$(mktemp -d)"
  local archive="${tmp_dir}/ffmpeg.tar.xz"
  if download_file "$url" "$archive"; then
    echo "[EXTRACT] Extracting ffmpeg & ffprobe into ./ffmpeg/..."
    tar -xJf "$archive" -C "$tmp_dir"
    find "$tmp_dir" -type f \( -name "ffmpeg" -o -name "ffprobe" \) -exec cp -f {} "${TOOLS_DIR}/" \;
    chmod +x "${TOOLS_DIR}/ffmpeg" "${TOOLS_DIR}/ffprobe" 2>/dev/null || true
    echo "[OK] Installed latest ffmpeg & ffprobe in ./ffmpeg/"
  else
    echo "[WARN] Failed to download FFmpeg." >&2
  fi
  rm -rf "$tmp_dir"
}

install_deno() {
  local url=""
  if [[ "$ARCH" == "x86_64" || "$ARCH" == "amd64" ]]; then
    url="https://github.com/denoland/deno/releases/latest/download/deno-x86_64-unknown-linux-gnu.zip"
  elif [[ "$ARCH" == "aarch64" || "$ARCH" == "arm64" ]]; then
    url="https://github.com/denoland/deno/releases/latest/download/deno-aarch64-unknown-linux-gnu.zip"
  fi
  if [[ -z "$url" ]] || ! command -v unzip >/dev/null 2>&1; then
    return 0
  fi
  echo ""
  echo "[DOWNLOAD] Fetching latest Deno JS runtime..."
  local tmp_dir
  tmp_dir="$(mktemp -d)"
  local archive="${tmp_dir}/deno.zip"
  if download_file "$url" "$archive"; then
    unzip -qo "$archive" -d "$tmp_dir"
    if [[ -f "${tmp_dir}/deno" ]]; then
      cp -f "${tmp_dir}/deno" "${TOOLS_DIR}/deno"
      chmod +x "${TOOLS_DIR}/deno"
      echo "[OK] Installed latest deno in ./ffmpeg/"
    fi
  else
    echo "[WARN] Failed to download Deno." >&2
  fi
  rm -rf "$tmp_dir"
}

HAS_FFMPEG=0
[[ -x "${TOOLS_DIR}/ffmpeg" && -x "${TOOLS_DIR}/ffprobe" ]] && HAS_FFMPEG=1
[[ "$HAS_FFMPEG" -eq 0 ]] && command -v ffmpeg >/dev/null 2>&1 && command -v ffprobe >/dev/null 2>&1 && HAS_FFMPEG=1

HAS_YTDLP=0
[[ -x "${TOOLS_DIR}/yt-dlp" ]] && HAS_YTDLP=1
[[ "$HAS_YTDLP" -eq 0 ]] && command -v yt-dlp >/dev/null 2>&1 && HAS_YTDLP=1

HAS_JS=0
[[ -x "${TOOLS_DIR}/deno" ]] && HAS_JS=1
[[ "$HAS_JS" -eq 0 ]] && (command -v deno >/dev/null 2>&1 || command -v node >/dev/null 2>&1) && HAS_JS=1

[[ "$HAS_FFMPEG" -eq 1 ]] && echo "[OK]      FFmpeg & FFprobe found" || echo "[MISSING] FFmpeg & FFprobe not found"
[[ "$HAS_YTDLP" -eq 1 ]] && echo "[OK]      yt-dlp found" || echo "[MISSING] yt-dlp not found"
[[ "$HAS_JS" -eq 1 ]] && echo "[OK]      JS runtime found" || echo "[MISSING] Deno / Node.js JS runtime not found (recommended for YouTube)"
echo ""

if [[ "$DRY_RUN" -eq 0 ]]; then
  mkdir -p "$TOOLS_DIR"

  do_yt=0
  if [[ "$UPDATE_MODE" -eq 1 ]]; then
    do_yt=1
  elif [[ "$HAS_YTDLP" -eq 0 ]]; then
    if [[ "$AUTO_MODE" -eq 1 || ! -t 0 ]]; then
      do_yt=1
    else
      read -r -p "Download latest yt-dlp into ./ffmpeg/? [Y/n]: " ans || true
      [[ ! "$ans" =~ ^[Nn]$ ]] && do_yt=1
    fi
  elif [[ "$AUTO_MODE" -eq 0 && -t 0 ]]; then
    read -r -p "Download / update latest yt-dlp into ./ffmpeg/? [Y/n]: " ans || true
    [[ ! "$ans" =~ ^[Nn]$ ]] && do_yt=1
  fi
  [[ "$do_yt" -eq 1 ]] && install_ytdlp

  do_ff=0
  if [[ "$UPDATE_MODE" -eq 1 ]]; then
    do_ff=1
  elif [[ "$HAS_FFMPEG" -eq 0 ]]; then
    if [[ "$AUTO_MODE" -eq 1 || ! -t 0 ]]; then
      do_ff=1
    else
      read -r -p "Download latest FFmpeg & FFprobe into ./ffmpeg/? [Y/n]: " ans || true
      [[ ! "$ans" =~ ^[Nn]$ ]] && do_ff=1
    fi
  elif [[ "$AUTO_MODE" -eq 0 && -t 0 ]]; then
    read -r -p "Update / download latest FFmpeg & FFprobe into ./ffmpeg/? [y/N]: " ans || true
    [[ "$ans" =~ ^[Yy]$ ]] && do_ff=1
  fi
  [[ "$do_ff" -eq 1 ]] && install_ffmpeg

  do_deno=0
  if [[ "$UPDATE_MODE" -eq 1 ]]; then
    do_deno=1
  elif [[ "$HAS_JS" -eq 0 ]]; then
    if [[ "$AUTO_MODE" -eq 1 || ! -t 0 ]]; then
      do_deno=1
    else
      read -r -p "Download latest Deno JS runtime into ./ffmpeg/ (recommended for YouTube)? [Y/n]: " ans || true
      [[ ! "$ans" =~ ^[Nn]$ ]] && do_deno=1
    fi
  fi
  [[ "$do_deno" -eq 1 ]] && install_deno
fi

chmod +x "${SCRIPT_DIR}/setup_media_hub.sh" "${SCRIPT_DIR}/start_media_hub.sh" 2>/dev/null || true

if [[ -x "./media-hub" ]]; then
  ./media-hub --setup "$@"
fi

if [[ "$DRY_RUN" -eq 1 ]]; then
  exit 0
fi

echo ""
[[ -x "${TOOLS_DIR}/yt-dlp" ]] && echo "[READY] yt-dlp: $("${TOOLS_DIR}/yt-dlp" --version 2>/dev/null || echo installed)"
[[ -x "${TOOLS_DIR}/ffmpeg" ]] && echo "[READY] ffmpeg: $("${TOOLS_DIR}/ffmpeg" -version 2>/dev/null | head -n 1 || echo installed)"
[[ -x "${TOOLS_DIR}/deno" ]] && echo "[READY] deno: $("${TOOLS_DIR}/deno" --version 2>/dev/null | head -n 1 || echo installed)"

if [[ "$AUTO_MODE" -eq 0 && -t 0 ]]; then
  echo ""
  read -r -p "Start Media Hub now? [y/N]: " start_now || true
  if [[ "$start_now" =~ ^[Yy]$ ]]; then
    exec "${SCRIPT_DIR}/start_media_hub.sh"
  fi
  echo ""
  echo "Setup complete! Run ./start_media_hub.sh anytime to launch Media Hub."
  echo "To update FFmpeg, yt-dlp, and Deno later, run: ./setup_media_hub.sh --update"
fi
