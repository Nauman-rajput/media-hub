#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

AUTO_MODE=0
DRY_RUN=0
for arg in "$@"; do
  case "$arg" in
    --auto|--yes|-y) AUTO_MODE=1 ;;
    --check|--dry-run) DRY_RUN=1 ;;
  esac
done

echo ""
echo "=============================================================="
echo "            Media Hub - Linux First-Time Setup"
echo "=============================================================="
echo "Scanning requirements, tools, and media folders on this system..."
echo ""

# Detect package manager
PKG_MGR=""
if command -v pacman >/dev/null 2>&1; then
  PKG_MGR="pacman"
elif command -v apt-get >/dev/null 2>&1; then
  PKG_MGR="apt"
elif command -v dnf >/dev/null 2>&1; then
  PKG_MGR="dnf"
elif command -v zypper >/dev/null 2>&1; then
  PKG_MGR="zypper"
elif command -v apk >/dev/null 2>&1; then
  PKG_MGR="apk"
elif command -v brew >/dev/null 2>&1; then
  PKG_MGR="brew"
fi

confirm_yes() {
  local prompt="$1"
  if [[ "$AUTO_MODE" -eq 1 ]]; then
    return 0
  fi
  if [[ ! -t 0 ]]; then
    return 1
  fi
  local reply=""
  read -r -p "${prompt} [Y/n]: " reply || true
  [[ -z "$reply" || "$reply" =~ ^[Yy]$ ]]
}

install_packages() {
  local pkgs=("$@")
  [[ ${#pkgs[@]} -eq 0 ]] && return 0

  local sudo_cmd=()
  if [[ "${EUID:-$(id -u)}" -ne 0 ]] && command -v sudo >/dev/null 2>&1; then
    sudo_cmd=(sudo)
  fi

  case "$PKG_MGR" in
    pacman)
      "${sudo_cmd[@]}" pacman -Sy --needed --noconfirm "${pkgs[@]}"
      ;;
    apt)
      "${sudo_cmd[@]}" apt-get update
      "${sudo_cmd[@]}" apt-get install -y "${pkgs[@]}"
      ;;
    dnf)
      "${sudo_cmd[@]}" dnf install -y "${pkgs[@]}"
      ;;
    zypper)
      "${sudo_cmd[@]}" zypper --non-interactive install "${pkgs[@]}"
      ;;
    apk)
      "${sudo_cmd[@]}" apk add --no-cache "${pkgs[@]}"
      ;;
    brew)
      brew install "${pkgs[@]}"
      ;;
    *)
      echo "No supported package manager detected. Please install manually: ${pkgs[*]}" >&2
      return 1
      ;;
  esac
}

# 1. Check Node.js >= 22
NODE_MAJOR=0
if command -v node >/dev/null 2>&1; then
  NODE_MAJOR="$(node -p 'process.versions.node.split(".")[0]' 2>/dev/null || echo 0)"
fi

MISSING_PKGS=()
if [[ "$NODE_MAJOR" -lt 22 ]]; then
  echo "[MISSING] Node.js v22+ is required (found major version: ${NODE_MAJOR})."
  MISSING_PKGS+=(nodejs)
fi

has_tool() {
  local name="$1"
  command -v "$name" >/dev/null 2>&1 \
    || [[ -x "${SCRIPT_DIR}/tools/${name}" ]] \
    || [[ -x "${SCRIPT_DIR}/../ffmpeg/${name}" ]] \
    || [[ -x "${HOME}/.local/bin/${name}" ]]
}

if ! has_tool ffmpeg || ! has_tool ffprobe; then
  echo "[MISSING] ffmpeg / ffprobe not found in PATH or local folders."
  MISSING_PKGS+=(ffmpeg)
fi

if ! has_tool yt-dlp; then
  echo "[MISSING] yt-dlp not found in PATH or local folders."
  MISSING_PKGS+=(yt-dlp)
fi

if [[ ${#MISSING_PKGS[@]} -gt 0 && "$DRY_RUN" -eq 0 ]]; then
  if [[ -n "$PKG_MGR" ]]; then
    echo "Detected package manager: ${PKG_MGR}"
    if confirm_yes "Install missing packages (${MISSING_PKGS[*]}) via ${PKG_MGR}?"; then
      install_packages "${MISSING_PKGS[@]}" || echo "Warning: some packages failed to install automatically." >&2
    fi
  else
    echo "Please install: ${MISSING_PKGS[*]} and re-run this script." >&2
  fi
fi

# Re-check Node.js before invoking analyzer
if ! command -v node >/dev/null 2>&1; then
  echo "Error: Node.js v22+ is required to continue setup." >&2
  echo "Install from https://nodejs.org or via nvm/package manager, then re-run ./setup_media_hub.sh." >&2
  exit 1
fi

NODE_MAJOR="$(node -p 'process.versions.node.split(".")[0]' 2>/dev/null || echo 0)"
if [[ "$NODE_MAJOR" -lt 22 ]]; then
  echo "Error: Node.js v22+ is required (currently installed: $(node -v))." >&2
  echo "Upgrade Node.js (e.g. via nvm: 'nvm install 22') and re-run ./setup_media_hub.sh." >&2
  exit 1
fi

# 2. Ensure launcher scripts are executable
chmod +x "${SCRIPT_DIR}/setup_media_hub.sh" "${SCRIPT_DIR}/start_media_hub.sh" 2>/dev/null || true

# 3. Run cross-platform analyzer & config generator
node "${SCRIPT_DIR}/scripts/setup.js" "$@"

if [[ "$DRY_RUN" -eq 1 ]]; then
  exit 0
fi

# 4. Offer to start Media Hub right away in interactive mode
if [[ "$AUTO_MODE" -eq 0 && -t 0 ]]; then
  echo ""
  read -r -p "Start Media Hub now? [y/N]: " start_now || true
  if [[ "$start_now" =~ ^[Yy]$ ]]; then
    exec "${SCRIPT_DIR}/start_media_hub.sh"
  fi
  echo ""
  echo "Setup complete! Run ./start_media_hub.sh anytime to launch Media Hub."
fi
