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
  } finally {
    await app.close();
  }
});
