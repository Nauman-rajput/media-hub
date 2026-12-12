# Security Policy

Media Hub is designed with a **defense-in-depth, zero-dependency** security architecture suitable for self-hosted local and private Wi-Fi LAN deployments.

## Supported Versions

| Version | Supported |
| ------- | --------- |
| `1.x`   | Yes       |

## Reporting a Vulnerability

If you discover a security vulnerability in Media Hub, **please do not open a public GitHub issue with exploit details**.

Instead:
1. Use GitHub's **Private Vulnerability Reporting** (Security Advisories) on this repository, or contact the maintainer privately.
2. Include a clear description, reproduction steps, affected files/endpoints, and potential impact.
3. We aim to acknowledge reports within **72 hours** and publish a fix as promptly as possible.

---

## Built-In Security Architecture

| Security Control | Implementation | Location |
| ---------------- | -------------- | -------- |
| **Zero Supply-Chain Risk** | Built strictly on Node.js 22+ built-in modules (`node:http`, `node:crypto`, `node:dns`, `node:child_process`, etc.) — zero third-party npm packages. | `package.json` |
| **SSRF & DNS Rebinding Guard** | Blocks private, loopback, CGNAT, link-local, multicast, and cloud metadata IPv4/IPv6 ranges (`127.0.0.0/8`, `10.0.0.0/8`, `169.254.169.254`, `::1`, `fc00::/7`, IPv4-mapped IPv6, NAT64, 6to4). Pins resolved IP on HTTP connections and re-validates every redirect hop. | `core/net.js` |
| **FFmpeg Protocol Whitelist** | All remote FFmpeg inputs enforce `-protocol_whitelist http,https,tcp,tls,crypto`, preventing `file://`, `concat:`, or pipe SSRF tricks. | `core/abr.js`, `modules/bridge/index.js` |
| **One-Time Disposable LAN PIN** | Numeric server-generated PIN (6/8/10 digits) verified via constant-time `crypto.timingSafeEqual`. Immediately rotates after every successful device connection so captured PINs cannot be reused. Brute-force protected with 5-attempt lockout (5 min) and rate limiting. | `core/auth.js`, `server.js` |
| **Hardened Session Cookies** | LAN sessions use cryptographically random 192-bit tokens in `HttpOnly; SameSite=Strict; Path=/` cookies with 12-hour TTL, live device tracking, and 1-click host revocation. | `core/auth.js` |
| **Localhost Administrative Boundary** | Settings (`POST /api/settings`), audit log (`GET /api/audit`), folder paths, PIN reveal, and device disconnect (`DELETE /api/lan/devices/:id`) are strictly restricted to loopback (`127.0.0.1` / `::1`). | `server.js`, `core/security.js` |
| **CSRF Defense** | Every state-changing request (`POST`, `PUT`, `PATCH`, `DELETE`) enforces `Sec-Fetch-Site` check, `Origin` / `Host` match, and mandatory `Content-Type: application/json`. | `core/security.js` |
| **Strict Browser Headers** | Enforces strict CSP (`default-src 'self'`, `script-src 'self'`, `worker-src 'self'`, `object-src 'none'`, `base-uri 'self'`, `form-action 'self'`, `frame-ancestors 'none'`), `X-Content-Type-Options: nosniff`, `X-Frame-Options: DENY`, `Referrer-Policy: no-referrer`, `COOP: same-origin`, `CORP: same-origin`, `Permissions-Policy`, and conditional `HSTS` over HTTPS. | `core/security.js` |
| **Filesystem & Symlink Confinement** | Static assets and library video serving verify both `path.relative` and `fs.realpathSync` containment to block `..` traversal, URL-encoded traversal, null bytes, and symlink escapes. | `core/http.js`, `modules/library/index.js` |
| **DoS / Slowloris Resilience** | Bounded JSON request body size (1 MB), HTTP `headersTimeout` (15s), `keepAliveTimeout` (65s), `maxHeadersCount` (64), per-IP rate limiters, and concurrency caps on streams and downloads. | `server.js`, `core/http.js`, `core/jobs.js` |
| **Public Mode Isolation** | When `MODE=public`, Downloader, Library, Settings, and Audit endpoints are disabled (`403`) and bridge endpoints require `PUBLIC_TOKEN`. | `core/security.js` |
| **Safe Audit Logging** | Rotating 256 KB audit log (`audit.log`) records auth events, PIN rotations, disconnects, and settings changes without ever logging PINs, tokens, or cookies. | `core/audit.js` |

## Deployment Security Checklist

- **Never commit `config.json`** — it is ignored via `.gitignore` and written with `0600` permissions on POSIX systems.
- **Keep LAN access off when not needed** — or leave it enabled only on trusted private Wi-Fi networks (non-RFC1918 public peers are rejected automatically in `local` mode).
- **Use HTTPS in public deployments** — place Media Hub behind a TLS-terminating reverse proxy (e.g., Nginx, Caddy, Cloudflare, Render) and always set a strong `PUBLIC_TOKEN` when running `MODE=public`.
- **Keep external binaries updated** — periodically update `ffmpeg`, `ffprobe`, and `yt-dlp`.
