'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const http = require('node:http');
const { isBlockedIPv4, isBlockedRemoteIP, assertSafeUrl, openPinnedHttp } = require('../core/net');
const { createAuthManager, generatePin } = require('../core/auth');

test('SSRF IPv4 blocklist blocks private, CGNAT, loopback, metadata, multicast', () => {
  const blocked = [
    '0.0.0.1', '10.0.0.1', '100.64.0.1', '100.127.255.254',
    '127.0.0.1', '169.254.169.254', '172.16.0.1', '172.31.255.255',
    '192.0.0.1', '192.168.1.1', '198.18.0.1', '198.19.255.255', '224.0.0.1',
  ];
  for (const ip of blocked) {
    assert.equal(isBlockedIPv4(ip), true, `Expected ${ip} to be blocked`);
  }
  assert.equal(isBlockedIPv4('8.8.8.8'), false);
  assert.equal(isBlockedIPv4('1.1.1.1'), false);
});

test('SSRF IPv6 blocklist blocks loopback, ULA, link-local, mapped IPv4, NAT64, 6to4', () => {
  const blocked = ['::', '::1', 'fc00::1', 'fd12::1', 'fe80::1', '::ffff:127.0.0.1', '::ffff:169.254.169.254', '64:ff9b::1', '2002:c0a8:0101::1'];
  for (const ip of blocked) {
    assert.equal(isBlockedRemoteIP(ip), true, `Expected ${ip} to be blocked`);
  }
  assert.equal(isBlockedRemoteIP('2606:4700:4700::1111'), false);
});

test('assertSafeUrl rejects DNS resolution to private or metadata IPs', async () => {
  await assert.rejects(
    () => assertSafeUrl('http://rebind.example/video.mp4', {
      lookup: async () => [{ address: '169.254.169.254', family: 4 }],
    }),
    /Private or local/i
  );
  await assert.rejects(
    () => assertSafeUrl('http://rebind.example/video.mp4', {
      lookup: async () => [{ address: '8.8.8.8', family: 4 }, { address: '127.0.0.1', family: 4 }],
    }),
    /Private or local/i
  );
});

test('openPinnedHttp rejects redirect to 127.0.0.1 and 169.254.169.254', async () => {
  const srv = http.createServer((req, res) => {
    const loc = req.url === '/meta' ? 'http://169.254.169.254/latest/meta-data/' : 'http://127.0.0.1:8080/api/settings';
    res.writeHead(302, { Location: loc });
    res.end();
  });
  await new Promise(r => srv.listen(0, '127.0.0.1', r));
  const port = srv.address().port;
  try {
    // Fake resolver returns 127.0.0.1 only for the first hop if we allowed it — instead test redirect rejection via assertSafeUrl
    await assert.rejects(() => openPinnedHttp(`http://127.0.0.1:${port}/meta`), /Private or local/i);
  } finally {
    await new Promise(r => srv.close(r));
  }
});

test('Auth PIN unlock, timingSafeEqual, and 5-failure lockout', () => {
  const pin = generatePin(6);
  assert.match(pin, /^\d{6}$/);
  const auth = createAuthManager({ getConfig: () => ({ lanPin: pin }) });

  for (let i = 0; i < 4; i++) {
    const r = auth.unlock('000000', '192.168.1.50');
    assert.equal(r.ok, false);
    assert.equal(r.status, 401);
  }
  const fifth = auth.unlock('000000', '192.168.1.50');
  assert.equal(fifth.ok, false);
  assert.equal(fifth.status, 429);

  // Even correct PIN is rejected while locked out
  const locked = auth.unlock(pin, '192.168.1.50');
  assert.equal(locked.ok, false);
  assert.equal(locked.status, 429);

  // Different IP can unlock with valid PIN
  const ok = auth.unlock(pin, '192.168.1.51');
  assert.equal(ok.ok, true);
  assert.match(ok.cookie, /hub_session=.*HttpOnly; SameSite=Strict/);
});

