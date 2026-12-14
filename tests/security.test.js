'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const http = require('node:http');
const path = require('node:path');
const { createApp } = require('../server');

function req(port, method, reqPath, headers = {}, body = null) {
  return new Promise((resolve, reject) => {
    const r = http.request({ hostname: '127.0.0.1', port, method, path: reqPath, headers }, res => {
      const chunks = [];
      res.on('data', c => chunks.push(c));
      res.on('end', () => resolve({ status: res.statusCode, headers: res.headers, text: Buffer.concat(chunks).toString('utf8') }));
    });
    r.on('error', reject);
    if (body) r.write(body);
    r.end();
  });
}

test('CSRF regression: cross-site POST /api/settings with text/plain is rejected (403/415)', async () => {
  const app = createApp({ baseDir: path.resolve(__dirname, '..'), noSaveConfig: true });
  await new Promise(r => app.server.listen(0, '127.0.0.1', r));
  const port = app.server.address().port;
  try {
    const res = await req(port, 'POST', '/api/settings', {
      'Origin': 'https://evil.example',
      'Sec-Fetch-Site': 'cross-site',
      'Content-Type': 'text/plain',
    }, JSON.stringify({ downloadFolder: 'C:\\Windows' }));
    assert.ok(res.status === 403 || res.status === 415, `Expected 403/415, got ${res.status}`);

    // Also verify CSP header is present
    assert.ok(res.headers['content-security-policy'], 'CSP header must be present');
    assert.match(res.headers['content-security-policy'], /script-src 'self'/);
    assert.match(res.headers['content-security-policy'], /frame-ancestors 'none'/);

    // Missing application/json Content-Type on same-origin POST must return 415
    const badCt = await req(port, 'POST', '/api/settings', {
      'Origin': `http://127.0.0.1:${port}`,
      'Content-Type': 'text/plain',
    }, '{}');
    assert.equal(badCt.status, 415);
  } finally {
    await app.close();
  }
});

test('Public mode disables downloader, library, settings, audit and enforces publicToken on bridge', async () => {
  const app = createApp({
    baseDir: path.resolve(__dirname, '..'),
    noSaveConfig: true,
    config: { mode: 'public', publicToken: 'secret-pub-token-123' },
  });
  await new Promise(r => app.server.listen(0, '127.0.0.1', r));
  const port = app.server.address().port;
  try {
    assert.equal((await req(port, 'GET', '/api/dl/jobs')).status, 403);
    assert.equal((await req(port, 'GET', '/api/lib/videos')).status, 403);
    assert.equal((await req(port, 'GET', '/api/audit')).status, 403);
    assert.equal((await req(port, 'POST', '/api/settings', { 'Content-Type': 'application/json' }, '{}')).status, 403);

    // Bridge resolve without token -> 401
    const noTok = await req(port, 'POST', '/api/bridge/resolve', { 'Content-Type': 'application/json' }, JSON.stringify({ url: 'https://example.com/a.mp4' }));
    assert.equal(noTok.status, 401);

    // Public mode blocks /api/events and /api/lan/devices and sanitizes /api/status
    assert.equal((await req(port, 'GET', '/api/events')).status, 403);
    assert.equal((await req(port, 'GET', '/api/lan/devices')).status, 403);
    const pubStatus = await req(port, 'GET', '/api/status');
    assert.equal(pubStatus.status, 200);
    const pubData = JSON.parse(pubStatus.text);
    assert.equal(pubData.isLocalHost, false);
    assert.equal(pubData.lanAccess, false);
    assert.deepEqual(pubData.lanUrls, []);
    assert.deepEqual(pubData.lanDevices, []);

    // Valid public token passes access check (fails validation later, not 401/403)
    const withTok = await req(port, 'POST', '/api/bridge/resolve', {
      'Content-Type': 'application/json',
      'Authorization': 'Bearer secret-pub-token-123',
    }, JSON.stringify({ url: 'http://127.0.0.1/blocked' }));
    assert.notEqual(withTok.status, 401);
    assert.notEqual(withTok.status, 403);

    // Empty PUBLIC_TOKEN in public mode must fail closed with 403
    const appNoTok = createApp({
      baseDir: path.resolve(__dirname, '..'),
      noSaveConfig: true,
      config: { mode: 'public', publicToken: '' },
    });
    await new Promise(r => appNoTok.server.listen(0, '127.0.0.1', r));
    try {
      const closedRes = await req(appNoTok.server.address().port, 'POST', '/api/bridge/resolve', { 'Content-Type': 'application/json' }, JSON.stringify({ url: 'https://example.com/a.mp4' }));
      assert.equal(closedRes.status, 403);
    } finally {
      await appNoTok.close();
    }
  } finally {
    await app.close();
  }
});

