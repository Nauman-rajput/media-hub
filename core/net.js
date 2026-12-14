'use strict';

const dns = require('node:dns');
const net = require('node:net');
const os = require('node:os');
const http = require('node:http');
const https = require('node:https');

function normalizeIP(ip) {
  return String(ip || '').trim().toLowerCase().replace(/^\[|\]$/g, '').replace(/%.*$/, '');
}

function isLoopback(ip) {
  const n = normalizeIP(ip);
  return n === '127.0.0.1' || n === '::1' || n === '::ffff:127.0.0.1' || n.startsWith('127.');
}

function isPrivateIPv4(ip) {
  const parts = String(ip || '').split('.').map(Number);
  if (parts.length !== 4 || parts.some(n => !Number.isInteger(n) || n < 0 || n > 255)) return false;
  const [a, b] = parts;
  if (a === 10) return true;
  if (a === 172 && b >= 16 && b <= 31) return true;
  if (a === 192 && b === 168) return true;
  return false;
}

function isBlockedIPv4(ip) {
  const parts = String(ip || '').split('.').map(Number);
  if (parts.length !== 4 || parts.some(n => !Number.isInteger(n) || n < 0 || n > 255)) return true;
  const [a, b, c] = parts;
  if (a === 0) return true;                          // 0.0.0.0/8
  if (a === 10) return true;                         // 10.0.0.0/8
  if (a === 100 && b >= 64 && b <= 127) return true; // 100.64.0.0/10 (CGNAT)
  if (a === 127) return true;                        // 127.0.0.0/8
  if (a === 169 && b === 254) return true;           // 169.254.0.0/16 (link-local / metadata)
  if (a === 172 && b >= 16 && b <= 31) return true;  // 172.16.0.0/12
  if (a === 192 && b === 0 && c === 0) return true;  // 192.0.0.0/24
  if (a === 192 && b === 168) return true;           // 192.168.0.0/16
  if (a === 198 && (b === 18 || b === 19)) return true; // 198.18.0.0/15
  if (a >= 224) return true;                         // 224.0.0.0/4+ multicast & reserved
  return false;
}

function isBlockedRemoteIP(ip) {
  const n = normalizeIP(ip);
  if (!n) return true;
  if (net.isIP(n) === 4) return isBlockedIPv4(n);
  if (net.isIP(n) !== 6) return true;
  if (n === '::' || n === '::1') return true;
  if (n.startsWith('::ffff:')) {
    const v4 = n.slice(7);
    if (net.isIP(v4) === 4) return isBlockedIPv4(v4);
    // Hex-encoded IPv4-mapped IPv6 e.g. ::ffff:7f00:1
    const hexParts = v4.split(':');
    if (hexParts.length === 2) {
      const hi = parseInt(hexParts[0], 16);
      const lo = parseInt(hexParts[1], 16);
      if (!Number.isNaN(hi) && !Number.isNaN(lo)) {
        const dec = `${(hi >> 8) & 255}.${hi & 255}.${(lo >> 8) & 255}.${lo & 255}`;
        return isBlockedIPv4(dec);
      }
    }
    return true;
  }
  if (/^f[cd][0-9a-f]{0,2}:/i.test(n)) return true;  // fc00::/7 (ULA)
  if (/^fe[89ab][0-9a-f]?:/i.test(n)) return true;   // fe80::/10 (link-local)
  if (/^64:ff9b:/i.test(n)) return true;             // 64:ff9b::/96 (NAT64)
  if (/^2002:/i.test(n)) return true;                // 2002::/16 (6to4)
  return false;
}

function isPrivatePeer(ip) {
  const n = normalizeIP(ip);
  if (isLoopback(n)) return true;
  if (n.startsWith('::ffff:')) return isPrivateIPv4(n.slice(7));
  if (net.isIP(n) === 4) return isPrivateIPv4(n);
  return /^f[cd][0-9a-f]{0,2}:/i.test(n) || /^fe[89ab][0-9a-f]?:/i.test(n);
}

function parseHost(hostHeader) {
  const raw = String(hostHeader || '').trim().toLowerCase();
  if (!raw) return '';
  if (raw.startsWith('[')) {
    const end = raw.indexOf(']');
    return end > 0 ? raw.slice(0, end + 1) : raw;
  }
  return raw.split(':')[0];
}

