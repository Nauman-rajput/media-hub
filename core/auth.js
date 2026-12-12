'use strict';

const crypto = require('node:crypto');

const COOKIE_NAME = 'hub_session';
const SESSION_TTL_MS = 12 * 3600 * 1000;
const MAX_FAILURES = 5;
const LOCKOUT_MS = 5 * 60 * 1000;

function generatePin(length = 6) {
  const len = [6, 8, 10].includes(Number(length)) ? Number(length) : 6;
  let out = '';
  for (let i = 0; i < len; i++) {
    out += String(crypto.randomInt(0, 10));
  }
  return out;
}

function timingSafeCompare(a, b) {
  const bufA = Buffer.from(String(a || ''), 'utf8');
  const bufB = Buffer.from(String(b || ''), 'utf8');
  if (bufA.length !== bufB.length || bufA.length === 0) {
    // Compare against dummy buffer to keep constant-time feel
    const dummy = Buffer.alloc(Math.max(1, bufB.length));
    crypto.timingSafeEqual(dummy, bufB.length ? bufB : Buffer.alloc(1));
    return false;
  }
  return crypto.timingSafeEqual(bufA, bufB);
}

function parseCookies(cookieHeader) {
  const out = {};
  for (const part of String(cookieHeader || '').split(';')) {
    const idx = part.indexOf('=');
    if (idx <= 0) continue;
    out[part.slice(0, idx).trim()] = decodeURIComponent(part.slice(idx + 1).trim());
  }
  return out;
}

