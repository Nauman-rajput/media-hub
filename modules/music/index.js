'use strict';

const fs = require('node:fs');
const path = require('node:path');
const { spawn } = require('node:child_process');
const { json, readJsonBody } = require('../../core/http');
const { sendRangeFile } = require('../../core/range');
const { AUDIO_EXTS, scanMusicRoot, verifyTrackPath } = require('./scanner');
const { createMetadataProber } = require('./metadata');
const { createMusicStore } = require('./store');

const THUMB_EXTS = [
  ['.jpg', 'image/jpeg'],
  ['.jpeg', 'image/jpeg'],
  ['.png', 'image/png'],
  ['.webp', 'image/webp'],
];

function createMusicModule({ baseDir, getConfig, toolManager, jobLimiter, eventHub = null, log = () => {} }) {
  const prober = createMetadataProber({ toolManager });
  const store = createMusicStore(baseDir);

  let tracksById = new Map();
  let trackList = [];
  let lastScanAt = 0;

  const resolveFolder = f => (f && typeof f === 'string' ? path.resolve(baseDir, f) : '');

  function allowedRoots() {
    const cfg = getConfig();
    const roots = [];
    const add = f => { const r = resolveFolder(f); if (r && !roots.includes(r)) roots.push(r); };
    add(cfg.musicFolder);
    add(cfg.audioDownloadFolder);
    add(cfg.downloadFolder);
    return roots;
  }

  async function scanAll(force = false) {
    if (!force && lastScanAt && Date.now() - lastScanAt < 8000 && trackList.length > 0) {
      return trackList;
    }
    const cfg = getConfig();
    const includeSubfolders = cfg.includeSubfolders !== false;

    const raw = [];
    const seenIds = new Set();

    const addFrom = (folder, source) => {
      if (!folder) return;
      for (const item of scanMusicRoot(folder, source, { includeSubfolders })) {
        if (seenIds.has(item.id)) continue;
        seenIds.add(item.id);
        raw.push(item);
      }
    };

    addFrom(resolveFolder(cfg.musicFolder), 'local');
    if (cfg.audioDownloadFolder && resolveFolder(cfg.audioDownloadFolder) !== resolveFolder(cfg.musicFolder)) {
      addFrom(resolveFolder(cfg.audioDownloadFolder), 'downloaded');
    }
    if (cfg.downloadFolder && resolveFolder(cfg.downloadFolder) !== resolveFolder(cfg.musicFolder) && resolveFolder(cfg.downloadFolder) !== resolveFolder(cfg.audioDownloadFolder)) {
      addFrom(resolveFolder(cfg.downloadFolder), 'downloaded');
    }

    // Probe metadata with bounded concurrency so large folders stay responsive
    const enriched = [];
    const CONCURRENCY = 4;
    let idx = 0;
    async function worker() {
      while (idx < raw.length) {
        const cur = raw[idx++];
        const meta = await prober.probeFile(cur.filePath, cur);
        // Skip .webm files from downloadFolder if they contain a real video stream
        if (cur.ext === 'webm' && cur.source === 'downloaded' && meta.hasVideo) continue;
        if (meta.hasAudio === false) continue;
        enriched.push({
          id: cur.id,
          title: meta.title,
          artist: meta.artist,
          album: meta.album,
          duration: meta.duration,
          codec: meta.codec || cur.ext.toUpperCase(),
          ext: cur.ext,
          mime: cur.mime,
          size: cur.size,
          mtimeMs: cur.mtimeMs,
          source: cur.source,
          audioUrl: `/api/music/audio/${cur.id}`,
          thumbUrl: `/api/music/thumb/${cur.id}`,
          _filePath: cur.filePath,
        });
      }
    }
    await Promise.all(Array.from({ length: Math.min(CONCURRENCY, raw.length || 1) }, worker));

    enriched.sort((a, b) => b.mtimeMs - a.mtimeMs);
    tracksById = new Map(enriched.map(t => [t.id, t]));
    trackList = enriched;
    lastScanAt = Date.now();
    return trackList;
  }

  function serializeTrack(t, favSet, historyMap) {
    const hist = historyMap[t.id] || null;
    return {
      id: t.id,
      title: t.title,
      artist: t.artist,
      album: t.album,
      duration: t.duration,
      codec: t.codec,
      ext: t.ext,
      mime: t.mime,
      size: t.size,
      mtimeMs: t.mtimeMs,
      source: t.source,
      audioUrl: t.audioUrl,
      thumbUrl: t.thumbUrl || `/api/music/thumb/${t.id}`,
      url: t.audioUrl,
      favorite: favSet.has(t.id),
      position: hist ? hist.position : 0,
      completed: hist ? Boolean(hist.completed) : false,
    };
  }

  async function onAudioDownloadCompleted(filePath) {
    if (filePath) {
      const ext = path.extname(filePath).toLowerCase();
      if (!AUDIO_EXTS.has(ext)) return false;
      const meta = await prober.probeFile(filePath, { name: path.basename(filePath), ext: ext.slice(1) });
      if (!meta.hasAudio || (ext === '.webm' && meta.hasVideo)) return false;
    }
    await scanAll(true);
    if (eventHub) eventHub.broadcast({ type: 'music-library-changed', count: trackList.length });
    log(`[MUSIC] Indexed audio library (${trackList.length} tracks)`);
    return true;
  }

  function count() {
    return trackList.length;
  }

  async function handle(req, res, u) {
    const pathname = u.pathname;
    const method = (req.method || 'GET').toUpperCase();

    // GET /api/music/tracks?q&sort&limit&cursor&source  (also /api/lib/music alias)
    if (method === 'GET' && (pathname === '/api/music/tracks' || pathname === '/api/lib/music')) {
      const force = u.searchParams.get('refresh') === '1';
      await scanAll(force);
      const favSet = new Set(store.getFavorites());
      const historyMap = store.getHistory();

      const q = String(u.searchParams.get('q') || '').trim().toLowerCase();
      const source = String(u.searchParams.get('source') || 'all').toLowerCase();
      const sort = String(u.searchParams.get('sort') || 'newest').toLowerCase();
      const limit = Math.max(1, Math.min(500, Number(u.searchParams.get('limit')) || 200));
      const cursor = Math.max(0, Number(u.searchParams.get('cursor')) || 0);

      let items = trackList.map(t => serializeTrack(t, favSet, historyMap));
      if (source === 'local' || source === 'downloaded') {
        items = items.filter(t => t.source === source);
      } else if (source === 'favorites') {
        items = items.filter(t => t.favorite);
      }
      if (q) {
        items = items.filter(t =>
          t.title.toLowerCase().includes(q)
          || t.artist.toLowerCase().includes(q)
          || t.album.toLowerCase().includes(q)
        );
      }

      if (sort === 'title') items.sort((a, b) => a.title.localeCompare(b.title));
      else if (sort === 'artist') items.sort((a, b) => a.artist.localeCompare(b.artist) || a.title.localeCompare(b.title));
      else if (sort === 'duration') items.sort((a, b) => (b.duration || 0) - (a.duration || 0));
      else items.sort((a, b) => b.mtimeMs - a.mtimeMs);

      const total = items.length;
      const page = items.slice(cursor, cursor + limit);
      const nextCursor = cursor + limit < total ? cursor + limit : null;

      return json(res, 200, {
        tracks: page,
        total,
        nextCursor,
        favorites: store.getFavorites(),
        playlists: store.getPlaylists(),
      });
    }

    // GET /api/music/track/:id
    const trackMatch = /^\/api\/music\/track\/([a-f0-9]{16})$/.exec(pathname);
    if (method === 'GET' && trackMatch) {
      if (!tracksById.has(trackMatch[1])) await scanAll(false);
      const t = tracksById.get(trackMatch[1]);
      if (!t) return json(res, 404, { error: 'Track not found.' });
      const verified = verifyTrackPath(t._filePath, allowedRoots());
      if (!verified) return json(res, 404, { error: 'Track unavailable.' });
      return json(res, 200, serializeTrack(t, new Set(store.getFavorites()), store.getHistory()));
    }

    // GET /api/music/audio/:id  (Range 206 + strict realpath confinement + exact MIME)
    const audioMatch = /^\/api\/music\/audio\/([a-f0-9]{16})$/.exec(pathname);
    if ((method === 'GET' || method === 'HEAD') && audioMatch) {
      if (!tracksById.has(audioMatch[1])) await scanAll(false);
      const t = tracksById.get(audioMatch[1]);
      if (!t) return json(res, 404, { error: 'Track not found.' });
      const verified = verifyTrackPath(t._filePath, allowedRoots());
      if (!verified) return json(res, 403, { error: 'Track path outside allowed music roots.' });

      if (jobLimiter && !jobLimiter.acquireStream()) {
        return json(res, 429, { error: 'Max concurrent streams reached.' });
      }
      let released = false;
      const release = () => {
        if (!released && jobLimiter) {
          released = true;
          jobLimiter.releaseStream();
        }
      };
      res.once('close', release);
      res.once('finish', release);

      sendRangeFile(req, res, verified.realPath, { contentType: verified.mime });
      return true;
    }

    // GET /api/music/thumb/:id  (sidecar / cached thumbnail or embedded cover art)
    const thumbMatch = /^\/api\/music\/thumb\/([a-f0-9]{16})$/.exec(pathname);
    if ((method === 'GET' || method === 'HEAD') && thumbMatch) {
      if (!tracksById.has(thumbMatch[1])) await scanAll(false);
      const t = tracksById.get(thumbMatch[1]);
      if (!t) return json(res, 404, { error: 'Track not found.' });
      const verified = verifyTrackPath(t._filePath, allowedRoots());
      if (!verified) return json(res, 403, { error: 'Track path outside allowed music roots.' });

      const cfg = getConfig();
      const thumbDir = resolveFolder(cfg.thumbnailFolder || path.join(baseDir, 'thumbnails'));
      const baseName = path.basename(verified.realPath, path.extname(verified.realPath));
      const trackDir = path.dirname(verified.realPath);

      const findExisting = () => {
        const searchDirs = [thumbDir, trackDir].filter(Boolean);
        for (const dir of searchDirs) {
          for (const [ext, mime] of THUMB_EXTS) {
            const p = path.join(dir, baseName + ext);
            try {
              const st = fs.lstatSync(p);
              if (st.isFile() && !st.isSymbolicLink() && st.size > 0) return { filePath: p, mime };
            } catch {}
          }
        }
        if (thumbDir) {
          const cached = path.join(thumbDir, `_music_${t.id}.jpg`);
          try {
            const st = fs.lstatSync(cached);
            if (st.isFile() && !st.isSymbolicLink() && st.size > 0) return { filePath: cached, mime: 'image/jpeg' };
          } catch {}
        }
        return null;
      };

      let found = findExisting();
      if (!found && thumbDir && toolManager) {
        const ffmpegBin = toolManager.getPaths().ffmpeg;
        if (ffmpegBin) {
          try { fs.mkdirSync(thumbDir, { recursive: true }); } catch {}
          const outPath = path.join(thumbDir, `_music_${t.id}.jpg`);
          await new Promise(resolve => {
            const proc = spawn(ffmpegBin, ['-y', '-v', 'error', '-i', verified.realPath, '-an', '-vcodec', 'mjpeg', '-frames:v', '1', outPath], { windowsHide: true });
            const timer = setTimeout(() => { try { proc.kill('SIGKILL'); } catch {} resolve(); }, 4000);
            proc.once('close', () => { clearTimeout(timer); resolve(); });
            proc.once('error', () => { clearTimeout(timer); resolve(); });
          });
          found = findExisting();
        }
      }

      if (!found) {
        res.writeHead(404, { 'Cache-Control': 'private, max-age=300' });
        res.end();
        return true;
      }
      res.writeHead(200, {
        'Content-Type': found.mime,
        'Cache-Control': 'private, max-age=86400',
      });
      if (method === 'HEAD') { res.end(); return true; }
      const rs = fs.createReadStream(found.filePath);
      rs.on('error', () => { if (!res.headersSent) res.writeHead(404); res.end(); });
      res.on('close', () => rs.destroy());
      rs.pipe(res);
      return true;
    }

    // Reject malformed / traversal audio, thumb, or track IDs cleanly with 400/404
    if (/^\/api\/music\/(audio|track|thumb)\//.test(pathname)) {
      return json(res, 404, { error: 'Invalid track identifier.' });
    }

    // GET / POST /api/music/playlists
    if (pathname === '/api/music/playlists') {
      if (method === 'GET') {
        return json(res, 200, { playlists: store.getPlaylists() });
      }
      if (method === 'POST') {
        const body = await readJsonBody(req);
        const r = store.createPlaylist(body.name, body.trackIds);
        if (!r.ok) return json(res, 400, { error: r.error });
        return json(res, 201, { playlist: r.playlist, playlists: store.getPlaylists() });
      }
    }

    // PATCH / DELETE /api/music/playlists/:id
    const plMatch = /^\/api\/music\/playlists\/(pl_[a-f0-9]{12})$/.exec(pathname);
    if (plMatch) {
      if (method === 'PATCH') {
        const body = await readJsonBody(req);
        const r = store.updatePlaylist(plMatch[1], body);
        if (!r.ok) return json(res, r.status || 400, { error: r.error });
        return json(res, 200, { playlist: r.playlist, playlists: store.getPlaylists() });
      }
      if (method === 'DELETE') {
        const r = store.deletePlaylist(plMatch[1]);
        if (!r.ok) return json(res, r.status || 404, { error: r.error });
        return json(res, 200, { ok: true, playlists: store.getPlaylists() });
      }
    }

    // GET / POST /api/music/favorites
    if (pathname === '/api/music/favorites') {
      if (method === 'GET') {
        return json(res, 200, { favorites: store.getFavorites() });
      }
      if (method === 'POST') {
        const body = await readJsonBody(req);
        const r = store.setFavorite(body.trackId, body.action);
        if (!r.ok) return json(res, 400, { error: r.error });
        return json(res, 200, { favorites: r.favorites });
      }
    }

    // POST /api/music/history
    if (method === 'POST' && pathname === '/api/music/history') {
      const body = await readJsonBody(req);
      const r = store.recordHistory(body.trackId, body.position, body.completed);
      if (!r.ok) return json(res, 400, { error: r.error });
      return json(res, 200, { ok: true, entry: r.entry });
    }

    return false;
  }

  return { handle, scanAll, onAudioDownloadCompleted, count };
}

module.exports = { createMusicModule };
