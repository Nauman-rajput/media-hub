'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const http = require('node:http');
const path = require('node:path');
const { createApp } = require('../server');

function getJson(port, reqPath) {
  return new Promise((resolve, reject) => {
    http.get({ hostname: '127.0.0.1', port, path: reqPath }, res => {
      const chunks = [];
      res.on('data', c => chunks.push(c));
      res.on('end', () => resolve({ status: res.statusCode, body: JSON.parse(Buffer.concat(chunks).toString('utf8')) }));
    }).on('error', reject);
  });
}

test('Integration: /api/status, /api/tools, /api/lib/videos, /api/dl/jobs, /api/audit all respond cleanly', async () => {
  const app = createApp({ baseDir: path.resolve(__dirname, '..'), noSaveConfig: true });
  await new Promise(r => app.server.listen(0, '127.0.0.1', r));
  const port = app.server.address().port;
  try {
    const st = await getJson(port, '/api/status');
    assert.equal(st.status, 200);
    assert.equal(st.body.mode, 'local');
    assert.equal(typeof st.body.activeStreams, 'number');
    assert.equal(typeof st.body.activeDownloads, 'number');

    const tools = await getJson(port, '/api/tools');
    assert.equal(tools.status, 200);
    assert.ok('ffmpeg' in tools.body && 'ffprobe' in tools.body && 'ytdlp' in tools.body);

    const lib = await getJson(port, '/api/lib/videos');
    assert.equal(lib.status, 200);
    assert.ok(Array.isArray(lib.body));

    const dl = await getJson(port, '/api/dl/jobs');
    assert.equal(dl.status, 200);
    assert.ok(Array.isArray(dl.body.jobs));

    const audit = await getJson(port, '/api/audit');
    assert.equal(audit.status, 200);
    assert.ok(Array.isArray(audit.body));
  } finally {
    await app.close();
  }
});
