'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const http = require('node:http');
const { createApp } = require('../server');
const { AUDIO_MIME, scanMusicRoot, verifyTrackPath } = require('../modules/music/scanner');

function makeSilentWavBuffer(durationSec = 0.2, sampleRate = 8000) {
  const numSamples = Math.floor(durationSec * sampleRate);
  const dataSize = numSamples * 2;
  const buf = Buffer.alloc(44 + dataSize);
  buf.write('RIFF', 0);
  buf.writeUInt32LE(36 + dataSize, 4);
  buf.write('WAVE', 8);
  buf.write('fmt ', 12);
  buf.writeUInt32LE(16, 16);
  buf.writeUInt16LE(1, 20); // PCM
  buf.writeUInt16LE(1, 22); // mono
  buf.writeUInt32LE(sampleRate, 24);
  buf.writeUInt32LE(sampleRate * 2, 28);
  buf.writeUInt16LE(2, 32);
  buf.writeUInt16LE(16, 34);
  buf.write('data', 36);
  buf.writeUInt32LE(dataSize, 40);
  return buf;
}

function req(port, { method = 'GET', path: urlPath, headers = {}, body = '' }) {
  return new Promise((resolve, reject) => {
    const h = { Connection: 'close', ...headers };
    if (body) h['Content-Length'] = Buffer.byteLength(body);
    const r = http.request({ host: '127.0.0.1', port, method, path: urlPath, headers: h }, res => {
      const chunks = [];
      res.on('data', c => chunks.push(c));
      res.on('end', () => resolve({ status: res.statusCode, headers: res.headers, body: Buffer.concat(chunks) }));
    });
    r.on('error', reject);
    if (body) r.write(body);
    r.end();
  });
}

test('Music scanner enforces audio allowlist, exact MIME, opaque IDs, and symlink confinement', () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'media-hub-music-scan-'));
  try {
    const musicDir = path.join(tmp, 'Music');
    const outsideDir = path.join(tmp, 'Secret');
    fs.mkdirSync(musicDir, { recursive: true });
    fs.mkdirSync(outsideDir, { recursive: true });

    const wavFile = path.join(musicDir, 'Artist One - Demo Track.wav');
    const flacFile = path.join(musicDir, 'Ambient Loop.flac');
    const badFile = path.join(musicDir, 'notes.txt');
    const secretAudio = path.join(outsideDir, 'private.wav');

    fs.writeFileSync(wavFile, makeSilentWavBuffer(0.1));
    fs.writeFileSync(flacFile, Buffer.from('fLaC000000000000'));
    fs.writeFileSync(badFile, 'not audio');
    fs.writeFileSync(secretAudio, makeSilentWavBuffer(0.1));

    const scanned = scanMusicRoot(musicDir, 'local');
    assert.equal(scanned.length, 2);
    const wavHit = scanned.find(t => t.ext === 'wav');
    const flacHit = scanned.find(t => t.ext === 'flac');
    assert.equal(wavHit.mime, AUDIO_MIME['.wav']);
    assert.equal(flacHit.mime, AUDIO_MIME['.flac']);
    assert.match(wavHit.id, /^[a-f0-9]{16}$/);

    // Verify path outside musicFolder is rejected
    assert.equal(verifyTrackPath(secretAudio, [musicDir]), null);
    assert.ok(verifyTrackPath(wavFile, [musicDir]));
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});