test('Reverse-proxy forwarded headers over loopback do not grant localhost admin access', async () => {
  const app = createApp({ baseDir: path.resolve(__dirname, '..'), noSaveConfig: true, config: { lanAccess: false } });
  await new Promise(r => app.server.listen(0, '127.0.0.1', r));
  const port = app.server.address().port;
  try {
    const auditRes = await req(port, 'GET', '/api/audit', { 'X-Forwarded-For': '203.0.113.5' });
    assert.equal(auditRes.status, 403);

    const settingsRes = await req(port, 'POST', '/api/settings', {
      'X-Forwarded-For': '203.0.113.5',
      'Content-Type': 'application/json',
    }, '{}');
    assert.equal(settingsRes.status, 403);

    // Without proxy headers the same loopback peer is still localhost admin
    const localRes = await req(port, 'GET', '/api/audit');
    assert.equal(localRes.status, 200);
  } finally {
    await app.close();
  }
});

test('Hardened security headers, /healthz, and static path traversal rejection', async () => {
  const app = createApp({ baseDir: path.resolve(__dirname, '..'), noSaveConfig: true });
  await new Promise(r => app.server.listen(0, '127.0.0.1', r));
  const port = app.server.address().port;
  try {
    const hz = await req(port, 'GET', '/healthz');
    assert.equal(hz.status, 200);
    assert.deepEqual(JSON.parse(hz.text), { ok: true });
    assert.match(hz.headers['content-security-policy'], /object-src 'none'/);
    assert.match(hz.headers['content-security-policy'], /base-uri 'self'/);
    assert.match(hz.headers['content-security-policy'], /worker-src 'self'/);
    assert.equal(hz.headers['x-content-type-options'], 'nosniff');
    assert.equal(hz.headers['x-frame-options'], 'DENY');
    assert.equal(hz.headers['cross-origin-opener-policy'], 'same-origin');
    assert.equal(hz.headers['cross-origin-resource-policy'], 'same-origin');
    assert.ok(hz.headers['permissions-policy']);

    // Path traversal attempts must never leak files outside public/
    const t1 = await req(port, 'GET', '/../server.js');
    const t2 = await req(port, 'GET', '/%2e%2e/config.example.json');
    const t3 = await req(port, 'GET', '/%2e%2e%2fpackage.json');
    assert.equal(t1.status, 404);
    assert.equal(t2.status, 404);
    assert.equal(t3.status, 404);
  } finally {
    await app.close();
  }
});

test('One-time disposable PIN rotates on unlock, burns old PIN, and tracks/revokes LAN devices', async () => {
  const app = createApp({
    baseDir: path.resolve(__dirname, '..'),
    noSaveConfig: true,
    config: { lanAccess: true, lanPin: '246810' },
  });
  await new Promise(r => app.server.listen(0, '127.0.0.1', r));
  const port = app.server.address().port;
  try {
    // 1. Unlock with initial PIN succeeds and rotates PIN immediately
    const u1 = await req(port, 'GET', '/auth', {
      'X-HUB-PIN': '246810',
      'User-Agent': 'Mozilla/5.0 (Linux; Android 14; Pixel 8) Chrome/125.0.0.0 Mobile Safari/537.36',
    });
    assert.equal(u1.status, 200);
    assert.ok(u1.headers['set-cookie']?.some(c => c.includes('hub_session=') && c.includes('HttpOnly') && c.includes('SameSite=Strict')));

    const rotatedPin = app.getConfig().lanPin;
    assert.notEqual(rotatedPin, '246810', 'Disposable PIN must rotate after unlock');
    assert.equal(rotatedPin.length, 6);

    // 2. Old PIN is burned and rejected
    const reuse = await req(port, 'GET', '/auth', { 'X-HUB-PIN': '246810' });
    assert.equal(reuse.status, 401);

    // 3. Connected device appears in /api/lan/devices and can be revoked
    const listRes = await req(port, 'GET', '/api/lan/devices');
    assert.equal(listRes.status, 200);
    const { devices } = JSON.parse(listRes.text);
    assert.equal(devices.length, 1);
    assert.match(devices[0].name, /Pixel 8/);

    const kick = await req(port, 'DELETE', `/api/lan/devices/${devices[0].id}`, { 'Content-Type': 'application/json' }, '{}');
    assert.equal(kick.status, 200);
    assert.equal(JSON.parse(kick.text).devices.length, 0);
  } finally {
    await app.close();
  }
});
