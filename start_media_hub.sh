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

if ! command -v node >/dev/null 2>&1; then
  echo "Error: Node.js (v22+) is not installed or not in PATH." >&2
  echo "Run ./setup_media_hub.sh to install requirements and configure paths." >&2
  exit 1
fi

# First-run auto-configuration if config.json does not exist yet
if [[ ! -f "./config.json" ]]; then
  echo "First run detected - analyzing paths and requirements..."
  node "./scripts/setup.js" --auto
fi

PORT_VAL="${PORT:-$(node -p 'try{JSON.parse(require("fs").readFileSync("./config.json","utf8")).port||8080}catch{8080}' 2>/dev/null || echo 8080)}"
URL="http://localhost:${PORT_VAL}"

echo "Starting Media Hub on ${URL} ..."

# Open browser automatically when running on a desktop Linux/macOS session
if [[ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]] && command -v xdg-open >/dev/null 2>&1; then
  (sleep 1.5 && xdg-open "$URL" >/dev/null 2>&1) &
elif command -v open >/dev/null 2>&1; then
  (sleep 1.5 && open "$URL" >/dev/null 2>&1) &
fi

exec node server.js
