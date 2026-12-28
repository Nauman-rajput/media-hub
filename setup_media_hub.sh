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
echo "         Media Hub (Rust) - Linux First-Time Setup"
echo "=============================================================="
echo "Checking Rust toolchain, FFmpeg, yt-dlp, and preparing folders..."
echo ""

if [[ ! -x "./media-hub" ]]; then
  if ! command -v cargo >/dev/null 2>&1; then
    echo "[MISSING] Rust (cargo) is required to build media-hub." >&2
    echo "Install from https://rustup.rs and re-run ./setup_media_hub.sh." >&2
    exit 1
  fi
  if [[ "$DRY_RUN" -eq 0 ]]; then
    echo "Building Media Hub Rust binary (release)..."
    cargo build --release
    cp "./target/release/media-hub" "./media-hub"
    chmod +x "./media-hub"
  fi
fi

chmod +x "${SCRIPT_DIR}/setup_media_hub.sh" "${SCRIPT_DIR}/start_media_hub.sh" 2>/dev/null || true

if [[ -x "./media-hub" ]]; then
  ./media-hub --setup "$@"
fi

if [[ "$DRY_RUN" -eq 1 ]]; then
  exit 0
fi

if [[ "$AUTO_MODE" -eq 0 && -t 0 ]]; then
  echo ""
  read -r -p "Start Media Hub now? [y/N]: " start_now || true
  if [[ "$start_now" =~ ^[Yy]$ ]]; then
    exec "${SCRIPT_DIR}/start_media_hub.sh"
  fi
  echo ""
  echo "Setup complete! Run ./start_media_hub.sh anytime to launch Media Hub."
fi