function parseDeviceInfo(userAgent = '') {
  const ua = String(userAgent || '');
  let kind = 'desktop';
  let os = 'Device';

  if (/android/i.test(ua)) {
    kind = /tablet|ipad/i.test(ua) ? 'tablet' : 'mobile';
    const modelM = /Android[^;]*;\s*([^;)]+?)(?:\s+Build\/|\))/i.exec(ua);
    const model = modelM && modelM[1] && modelM[1].trim() !== 'K' ? modelM[1].trim() : '';
    os = model ? model : 'Android';
  } else if (/iphone/i.test(ua)) {
    kind = 'mobile';
    os = 'iPhone';
  } else if (/ipad/i.test(ua)) {
    kind = 'tablet';
    os = 'iPad';
  } else if (/windows/i.test(ua)) {
    os = 'Windows';
  } else if (/mac os x|macintosh/i.test(ua)) {
    os = 'macOS';
  } else if (/linux/i.test(ua)) {
    os = 'Linux';
  }

  let browser = '';
  if (/edg\//i.test(ua)) browser = 'Edge';
  else if (/opr\/|opera/i.test(ua)) browser = 'Opera';
  else if (/firefox\//i.test(ua)) browser = 'Firefox';
  else if (/chrome\/|crios\//i.test(ua)) browser = 'Chrome';
  else if (/safari\//i.test(ua)) browser = 'Safari';

  return {
    name: browser ? `${os} · ${browser}` : os,
    kind,
  };
}

function createAuthManager({ getConfig, audit }) {
  const sessions = new Map(); // token -> { id, ip, name, kind, connectedAt, lastSeenAt, expiresAt, liveCount }
  const failures = new Map(); // ip -> { count, lockedUntil }

  function pruneExpired() {
    const now = Date.now();
    for (const [tok, sess] of sessions.entries()) {
      if (now > sess.expiresAt) sessions.delete(tok);
    }
  }

  function isLockedOut(ip) {
    const rec = failures.get(ip);
    if (!rec) return false;
    if (rec.lockedUntil && Date.now() < rec.lockedUntil) return true;
    if (rec.lockedUntil && Date.now() >= rec.lockedUntil) failures.delete(ip);
    return false;
  }

  function recordFailure(ip) {
    const rec = failures.get(ip) || { count: 0, lockedUntil: 0 };
    rec.count += 1;
    if (rec.count >= MAX_FAILURES) {
      rec.lockedUntil = Date.now() + LOCKOUT_MS;
    }
    failures.set(ip, rec);
    return rec;
  }

  function clearFailures(ip) {
    failures.delete(ip);
  }

  function getSessionForReq(req) {
    const cookies = parseCookies(req.headers.cookie);
    const token = cookies[COOKIE_NAME];
    if (!token) return null;
    const sess = sessions.get(token);
    if (!sess) return null;
    if (Date.now() > sess.expiresAt) {
      sessions.delete(token);
      return null;
    }
    return sess;
  }

  function hasValidSession(req) {
    const sess = getSessionForReq(req);
    if (!sess) return false;
    sess.lastSeenAt = Date.now();
    return true;
  }

  function trackLiveClient(req, res, onChange) {
    const sess = getSessionForReq(req);
    if (!sess) return;
    sess.liveCount = (sess.liveCount || 0) + 1;
    sess.lastSeenAt = Date.now();
    if (onChange) onChange();
    res.on('close', () => {
      sess.liveCount = Math.max(0, (sess.liveCount || 1) - 1);
      sess.lastSeenAt = Date.now();
      if (onChange) onChange();
    });
  }

  function unlock(pinAttempt, ip, userAgent = '') {
    if (isLockedOut(ip)) {
      return { ok: false, status: 429, error: 'Too many wrong PIN attempts. Try again in 5 minutes.' };
    }
    const cfg = getConfig();
    if (!cfg.lanPin || !timingSafeCompare(pinAttempt, cfg.lanPin)) {
      const rec = recordFailure(ip);
      if (audit) audit.log('login fail', ip);
      const remaining = Math.max(0, MAX_FAILURES - rec.count);
      return {
        ok: false,
        status: rec.count >= MAX_FAILURES ? 429 : 401,
        error: rec.count >= MAX_FAILURES
          ? 'Locked out for 5 minutes after 5 failed attempts.'
          : `Invalid PIN (${remaining} tries remaining).`,
      };
    }

    clearFailures(ip);
    pruneExpired();
    const token = crypto.randomBytes(24).toString('hex');
    const info = parseDeviceInfo(userAgent);
    const now = Date.now();
    // Deduplicate stale idle sessions from same IP + device name so list stays clean
    for (const [oldTok, oldSess] of sessions.entries()) {
      if (oldSess.ip === ip && oldSess.name === info.name && (oldSess.liveCount || 0) === 0) {
        sessions.delete(oldTok);
      }
    }
    const device = {
      id: crypto.randomBytes(6).toString('hex'),
      ip,
      name: info.name,
      kind: info.kind,
      connectedAt: now,
      lastSeenAt: now,
      expiresAt: now + SESSION_TTL_MS,
      liveCount: 0,
    };
    sessions.set(token, device);
    if (audit) audit.log('login ok', `${ip} (${info.name})`);
    return {
      ok: true,
      token,
      deviceId: device.id,
      cookie: `${COOKIE_NAME}=${token}; HttpOnly; SameSite=Strict; Path=/; Max-Age=${Math.floor(SESSION_TTL_MS / 1000)}`,
    };
  }

  function listDevices() {
    pruneExpired();
    const now = Date.now();
    return [...sessions.values()]
      .map(s => ({
        id: s.id,
        ip: s.ip,
        name: s.name,
        kind: s.kind,
        connectedAt: s.connectedAt,
        lastSeenAt: s.lastSeenAt,
        active: (s.liveCount || 0) > 0 || (now - s.lastSeenAt < 30_000),
      }))
      .sort((a, b) => Number(b.active) - Number(a.active) || b.lastSeenAt - a.lastSeenAt);
  }

  function revokeDevice(id) {
    for (const [tok, sess] of sessions.entries()) {
      if (sess.id === id) {
        sessions.delete(tok);
        if (audit) audit.log('device disconnected', `${sess.ip} (${sess.name})`);
        return sess;
      }
    }
    return null;
  }

  function clearAllSessions() {
    sessions.clear();
  }

  return {
    COOKIE_NAME,
    generatePin,
    timingSafeCompare,
    isLockedOut,
    hasValidSession,
    trackLiveClient,
    unlock,
    listDevices,
    revokeDevice,
    clearAllSessions,
  };
}

module.exports = { COOKIE_NAME, generatePin, timingSafeCompare, parseDeviceInfo, createAuthManager };
