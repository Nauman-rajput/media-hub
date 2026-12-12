#!/usr/bin/env bash
set -euo pipefail

MEDIA_ROOT="/run/media/nauman-rajput/New Volume/You Tube downladed Videos"
SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"

if [[ -f "${SCRIPT_DIR}/server.js" ]]; then
  cd "$SCRIPT_DIR"
elif [[ -f "${MEDIA_ROOT}/media-hub/server.js" ]]; then
  cd "${MEDIA_ROOT}/media-hub"
else
  echo "Error: media-hub/server.js not found." >&2
  exit 1
fi

export PORT="${PORT:-8080}"
export LIBRARY_FOLDER="${LIBRARY_FOLDER:-${MEDIA_ROOT}/Videos}"
export DOWNLOAD_FOLDER="${DOWNLOAD_FOLDER:-${MEDIA_ROOT}/Videos}"
export THUMBNAIL_FOLDER="${THUMBNAIL_FOLDER:-${MEDIA_ROOT}/media-hub/thumbnails}"
export TOOLS_FOLDER="${TOOLS_FOLDER:-${MEDIA_ROOT}/ffmpeg}"

URL="http://localhost:${PORT}"

if ! command -v node >/dev/null 2>&1; then
  echo "Error: Node.js (v22+) is not installed or not in PATH." >&2
  echo "Install Node.js from https://nodejs.org or your package manager and try again." >&2
  exit 1
fi

for tool in ffmpeg ffprobe yt-dlp; do
  if ! command -v "$tool" >/dev/null 2>&1 && [[ ! -x "${TOOLS_FOLDER}/${tool}" ]]; then
    echo "Warning: '${tool}' not found in PATH or ${TOOLS_FOLDER}. Install it via your Linux package manager for full streaming/downloading." >&2
  fi
done

echo "Starting Media Hub on ${URL} ..."
echo "Videos folder: ${LIBRARY_FOLDER}"
echo "Thumbnails:    ${THUMBNAIL_FOLDER}"

# Open browser automatically when running on a desktop Linux/macOS session
if [[ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]] && command -v xdg-open >/dev/null 2>&1; then
  (sleep 1.5 && xdg-open "$URL" >/dev/null 2>&1) &
elif command -v open >/dev/null 2>&1; then
  (sleep 1.5 && open "$URL" >/dev/null 2>&1) &
fi

exec node server.js