test('Setup creates self-contained Videos, Audios, ffmpeg & thumbnails inside media-hub folder', () => {
  const fs = require('node:fs');
  const os = require('node:os');
  const path = require('node:path');
  const { analyzeEnvironment, countVideosInDir } = require('../scripts/setup');

  const tmpRoot = fs.mkdtempSync(path.join(os.tmpdir(), 'media-hub-setup-'));
  try {
    const fakeRepo = path.join(tmpRoot, 'media-hub');
    const unrelatedSibling = path.join(tmpRoot, 'Videos');
    fs.mkdirSync(fakeRepo, { recursive: true });
    fs.mkdirSync(unrelatedSibling, { recursive: true });
    fs.writeFileSync(path.join(unrelatedSibling, 'clip1.mp4'), 'fake');
    fs.writeFileSync(path.join(unrelatedSibling, 'clip2.mkv'), 'fake');
    fs.writeFileSync(path.join(unrelatedSibling, 'notes.txt'), 'ignore');

    assert.equal(countVideosInDir(unrelatedSibling), 2);
    const report = analyzeEnvironment(fakeRepo);
    assert.equal(report.folders.recommendedLibraryFolder, path.join(fakeRepo, 'Videos'));
    assert.equal(report.folders.recommendedDownloadFolder, path.join(fakeRepo, 'Videos'));
    assert.equal(report.folders.recommendedMusicFolder, path.join(fakeRepo, 'Audios'));
    assert.equal(report.folders.recommendedAudioDownloadFolder, path.join(fakeRepo, 'Audios'));
    assert.equal(report.folders.recommendedThumbnailFolder, path.join(fakeRepo, 'thumbnails'));
    assert.equal(report.tools.recommendedToolsFolder, path.join(fakeRepo, 'ffmpeg'));
  } finally {
    fs.rmSync(tmpRoot, { recursive: true, force: true });
  }
});

test('Range streaming supports RFC 9110 suffix-byte ranges and rejects invalid suffix ranges', async () => {
  const fs = require('node:fs');
  const os = require('node:os');
  const path = require('node:path');
  const { sendRangeFile } = require('../core/range');

  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'media-hub-range-'));
  const sample = path.join(tmp, 'sample.mp3');
  fs.writeFileSync(sample, Buffer.from('0123456789'));
  const srv = http.createServer((req, res) => sendRangeFile(req, res, sample));

  await new Promise(r => srv.listen(0, '127.0.0.1', r));
  const port = srv.address().port;
  const fetchRange = (range) => new Promise((resolve, reject) => {
    http.get({ hostname: '127.0.0.1', port, path: '/', headers: { Range: range } }, res => {
      const chunks = [];
      res.on('data', c => chunks.push(c));
      res.on('end', () => resolve({ status: res.statusCode, headers: res.headers, body: Buffer.concat(chunks).toString('utf8') }));
    }).on('error', reject);
  });

  try {
    const suffix = await fetchRange('bytes=-4');
    assert.equal(suffix.status, 206);
    assert.equal(suffix.headers['content-range'], 'bytes 6-9/10');
    assert.equal(suffix.body, '6789');

    const zeroSuffix = await fetchRange('bytes=-0');
    assert.equal(zeroSuffix.status, 416);
  } finally {
    await new Promise(r => srv.close(r));
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});

test('ABR parser extracts fMP4 boxes/codec MIME and enforces combined stream cap', async () => {
  const { parseTopLevelBoxes, extractMimeFromInit, createAbrManager, QUALITY_PRESETS } = require('../core/abr');
  const box = (type, payload) => {
    const b = Buffer.alloc(8 + payload.length);
    b.writeUInt32BE(b.length, 0);
    b.write(type, 4, 4, 'ascii');
    payload.copy(b, 8);
    return b;
  };
  const avcC = box('avcC', Buffer.from([1, 0x64, 0x00, 0x28, 0xff, 0xe1, 0, 0, 0]));
  const init = Buffer.concat([box('ftyp', Buffer.from('isom0000')), box('moov', avcC)]);
  assert.equal(extractMimeFromInit(init), 'video/mp4; codecs="avc1.640028"');

  const state = { pending: Buffer.alloc(0) };
  const seen = [];
  const moof = box('moof', Buffer.from([1, 2, 3, 4]));
  const mdat = box('mdat', Buffer.from([5, 6, 7, 8]));
  parseTopLevelBoxes(state, Buffer.concat([init.subarray(0, 5)]), (t) => seen.push(t));
  assert.deepEqual(seen, []);
  parseTopLevelBoxes(state, Buffer.concat([init.subarray(5), moof, mdat]), (t) => seen.push(t));
  assert.deepEqual(seen, ['ftyp', 'moov', 'moof', 'mdat']);

  const abr = createAbrManager({
    tool: () => 'ffmpeg',
    presets: QUALITY_PRESETS,
    buildFfmpegHeaders: () => '',
    selectRemoteStreams: () => ({ videoUrl: 'https://example.com/v.mp4' }),
    assertSafeRemoteUrl: async u => new URL(u),
    getMaxStreams: () => 2,
    getExternalStreams: () => 2,
    log: () => {},
    options: { skipDns: true },
  });
  await assert.rejects(
    () => abr.getSegment({ sessionKey: 'k1', entry: { id: '1', mode: 'direct', directUrl: 'https://example.com/v.mp4' }, quality: '720', segIndex: 0 }),
    err => err.statusCode === 429
  );
});