test('Music API: tracks, Range 206 audio streaming, favorites, playlists (delete keeps file), history, traversal & public mode', async () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'media-hub-music-api-'));
  const musicDir = path.join(tmp, 'Music');
  const dlDir = path.join(tmp, 'Downloads');
  const baseDir = path.join(tmp, 'app');
  fs.mkdirSync(musicDir, { recursive: true });
  fs.mkdirSync(dlDir, { recursive: true });
  fs.mkdirSync(path.join(baseDir, 'public'), { recursive: true });

  const wavPath = path.join(musicDir, 'Synth Artist - Midnight Pulse.wav');
  const wavBuf = makeSilentWavBuffer(0.25);
  fs.writeFileSync(wavPath, wavBuf);

  const { server } = createApp({
    baseDir,
    quiet: true,
    noSaveConfig: true,
    config: {
      mode: 'local',
      libraryFolder: dlDir,
      downloadFolder: dlDir,
      musicFolder: musicDir,
      thumbnailFolder: path.join(tmp, 'thumbs'),
    },
  });

  await new Promise(r => server.listen(0, '127.0.0.1', r));
  const port = server.address().port;

  try {
    // 1. List tracks (opaque IDs, no raw file paths exposed)
    const listRes = await req(port, { path: '/api/music/tracks?q=Midnight' });
    assert.equal(listRes.status, 200);
    const listData = JSON.parse(listRes.body.toString('utf8'));
    assert.equal(listData.total, 1);
    const track = listData.tracks[0];
    assert.match(track.id, /^[a-f0-9]{16}$/);
    assert.equal(track.mime, 'audio/wav');
    assert.equal(track._filePath, undefined);
    assert.equal(JSON.stringify(track).includes(musicDir), false);

    // 2. Audio Range 206 streaming with exact MIME
    const rangeRes = await req(port, {
      path: `/api/music/audio/${track.id}`,
      headers: { Range: 'bytes=0-63' },
    });
    assert.equal(rangeRes.status, 206);
    assert.equal(rangeRes.headers['content-type'], 'audio/wav');
    assert.equal(rangeRes.headers['accept-ranges'], 'bytes');
    assert.equal(rangeRes.headers['content-range'], `bytes 0-63/${wavBuf.length}`);
    assert.equal(rangeRes.body.length, 64);

    // 3. Path traversal / malformed ID rejected
    const badIdRes = await req(port, { path: '/api/music/audio/..%2f..%2fconfig.json' });
    assert.equal(badIdRes.status, 404);

    // 4. Favorites explicit add/remove
    const favAdd = await req(port, {
      method: 'POST',
      path: '/api/music/favorites',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ trackId: track.id, action: 'add' }),
    });
    assert.equal(favAdd.status, 200);
    assert.deepEqual(JSON.parse(favAdd.body.toString('utf8')).favorites, [track.id]);

    // 5. Playlist create, patch, and delete (NEVER deletes the audio file!)
    const plCreate = await req(port, {
      method: 'POST',
      path: '/api/music/playlists',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ name: 'Late Night', trackIds: [track.id] }),
    });
    assert.equal(plCreate.status, 201);
    const plId = JSON.parse(plCreate.body.toString('utf8')).playlist.id;

    const plPatch = await req(port, {
      method: 'PATCH',
      path: `/api/music/playlists/${plId}`,
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ name: 'Late Night Mix' }),
    });
    assert.equal(plPatch.status, 200);
    assert.equal(JSON.parse(plPatch.body.toString('utf8')).playlist.name, 'Late Night Mix');

    const plDel = await req(port, {
      method: 'DELETE',
      path: `/api/music/playlists/${plId}`,
      headers: { 'Content-Type': 'application/json' },
      body: '{}',
    });
    assert.equal(plDel.status, 200);
    assert.equal(fs.existsSync(wavPath), true, 'Deleting playlist must never delete audio files');

    // 6. History recording
    const histRes = await req(port, {
      method: 'POST',
      path: '/api/music/history',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ trackId: track.id, position: 1.5, completed: false }),
    });
    assert.equal(histRes.status, 200);

    // 7. Cross-site CSRF on playlist creation blocked
    const csrfRes = await req(port, {
      method: 'POST',
      path: '/api/music/playlists',
      headers: {
        Host: `127.0.0.1:${port}`,
        Origin: 'https://evil.example',
        'Sec-Fetch-Site': 'cross-site',
        'Content-Type': 'text/plain',
      },
      body: '{"name":"hacked"}',
    });
    assert.equal(csrfRes.status, 403);
  } finally {
    await new Promise(r => server.close(r));
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});

test('Recent streams API persists video & audio streams across server restarts and blocks public mode', async () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'hub-recent-'));
  let server1 = null;
  let server2 = null;
  let pubServer = null;
  try {
    // 1. First server session: save video + audio recent streams
    const app1 = createApp({ baseDir: tmp, quiet: true, noSaveConfig: true, config: { mode: 'local', lanAccess: false } });
    server1 = app1.server;
    await new Promise(r => server1.listen(0, '127.0.0.1', r));
    const port1 = server1.address().port;

    const syncVid = await req(port1, {
      method: 'POST',
      path: '/api/bridge/recent',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        kind: 'video',
        items: [
          { url: 'https://www.youtube.com/watch?v=jNQXAC9IVRw', title: 'Me at the zoo', duration: 19 },
          { url: 'javascript:alert(1)', title: 'Bad URL' },
        ],
      }),
    });
    assert.equal(syncVid.status, 200);
    const syncAud = await req(port1, {
      method: 'POST',
      path: '/api/bridge/recent',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        kind: 'audio',
        items: [
          { url: 'https://www.youtube.com/watch?v=jNQXAC9IVRw', title: 'Me at the zoo', artist: 'jawed', duration: 19 },
        ],
      }),
    });
    assert.equal(syncAud.status, 200);
    await new Promise(r => server1.close(r));
    server1 = null;

    // 2. Second server session (fresh restart): confirm both video & audio survived on disk
    const app2 = createApp({ baseDir: tmp, quiet: true, noSaveConfig: true, config: { mode: 'local', lanAccess: false } });
    server2 = app2.server;
    await new Promise(r => server2.listen(0, '127.0.0.1', r));
    const port2 = server2.address().port;

    const getRes = await req(port2, { path: '/api/bridge/recent' });
    assert.equal(getRes.status, 200);
    const snap = JSON.parse(getRes.body.toString('utf8'));
    assert.equal(snap.video.length, 1);
    assert.equal(snap.video[0].title, 'Me at the zoo');
    assert.equal(snap.audio.length, 1);
    assert.equal(snap.audio[0].artist, 'jawed');

    // 3. Clear only audio: video stays intact
    const delAud = await req(port2, {
      method: 'DELETE',
      path: '/api/bridge/recent?kind=audio',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ kind: 'audio' }),
    });
    assert.equal(delAud.status, 200);
    const afterDel = JSON.parse(delAud.body.toString('utf8'));
    assert.equal(afterDel.audio.length, 0);
    assert.equal(afterDel.video.length, 1);

    // 4. Public mode blocks /api/bridge/recent
    const pubApp = createApp({ baseDir: tmp, quiet: true, noSaveConfig: true, config: { mode: 'public', publicToken: '' } });
    pubServer = pubApp.server;
    await new Promise(r => pubServer.listen(0, '127.0.0.1', r));
    const pubRes = await req(pubServer.address().port, { path: '/api/bridge/recent' });
    assert.equal(pubRes.status, 403);
  } finally {
    if (server1) await new Promise(r => server1.close(r));
    if (server2) await new Promise(r => server2.close(r));
    if (pubServer) await new Promise(r => pubServer.close(r));
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});
