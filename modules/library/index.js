'use strict';

const fs = require('node:fs');
const fsp = fs.promises;
const path = require('node:path');
const crypto = require('node:crypto');
const { spawn, execFile } = require('node:child_process');
const { json, readJsonBody, MIME } = require('../../core/http');
const { sendRangeFile } = require('../../core/range');

const VIDEO_EXT_RE = /\.(mp4|m4v|webm|ogv|mov|mkv|avi|wmv|flv|ts|m2ts|mpg|mpeg|3gp)$/i;
const SCAN_TTL_MS = 5000;

/* Small repository interface for JSON stores (swappable with SQLite later) */
function createJsonRepo(filePath, defaultValue) {
  let data = defaultValue;
  try {
    if (fs.existsSync(filePath)) data = JSON.parse(fs.readFileSync(filePath, 'utf8'));
  } catch {}
  let timer = null;
  let dirty = false;
  function writeNow() {
    clearTimeout(timer);
    timer = null;
    if (!dirty) return;
    dirty = false;
    try {
      const tmp = `${filePath}.${process.pid}.${Date.now()}.tmp`;
      fs.writeFileSync(tmp, JSON.stringify(data, null, 2), 'utf8');
      fs.renameSync(tmp, filePath);
    } catch {}
  }
  function persist() {
    dirty = true;
    clearTimeout(timer);
    timer = setTimeout(writeNow, 120);
  }
  return {
    get: () => data,
    set: next => { data = next; persist(); },
    flush: writeNow,
  };
}

function formatSize(bytes) {
  if (!bytes) return '0 B';
  const u = ['B', 'KB', 'MB', 'GB'];
  let i = 0, v = bytes;
  while (v >= 1024 && i < u.length - 1) { v /= 1024; i++; }
  return `${v.toFixed(i >= 2 ? 1 : 0)} ${u[i]}`;
}