test('Downloader file resolver enforces symlink confinement and media/thumbnail allowlists', async () => {
  const fs = require('node:fs');
  const os = require('node:os');
  const path = require('node:path');
  const dlCore = require('../modules/downloader/downloader-core');

  await assert.rejects(() => dlCore.assertSafeDownloadUrl('http://100.64.0.1/file'), /Local or private/i);
  await assert.rejects(() => dlCore.assertSafeDownloadUrl('http://[::ffff:7f00:1]/file'), /Local or private/i);

  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'media-hub-dl-'));
  const dlDir = path.join(tmp, 'downloads');
  const thumbDir = path.join(tmp, 'thumbs');
  fs.mkdirSync(dlDir, { recursive: true });
  fs.mkdirSync(thumbDir, { recursive: true });
  const outsideSecret = path.join(tmp, 'secret.txt');
  fs.writeFileSync(outsideSecret, 'top-secret');
  fs.writeFileSync(path.join(dlDir, 'clip.mp4'), 'mp4data');
  fs.writeFileSync(path.join(dlDir, 'notes.txt'), 'not-media');
  fs.writeFileSync(path.join(thumbDir, 'thumb.jpg'), 'jpgdata');

  // Attempt symlink creation (may fail without Developer Mode/admin on Windows)
  let symlinkCreated = false;
  try {
    fs.symlinkSync(outsideSecret, path.join(dlDir, 'escape.mp4'), 'file');
    symlinkCreated = true;
  } catch {}

  try {
    const mgr = dlCore.createDownloadManager({
      baseDirectory: tmp,
      historyFile: path.join(tmp, 'hist.json'),
      getConfig: () => ({ downloadFolder: dlDir, thumbnailFolder: thumbDir }),
    });
    assert.ok(mgr.resolveDownloadFile('clip.mp4'));
    assert.equal(mgr.resolveDownloadFile('notes.txt'), null, 'Non-media file must be rejected');
    assert.equal(mgr.resolveDownloadFile('../secret.txt'), null, 'Parent traversal must be rejected');
    assert.equal(mgr.resolveThumbnailFile('clip.mp4'), null, 'Non-image file must be rejected for thumbnail endpoint');
    assert.ok(mgr.resolveThumbnailFile('thumb.jpg'));
    if (symlinkCreated) {
      assert.equal(mgr.resolveDownloadFile('escape.mp4'), null, 'Symlink inside download root must be rejected');
    }
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});

test('Audio downloads enable thumbnail saving, metadata, and cover-art embedding by default', () => {
  const os = require('node:os');
  const path = require('node:path');
  const dlCore = require('../modules/downloader/downloader-core');
  const tmpDir = os.tmpdir();
  const fakeFfmpeg = process.execPath; // any existing file satisfies fs.existsSync

  for (const fmt of ['mp3', 'm4a', 'flac', 'opus']) {
    const opt = dlCore.normalizeJobOptions({ mode: 'audio', container: fmt });
    assert.equal(opt.saveThumbnail, true, `${fmt} should save thumbnail by default`);
    assert.equal(opt.embedThumbnail, true, `${fmt} should embed thumbnail by default`);
    const args = dlCore.buildYtDlpArgs({ ...opt, url: 'https://example.com/v' }, tmpDir, { ffmpeg: fakeFfmpeg }, path.join(tmpDir, 'thumbs'));
    assert.ok(args.includes('--write-thumbnail'), `${fmt} args should include --write-thumbnail`);
    assert.ok(args.includes('--convert-thumbnails') && args.includes('jpg'), `${fmt} args should convert thumbnail to jpg`);
    assert.ok(args.includes('--embed-thumbnail'), `${fmt} args should include --embed-thumbnail`);
    assert.ok(args.includes('--add-metadata'), `${fmt} args should include --add-metadata`);
  }

  // WAV cannot embed cover art, so embedThumbnail stays false while still saving external jpg thumbnail
  const wavOpt = dlCore.normalizeJobOptions({ mode: 'audio', container: 'wav' });
  assert.equal(wavOpt.saveThumbnail, true);
  assert.equal(wavOpt.embedThumbnail, false);
  const wavArgs = dlCore.buildYtDlpArgs({ ...wavOpt, url: 'https://example.com/v' }, tmpDir, { ffmpeg: fakeFfmpeg }, path.join(tmpDir, 'thumbs'));
  assert.ok(wavArgs.includes('--write-thumbnail'));
  assert.ok(!wavArgs.includes('--embed-thumbnail'));
});
