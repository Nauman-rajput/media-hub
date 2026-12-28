#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

BIN="./media-hub"
if [[ ! -x "$BIN" ]]; then
  if [[ -x "./target/release/media-hub" ]]; then
    cp "./target/release/media-hub" "$BIN"
    chmod +x "$BIN"
  else
    if ! command -v cargo >/dev/null 2>&1; then
      echo "Error: media-hub binary not found and Rust (cargo) is not installed." >&2
      echo "Run ./setup_media_hub.sh first." >&2
      exit 1
    fi
    echo "Building Media Hub Rust backend (release)..."
    cargo build --release
    cp "./target/release/media-hub" "$BIN"
    chmod +x "$BIN"
  fi
fi

if [[ ! -f "./config.json" ]]; then
  echo "First run detected - creating Videos, Audios, ffmpeg folders and config.json..."
  "$BIN" --setup --auto
fi

PORT_VAL="${PORT:-$(python3 -c 'import json; print(json.load(open("config.json")).get("port", 8080))' 2>/dev/null || echo 8080)}"
URL="http://localhost:${PORT_VAL}"

echo "Starting Media Hub (Rust) on ${URL} ..."

if [[ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]] && command -v xdg-open >/dev/null 2>&1; then
  (sleep 1.5 && xdg-open "$URL" >/dev/null 2>&1) &
elif command -v open >/dev/null 2>&1; then
  (sleep 1.5 && open "$URL" >/dev/null 2>&1) &
fi

exec "$BIN"