function createLibraryModule({ baseDir, getConfig, toolManager, jobLimiter, abr = null }) {
  const historyRepo = createJsonRepo(path.join(baseDir, 'library-history.json'), {});
  const favRepo = createJsonRepo(path.join(baseDir, 'library-favorites.json'), []);
  const idIndex = new Map(); // id -> { fullPath, relPath, source, rootDir, title }
  const infoCache = new Map(); // id -> { duration, width, height, codec }
  const thumbJobs = new Map();
  let lastScanAt = 0;
  let lastScanResult = [];
  let lastRootsKey = '';

  function invalidateScan() {
    lastScanAt = 0;
  }

  function probeFileInfo(id, fullPath) {
    if (infoCache.has(id)) return Promise.resolve(infoCache.get(id));
    const tools = toolManager.getPaths();
    if (!tools.ffprobe) return Promise.resolve({ duration: 0, width: 0, height: 0, codec: '' });
    return new Promise(resolve => {
      execFile(tools.ffprobe, [
        '-v', 'error', '-show_entries', 'format=duration:stream=codec_name,width,height,codec_type',
        '-of', 'json', fullPath,
      ], { timeout: 8000, windowsHide: true }, (err, stdout) => {
        if (err) return resolve({ duration: 0, width: 0, height: 0, codec: '' });
        try {
          const parsed = JSON.parse(stdout || '{}');
          const vStream = (parsed.streams || []).find(s => s.codec_type === 'video') || {};
          const info = {
            duration: Number(parsed.format?.duration) || 0,
            width: Number(vStream.width) || 0,
            height: Number(vStream.height) || 0,
            codec: String(vStream.codec_name || ''),
          };
          infoCache.set(id, info);
          resolve(info);
        } catch {
          resolve({ duration: 0, width: 0, height: 0, codec: '' });
        }
      });
    });
  }

  function getRoots() {
    const cfg = getConfig();
    const libRoot = path.resolve(baseDir, cfg.libraryFolder || '../Videos');
    const dlRoot = path.resolve(baseDir, cfg.downloadFolder || libRoot);
    return { libRoot, dlRoot };
  }

  function getThumbRoot() {
    const cfg = getConfig();
    return path.resolve(baseDir, cfg.thumbnailFolder || './thumbnails');
  }

  function safeRealpathInside(rootDir, candidate) {
    try {
      const realRoot = fs.realpathSync(rootDir);
      const realFile = fs.realpathSync(candidate);
      const rel = path.relative(realRoot, realFile);
      if (!rel || rel.startsWith('..') || path.isAbsolute(rel)) return null;
      return realFile;
    } catch {
      return null;
    }
  }

  async function scanAll(force = false) {
    const cfg = getConfig();
    const { libRoot, dlRoot } = getRoots();
    const rootsKey = `${libRoot}|${dlRoot}|${cfg.includeSubfolders !== false}`;
    if (!force && lastScanAt && rootsKey === lastRootsKey && Date.now() - lastScanAt < SCAN_TTL_MS) {
      return lastScanResult;
    }
    const seenReal = new Set();
    const items = [];
    idIndex.clear();

    async function walkRoot(rootDir, sourceTag) {
      if (!fs.existsSync(rootDir)) return;
      async function walk(dir) {
        let entries;
        try { entries = await fsp.readdir(dir, { withFileTypes: true }); } catch { return; }
        for (const e of entries) {
          if (e.name.startsWith('.')) continue;
          const full = path.join(dir, e.name);
          if (e.isDirectory()) {
            if (cfg.includeSubfolders) await walk(full);
          } else if (e.isFile() && VIDEO_EXT_RE.test(e.name)) {
            const real = safeRealpathInside(rootDir, full);
            if (!real || seenReal.has(real)) continue;
            seenReal.add(real);
            try {
              const st = await fsp.stat(real);
              const rel = path.relative(rootDir, real).replace(/\\/g, '/');
              const id = crypto.createHash('sha1').update(`${sourceTag}:${rel}`).digest('hex').slice(0, 16);
              const title = e.name.replace(/\.[^.]+$/, '');
              idIndex.set(id, { fullPath: real, relPath: rel, source: sourceTag, rootDir, title });
              const hist = historyRepo.get()[id];
              const cachedInfo = infoCache.get(id);
              const knownDur = cachedInfo?.duration || hist?.duration || 0;
              const progress = hist && knownDur ? Math.min(1, hist.time / knownDur) : 0;
              items.push({
                id,
                title,
                filename: e.name,
                ext: path.extname(e.name).slice(1).toUpperCase(),
                size: formatSize(st.size),
                sizeBytes: st.size,
                duration: knownDur,
                width: cachedInfo?.width || 0,
                height: cachedInfo?.height || 0,
                progress,
                favorite: favRepo.get().includes(id),
                source: sourceTag,
                mtimeMs: st.mtimeMs,
                hue: parseInt(id.slice(0, 4), 16) % 360,
                mediaUrl: `/api/lib/media/${id}`,
                streamUrl: `/api/lib/stream/${id}`,
                abrUrl: `/api/lib/abr/${id}/segment`,
                infoUrl: `/api/lib/info/${id}`,
                thumbnailUrl: `/api/lib/thumbnail/${id}`,
              });
            } catch {}
          }
        }
      }
      await walk(rootDir);
    }

    // Scan downloadFolder first so downloads get tagged 'downloaded' when folders overlap or differ
    const sameFolder = path.resolve(libRoot).toLowerCase() === path.resolve(dlRoot).toLowerCase();
    if (sameFolder) {
      await walkRoot(libRoot, 'local');
    } else {
      await walkRoot(dlRoot, 'downloaded');
      await walkRoot(libRoot, 'local');
    }

    items.sort((a, b) => b.mtimeMs - a.mtimeMs);
    lastScanResult = items;
    lastScanAt = Date.now();
    lastRootsKey = rootsKey;
    return items;
  }

  async function ensureThumb(id, rec) {
    const thumbRoot = getThumbRoot();
    await fsp.mkdir(thumbRoot, { recursive: true });
    const baseNoExt = rec.relPath.replace(/\.[^.]+$/, '');
    for (const ext of ['.jpg', '.jpeg', '.webp', '.png']) {
      const c1 = path.resolve(thumbRoot, baseNoExt + ext);
      if (fs.existsSync(c1)) return c1;
      const c2 = path.resolve(rec.rootDir, baseNoExt + ext);
      if (fs.existsSync(c2)) return c2;
    }

    const cached = path.join(thumbRoot, `_hub_${id}.jpg`);
    if (fs.existsSync(cached)) return cached;

    const tools = toolManager.getPaths();
    if (!tools.ffmpeg) return null;
    if (thumbJobs.has(cached)) return thumbJobs.get(cached);

    const p = new Promise(resolve => {
      const child = spawn(tools.ffmpeg, [
        '-hide_banner', '-loglevel', 'error', '-y',
        '-ss', '00:00:04', '-i', rec.fullPath,
        '-frames:v', '1', '-vf', 'scale=480:-2', '-q:v', '5', cached,
      ], { windowsHide: true, stdio: 'ignore' });
      const t = setTimeout(() => { try { child.kill(); } catch {} resolve(null); }, 10000);
      child.on('close', () => { clearTimeout(t); thumbJobs.delete(cached); resolve(fs.existsSync(cached) ? cached : null); });
      child.on('error', () => { clearTimeout(t); thumbJobs.delete(cached); resolve(null); });
    });
    thumbJobs.set(cached, p);
    return p;
  }

  async function handle(req, res, u, ctx) {
    const pathname = u.pathname;
    const method = req.method || 'GET';

    if (method === 'GET' && pathname === '/api/lib/videos') {
      const force = u.searchParams.get('refresh') === '1';
      const videos = await scanAll(force);
      return json(res, 200, videos);
    }

    const infoM = /^\/api\/lib\/info\/([a-f0-9]+)$/.exec(pathname);
    if (method === 'GET' && infoM) {
      if (!idIndex.has(infoM[1])) await scanAll();
      const rec = idIndex.get(infoM[1]);
      if (!rec) return json(res, 404, { error: 'Video not found.' });
      const info = await probeFileInfo(infoM[1], rec.fullPath);
      return json(res, 200, { id: infoM[1], title: rec.title, ...info });
    }

    const abrM = /^\/api\/lib\/abr\/([a-f0-9]+)\/segment$/.exec(pathname);
    if ((method === 'GET' || method === 'HEAD') && abrM) {
      if (!abr) return json(res, 503, { error: 'ABR manager unavailable.' });
      if (!idIndex.has(abrM[1])) await scanAll();
      const rec = idIndex.get(abrM[1]);
      if (!rec) return json(res, 404, { error: 'Video not found.' });
      const quality = u.searchParams.get('q') || '720';
      const segIndex = Number(u.searchParams.get('seg') || 0);
      const sid = String(u.searchParams.get('sid') || 'default').replace(/[^a-zA-Z0-9_-]/g, '').slice(0, 32) || 'default';
      const needInit = u.searchParams.get('init') === '1';
      if (!abr.QUALITY_ORDER.includes(quality)) return json(res, 400, { error: 'Invalid ABR quality.' });
      if (!Number.isInteger(segIndex) || segIndex < 0) return json(res, 400, { error: 'Invalid segment index.' });
      if (method === 'HEAD') {
        res.writeHead(200, { 'Content-Type': 'video/mp4', 'Cache-Control': 'no-store' });
        res.end();
        return true;
      }
      const abortCtrl = new AbortController();
      res.on('close', () => { if (!res.writableEnded) abortCtrl.abort(); });
      try {
        const result = await abr.getSegment({
          sessionKey: `lib:${ctx.peerIp}:${abrM[1]}:${sid}`,
          entry: { id: abrM[1], mode: 'file', localPath: rec.fullPath, title: rec.title },
          quality,
          segIndex,
          needInit,
          signal: abortCtrl.signal,
        });
        if (res.destroyed || abortCtrl.signal.aborted) return true;
        const headers = {
          'Content-Type': 'video/mp4',
          'Cache-Control': 'no-store',
          'X-ABR-Segment': String(result.segIndex),
          'X-ABR-Quality': result.quality,
          'X-ABR-Producer-Start': String(result.producerStart),
          'X-ABR-Has-Init': result.hasInit ? '1' : '0',
          'X-ABR-Mime': result.mime,
          'X-ABR-EOF': result.eof ? '1' : '0',
        };
        if (result.empty) {
          res.writeHead(204, headers);
          res.end();
          return true;
        }
        headers['Content-Length'] = result.data.length;
        res.writeHead(200, headers);
        res.end(result.data);
        return true;
      } catch (err) {
        if (err.name === 'AbortError' || res.destroyed) return true;
        return json(res, err.statusCode || 422, { error: err.message || 'Unable to generate ABR segment.' });
      }
    }

    const mediaM = /^\/api\/lib\/media\/([a-f0-9]+)$/.exec(pathname);
    if (method === 'GET' && mediaM) {
      if (!idIndex.has(mediaM[1])) await scanAll();
      const rec = idIndex.get(mediaM[1]);
      if (!rec) return json(res, 404, { error: 'Video not found.' });
      sendRangeFile(req, res, rec.fullPath);
      return true;
    }

    const streamM = /^\/api\/lib\/stream\/([a-f0-9]+)$/.exec(pathname);
    if (method === 'GET' && streamM) {
      if (!idIndex.has(streamM[1])) await scanAll();
      const rec = idIndex.get(streamM[1]);
      if (!rec) return json(res, 404, { error: 'Video not found.' });
      const tools = toolManager.getPaths();
      if (!tools.ffmpeg) return json(res, 503, { error: 'FFmpeg not available.' });
      if (!jobLimiter.acquireStream()) return json(res, 429, { error: 'Max concurrent streams reached.' });

      const qParam = String(u.searchParams.get('q') || '720').toLowerCase();
      const isOriginal = qParam === 'original';
      const q = Math.max(360, Math.min(1080, parseInt(qParam, 10) || 720));
      const t = Math.max(0, Number(u.searchParams.get('t')) || 0);
      const ahead = Math.max(2, Math.min(60, Number(getConfig().bufferAheadSec) || 8));
      const args = ['-hide_banner', '-loglevel', 'error'];
      // Throttle to realtime so the browser only buffers a few seconds ahead of the play position.
      args.push('-readrate', '1', '-readrate_initial_burst', String(ahead));
      if (t > 0) args.push('-ss', String(t));
      args.push('-i', rec.fullPath);
      if (isOriginal) {
        args.push('-c:v', 'libx264', '-preset', 'veryfast', '-tune', 'zerolatency', '-crf', '20', '-pix_fmt', 'yuv420p');
      } else {
        args.push(
          '-vf', `scale=-2:'min(${q},ih)'`,
          '-c:v', 'libx264', '-preset', 'veryfast', '-tune', 'zerolatency', '-crf', '23', '-pix_fmt', 'yuv420p'
        );
      }
      args.push(
        '-c:a', 'aac', '-b:a', '128k', '-ac', '2',
        '-movflags', 'frag_keyframe+empty_moov+default_base_moof',
        '-f', 'mp4', 'pipe:1'
      );
      res.writeHead(200, { 'Content-Type': 'video/mp4', 'Cache-Control': 'no-store' });
      const child = spawn(tools.ffmpeg, args, { windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] });
      child.stdout.pipe(res);
      let released = false;
      const done = () => { if (!released) { released = true; jobLimiter.releaseStream(); } try { child.kill('SIGKILL'); } catch {} };
      res.on('close', () => { if (!res.writableEnded) done(); });
      child.on('close', done);
      child.on('error', done);
      return true;
    }

    const thumbM = /^\/api\/lib\/thumbnail\/([a-f0-9]+)$/.exec(pathname);
    if (method === 'GET' && thumbM) {
      if (!idIndex.has(thumbM[1])) await scanAll();
      const rec = idIndex.get(thumbM[1]);
      if (!rec) { res.writeHead(404); res.end(); return true; }
      const tp = await ensureThumb(thumbM[1], rec);
      if (!tp) { res.writeHead(404); res.end(); return true; }
      res.writeHead(200, { 'Content-Type': MIME[path.extname(tp).toLowerCase()] || 'image/jpeg', 'Cache-Control': 'public, max-age=86400' });
      const stream = fs.createReadStream(tp);
      stream.on('error', () => { if (!res.writableEnded) res.destroy(); });
      res.on('close', () => { if (!stream.destroyed) stream.destroy(); });
      stream.pipe(res);
      return true;
    }

    if (method === 'GET' && pathname === '/api/lib/history') {
      return json(res, 200, historyRepo.get());
    }
    if (method === 'POST' && pathname === '/api/lib/history') {
      const body = await readJsonBody(req);
      if (!body.id) return json(res, 400, { error: 'Missing id.' });
      const next = { ...historyRepo.get(), [body.id]: { time: Number(body.time) || 0, duration: Number(body.duration) || 0, updatedAt: Date.now() } };
      historyRepo.set(next);
      return json(res, 200, { ok: true });
    }

    if (method === 'GET' && pathname === '/api/lib/favorites') {
      return json(res, 200, favRepo.get());
    }
    if (method === 'POST' && pathname === '/api/lib/favorites') {
      const body = await readJsonBody(req);
      const id = String(body.id || '');
      if (!id) return json(res, 400, { error: 'Missing id.' });
      const cur = favRepo.get();
      const next = cur.includes(id) ? cur.filter(x => x !== id) : [...cur, id];
      favRepo.set(next);
      return json(res, 200, { favorites: next });
    }

    if (method === 'POST' && pathname === '/api/lib/folders/open') {
      if (!ctx.local) return json(res, 403, { error: 'Localhost only.' });
      const { libRoot } = getRoots();
      if (process.platform === 'win32') spawn('explorer.exe', [libRoot], { detached: true, stdio: 'ignore' }).unref();
      return json(res, 200, { ok: true, folder: libRoot });
    }

    return false;
  }

  return { handle, scanAll, invalidateScan, flush: () => { historyRepo.flush(); favRepo.flush(); } };
}

module.exports = { createLibraryModule };