function getLanAddresses() {
  const out = [];
  for (const list of Object.values(os.networkInterfaces())) {
    for (const addr of list || []) {
      if (addr.family === 'IPv4' && !addr.internal) out.push(addr.address);
    }
  }
  return out;
}

/**
 * Resolves hostname ONCE, validates ALL DNS records against SSRF blocklist,
 * and returns { parsed, address, family } so callers can pin the IP.
 */
async function assertSafeUrl(rawUrl, options = {}) {
  let parsed;
  try {
    parsed = new URL(String(rawUrl || '').trim());
  } catch {
    throw new Error('Enter a valid http:// or https:// URL.');
  }
  if (!['http:', 'https:'].includes(parsed.protocol)) {
    throw new Error('Only http:// and https:// URLs are supported.');
  }
  if (parsed.username || parsed.password) {
    throw new Error('URLs with embedded credentials are not supported.');
  }
  const host = normalizeIP(parsed.hostname);
  if (!host || host === 'localhost' || host.endsWith('.localhost')) {
    throw new Error('Private or local network URLs are blocked.');
  }
  if (net.isIP(host)) {
    if (isBlockedRemoteIP(host)) {
      throw new Error('Private or local network URLs are blocked.');
    }
    return { parsed, address: host, family: net.isIP(host) };
  }

  const lookup = options.lookup || ((h, opts) => dns.promises.lookup(h, opts));
  let records;
  try {
    records = await lookup(host, { all: true });
  } catch {
    throw new Error('Could not resolve hostname.');
  }
  if (!Array.isArray(records) || !records.length) {
    throw new Error('Could not resolve hostname.');
  }
  for (const rec of records) {
    if (isBlockedRemoteIP(rec.address)) {
      throw new Error('Private or local network URLs are blocked.');
    }
  }
  return { parsed, address: records[0].address, family: records[0].family || net.isIP(records[0].address) };
}

/**
 * Opens an HTTP(S) connection pinning the validated IP (prevents DNS rebinding)
 * and manually re-validates every redirect hop.
 */
async function openPinnedHttp(rawUrl, options = {}) {
  const maxRedirects = options.maxRedirects ?? 6;
  const timeoutMs = options.timeoutMs ?? 15000;
  let currentUrl = rawUrl;

  for (let hop = 0; hop <= maxRedirects; hop++) {
    const { parsed, address, family } = await assertSafeUrl(currentUrl, options);
    const client = parsed.protocol === 'https:' ? https : http;
    const pinnedLookup = (_h, _opts, cb) => {
      if (typeof _opts === 'function') return _opts(null, address, family);
      if (_opts && _opts.all) return cb(null, [{ address, family }]);
      return cb(null, address, family);
    };

    const result = await new Promise((resolve, reject) => {
      const req = client.request(parsed, {
        method: options.method || 'GET',
        headers: {
          'User-Agent': 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0.0.0 Safari/537.36',
          ...(options.headers || {}),
        },
        lookup: pinnedLookup,
        ...(net.isIP(normalizeIP(parsed.hostname)) ? {} : { servername: parsed.hostname }),
        timeout: timeoutMs,
      }, res => resolve({ req, res, url: parsed.toString(), address }));
      req.on('timeout', () => req.destroy(new Error('Remote server timed out.')));
      req.on('error', reject);
      req.end();
    });

    const status = result.res.statusCode || 0;
    const loc = result.res.headers.location;
    if ([301, 302, 303, 307, 308].includes(status) && loc) {
      result.res.resume();
      if (hop === maxRedirects) throw new Error('Too many redirects.');
      currentUrl = new URL(loc, result.url).toString();
      continue;
    }
    return result;
  }
  throw new Error('Too many redirects.');
}

module.exports = {
  normalizeIP,
  isLoopback,
  isPrivateIPv4,
  isPrivatePeer,
  isBlockedIPv4,
  isBlockedRemoteIP,
  parseHost,
  getLanAddresses,
  assertSafeUrl,
  openPinnedHttp,
};
