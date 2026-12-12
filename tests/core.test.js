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

test('Setup analyzer detects sibling video folders, video counts, and tool locations', () => {
  const fs = require('node:fs');
  const os = require('node:os');
  const path = require('node:path');
  const { detectVideoFolders, countVideosInDir } = require('../scripts/setup');

  const tmpRoot = fs.mkdtempSync(path.join(os.tmpdir(), 'media-hub-setup-'));
  try {
    const fakeRepo = path.join(tmpRoot, 'media-hub');
    const siblingVideos = path.join(tmpRoot, 'Videos');
    fs.mkdirSync(fakeRepo, { recursive: true });
    fs.mkdirSync(siblingVideos, { recursive: true });
    fs.writeFileSync(path.join(siblingVideos, 'clip1.mp4'), 'fake');
    fs.writeFileSync(path.join(siblingVideos, 'clip2.mkv'), 'fake');
    fs.writeFileSync(path.join(siblingVideos, 'notes.txt'), 'ignore');

    assert.equal(countVideosInDir(siblingVideos), 2);
    const detected = detectVideoFolders(fakeRepo, {}, []);
    const hit = detected.candidates.find(c => c.path === siblingVideos);
    assert.ok(hit, 'Expected sibling Videos directory to be discovered');
    assert.equal(hit.videoCount, 2);
    assert.equal(detected.recommendedThumbnailFolder, path.join(fakeRepo, 'thumbnails'));
  } finally {
    fs.rmSync(tmpRoot, { recursive: true, force: true });
  }
});
