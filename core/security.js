'use strict';

const { parseHost, isLoopback, isPrivatePeer, normalizeIP } = require('./net');
const { timingSafeCompare } = require('./auth');

const CSP = [
  "default-src 'self'",
  "base-uri 'self'",
  "form-action 'self'",
  "object-src 'none'",
  "img-src 'self' data: blob: https:",
  "media-src 'self' blob:",
  "style-src 'self' 'unsafe-inline'",
  "font-src 'self' data: https://cdn.jsdelivr.net",
  "script-src 'self'",
  "worker-src 'self'",
  "connect-src 'self'",
  "frame-ancestors 'none'",
].join('; ');

function applySecurityHeaders(res, req = null) {
  res.setHeader('Content-Security-Policy', CSP);
  res.setHeader('X-Content-Type-Options', 'nosniff');
  res.setHeader('Referrer-Policy', 'no-referrer');
  res.setHeader('X-Frame-Options', 'DENY');
  res.setHeader('Cross-Origin-Opener-Policy', 'same-origin');
  res.setHeader('Cross-Origin-Resource-Policy', 'same-origin');
  res.setHeader('Permissions-Policy', 'camera=(), microphone=(), geolocation=(), payment=(), usb=()');
  const isHttps = Boolean(
    req?.socket?.encrypted ||
    String(req?.headers?.['x-forwarded-proto'] || '').split(',')[0].trim().toLowerCase() === 'https'
  );
  if (isHttps) {
    res.setHeader('Strict-Transport-Security', 'max-age=31536000; includeSubDomains');
  }
}

/**
 * Enforces CSRF protection on every state-changing request (POST/PUT/PATCH/DELETE).
 */
function checkCsrf(req) {
  const method = (req.method || 'GET').toUpperCase();
  if (!['POST', 'PUT', 'PATCH', 'DELETE'].includes(method)) return { ok: true };

  const secFetch = String(req.headers['sec-fetch-site'] || '').toLowerCase();
  if (secFetch === 'cross-site') {
    return { ok: false, status: 403, error: 'Cross-site requests are blocked.' };
  }

  const origin = req.headers.origin;
  if (origin) {
    try {
      const oHost = new URL(origin).host.toLowerCase();
      const reqHost = String(req.headers.host || '').toLowerCase();
      if (oHost !== reqHost) {
        return { ok: false, status: 403, error: 'Origin mismatch.' };
      }
    } catch {
      return { ok: false, status: 403, error: 'Invalid Origin header.' };
    }
  }

  const ct = String(req.headers['content-type'] || '').toLowerCase();
  if (!ct.includes('application/json')) {
    return { ok: false, status: 415, error: 'Content-Type must be application/json.' };
  }

  return { ok: true };
}

function createRateLimiter({ windowMs = 60_000, max = 30 } = {}) {
  const hits = new Map(); // key -> number[]
  function pruneStale(now) {
    const cutoff = now - windowMs;
    for (const [k, arr] of hits.entries()) {
      const next = arr.filter(ts => ts > cutoff);
      if (next.length) hits.set(k, next);
      else hits.delete(k);
    }
  }
  return function check(key) {
    const now = Date.now();
    if (hits.size > 500 && !hits.has(key)) pruneStale(now);
    const cutoff = now - windowMs;
    const arr = (hits.get(key) || []).filter(ts => ts > cutoff);
    if (arr.length >= max) {
      hits.set(key, arr);
      return false;
    }
    arr.push(now);
    hits.set(key, arr);
    return true;
  };
}

function hasProxyForwardHeaders(req) {
  return Boolean(
    req?.headers?.['x-forwarded-for'] ||
    req?.headers?.['x-real-ip'] ||
    req?.headers?.['forwarded'] ||
    req?.headers?.['cf-connecting-ip']
  );
}

/**
 * Checks peer IP, LAN/Public mode, and authentication.
 */
function checkAccess(req, pathname, { getConfig, auth }) {
  const cfg = getConfig();
  const peerIp = normalizeIP(req.socket?.remoteAddress || '127.0.0.1');
  // Do not treat proxied requests arriving over loopback as localhost admin unless explicitly trusted
  const trustProxy = process.env.TRUST_PROXY === '1';
  const local = isLoopback(peerIp) && (trustProxy || !hasProxyForwardHeaders(req));

  // Public mode restrictions
  if (cfg.mode === 'public') {
    if (
      pathname.startsWith('/api/dl/') ||
      pathname.startsWith('/api/lib/') ||
      pathname.startsWith('/api/music/') ||
      pathname === '/api/bridge/recent' ||
      pathname === '/api/settings' ||
      pathname === '/api/audit' ||
      pathname.startsWith('/api/lan/') ||
      pathname === '/api/events'
    ) {
      return { ok: false, status: 403, error: 'Disabled in public mode.' };
    }
    if (pathname.startsWith('/api/bridge/')) {
      if (!cfg.publicToken) {
        return { ok: false, status: 403, error: 'Public bridge is disabled until PUBLIC_TOKEN is configured.' };
      }
      const bearer = String(req.headers.authorization || '').replace(/^Bearer\s+/i, '').trim();
      const hdr = String(req.headers['x-public-token'] || '').trim();
      const provided = bearer || hdr;
      if (!timingSafeCompare(provided, cfg.publicToken)) {
        return { ok: false, status: 401, error: 'Valid public token required.' };
      }
    }
    return { ok: true, local: false, peerIp };
  }

  // Local mode
  if (local) return { ok: true, local: true, peerIp };

  if (!cfg.lanAccess) {
    return { ok: false, status: 403, error: 'LAN access is disabled.' };
  }

  if (!isPrivatePeer(peerIp)) {
    return { ok: false, status: 403, error: 'Only private LAN peers are allowed.' };
  }

  // Allow /auth and static shell so LAN user can unlock
  if (pathname === '/auth' || pathname === '/' || !pathname.startsWith('/api/')) {
    return { ok: true, local: false, peerIp };
  }

  if (!auth.hasValidSession(req)) {
    return { ok: false, status: 401, error: 'PIN unlock required.' };
  }

  return { ok: true, local: false, peerIp };
}

module.exports = { CSP, applySecurityHeaders, checkCsrf, createRateLimiter, checkAccess };
