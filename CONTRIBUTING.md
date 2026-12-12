# Contributing to Media Hub

Thank you for your interest in contributing to **Media Hub**!

## Core Principles

1. **Zero npm dependencies** — Keep the runtime strictly on Node.js 22+ built-in modules (`node:*`) and vanilla HTML/CSS/JS.
2. **Strict CSP compliance** — Never introduce inline `<script>` tags or inline event handlers (`onclick`, `onerror`, etc.) in HTML or JS templates.
3. **Security first** — Never weaken SSRF, CSRF, CSP, symlink confinement, or localhost-only admin boundaries.
4. **Cross-platform parity** — Keep Windows (`START_MEDIA_HUB.bat`) and Linux (`start_media_hub.sh`, LF line endings) working smoothly.

## Development Setup

```bash
git clone https://github.com/Nauman-rajput/media-hub.git
cd media-hub
cp config.example.json config.json
node server.js
```

Open `http://localhost:8080`.

## Running Checks & Tests

Before opening a pull request, run both syntax verification and the full test suite:

```bash
npm run check
npm test
```

## Pull Request Guidelines

- Keep PRs focused on a single feature, bug fix, or security improvement.
- Add or update automated tests in `tests/` for any backend or security behavior changes.
- Verify responsive layouts across Desktop (Dark & Light themes) and Mobile (`390px`) for any UI change.
- Never commit personal data or runtime artifacts (`config.json`, `audit.log`, `thumbnails/`, `*-history.json`).
