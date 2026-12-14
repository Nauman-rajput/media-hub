'use strict';

const crypto = require('node:crypto');
const { spawn } = require('node:child_process');
const remoteStream = require('./remote-stream');
const { createRecentStreamStore } = require('./recent-store');
const { assertSafeUrl, openPinnedHttp } = require('../../core/net');
const { json, readJsonBody } = require('../../core/http');

const QUALITY_HEIGHTS = { '1080': 1080, '720': 720, '480': 480, '360': 360 };

function createBridgeModule({ baseDir = null, toolManager, jobLimiter, rateLimit, eventHub = null, log = () => {}, getConfig = () => ({}), abr = null }) {
  const sessions = new Map();
  const recentStore = createRecentStreamStore(baseDir);

  function broadcastRecent() {
    if (eventHub && getConfig().mode !== 'public') {
      eventHub.broadcast({ type: 'recent-streams-changed', recent: recentStore.getAll() });
    }
  }

  function saveSession(resolved) {
    const id = crypto.randomBytes(10).toString('hex');
    sessions.set(id, { ...resolved, id, createdAt: Date.now() });
    const cutoff = Date.now() - 4 * 3600 * 1000;
    for (const [k, v] of sessions.entries()) {
      if (v.createdAt < cutoff) sessions.delete(k);
    }
    return id;
  }

  function streamFfmpeg(req, res, { videoUrl, audioUrl = null, quality = '720', startSec = 0, isHls = false, isLive = false, headers = {}, vcodec = '' }) {
    const tools = toolManager.getPaths();
    if (!tools.ffmpeg) return json(res, 503, { error: 'FFmpeg not available.' });
    if (!jobLimiter.acquireStream()) return json(res, 429, { error: 'Max concurrent streams reached.' });

    const hb = remoteStream.buildFfmpegHeaders(headers);
    const ahead = Math.max(2, Math.min(60, Number(getConfig().bufferAheadSec) || 8));
    const args = ['-hide_banner', '-loglevel', 'error', '-probesize', '1000000', '-analyzeduration', '1500000'];

    const addInput = url => {
      const part = ['-protocol_whitelist', 'http,https,tcp,tls,crypto'];
      if (hb) part.push('-headers', hb);
      if (!isHls) part.push('-reconnect', '1', '-reconnect_streamed', '1', '-reconnect_on_network_error', '1', '-reconnect_delay_max', '5');
      // Throttle to realtime: browser only buffers a few seconds ahead of the play position.
      if (!isLive) part.push('-readrate', '1', '-readrate_initial_burst', String(ahead));
      if (startSec > 0 && !isLive) part.push('-ss', String(startSec));
      part.push('-i', url);
      return part;
    };

    args.push(...addInput(videoUrl));
    if (audioUrl && audioUrl !== videoUrl) {
      args.push(...addInput(audioUrl));
      args.push('-map', '0:v:0', '-map', '1:a:0?');
    } else {
      args.push('-map', '0:v:0', '-map', '0:a:0?');
    }
    args.push('-sn');

    if (quality === 'original') {
      if (/^(avc1|h264)/i.test(vcodec || '')) {
        args.push('-c:v', 'copy');
      } else {
        args.push('-c:v', 'libx264', '-preset', 'veryfast', '-tune', 'zerolatency', '-g', '48', '-keyint_min', '48', '-crf', '22', '-pix_fmt', 'yuv420p');
      }
      args.push('-c:a', 'aac', '-b:a', '160k', '-ac', '2');
    } else {
      const height = QUALITY_HEIGHTS[String(quality)] || 720;
      args.push(
        '-vf', `scale=-2:'min(${height},ih)'`,
        '-c:v', 'libx264', '-preset', 'veryfast', '-tune', 'zerolatency', '-g', '48', '-keyint_min', '48', '-crf', '23', '-pix_fmt', 'yuv420p',
        '-c:a', 'aac', '-b:a', '128k', '-ac', '2'
      );
    }

    args.push('-movflags', 'frag_keyframe+empty_moov+default_base_moof', '-f', 'mp4', 'pipe:1');

    log(`[FFMPEG] Streaming q=${quality} t=${startSec}s (${audioUrl ? 'dual V+A' : 'single'})`);
    res.writeHead(200, { 'Content-Type': 'video/mp4', 'Cache-Control': 'no-store' });
    const child = spawn(tools.ffmpeg, args, { windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] });
    child.stdout.pipe(res);

    let released = false;
    const done = () => {
      if (!released) {
        released = true;
        jobLimiter.releaseStream();
        log('[FFMPEG] Stream ended');
      }
      try { child.kill('SIGKILL'); } catch {}
    };
    res.on('close', () => { if (!res.writableEnded) done(); });
    child.on('close', done);
    child.on('error', done);
  }

  function streamAudioFfmpeg(req, res, { audioUrl, startSec = 0, isHls = false, isLive = false, headers = {} }) {
    const tools = toolManager.getPaths();
    if (!tools.ffmpeg) return json(res, 503, { error: 'FFmpeg not available.' });
    if (!jobLimiter.acquireStream()) return json(res, 429, { error: 'Max concurrent streams reached.' });

    const hb = remoteStream.buildFfmpegHeaders(headers);
    const args = ['-hide_banner', '-loglevel', 'error', '-protocol_whitelist', 'http,https,tcp,tls,crypto'];
    if (hb) args.push('-headers', hb);
    if (!isHls) args.push('-reconnect', '1', '-reconnect_streamed', '1', '-reconnect_on_network_error', '1', '-reconnect_delay_max', '5');
    if (startSec > 0 && !isLive) args.push('-ss', String(startSec));
    args.push('-i', audioUrl, '-vn', '-sn', '-c:a', 'libmp3lame', '-b:a', '192k', '-ac', '2', '-f', 'mp3', 'pipe:1');

    log(`[FFMPEG] Audio stream t=${startSec}s`);
    res.writeHead(200, { 'Content-Type': 'audio/mpeg', 'Cache-Control': 'no-store' });
    const child = spawn(tools.ffmpeg, args, { windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] });
    child.stdout.pipe(res);

    let released = false;
    const done = () => {
      if (!released) {
        released = true;
        jobLimiter.releaseStream();
      }
      try { child.kill('SIGKILL'); } catch {}
    };
    res.on('close', () => { if (!res.writableEnded) done(); });
    child.on('close', done);
    child.on('error', done);
  }

  async function handle(req, res, u, ctx) {
    const pathname = u.pathname;
    const method = req.method || 'GET';

    if (pathname === '/api/bridge/recent') {
      if (getConfig().mode === 'public') {
        return json(res, 403, { error: 'Disabled in public mode.' });
      }
      if (method === 'GET') {
        return json(res, 200, recentStore.getAll());
      }
      if (method === 'POST') {
        const body = await readJsonBody(req);
        const kind = body.kind === 'audio' ? 'audio' : 'video';
        const items = Array.isArray(body.items) ? body.items : (body.item ? [body.item] : []);
        const snapshot = recentStore.merge(kind, items);
        broadcastRecent();
        return json(res, 200, { ok: true, ...snapshot });
      }
      if (method === 'DELETE') {
        const qKind = u.searchParams.get('kind');
        let bodyKind = '';
        try {
          const body = await readJsonBody(req);
          bodyKind = String(body.kind || '');
        } catch {}
        const kind = ['video', 'audio', 'all'].includes(qKind)
          ? qKind
          : (['video', 'audio', 'all'].includes(bodyKind) ? bodyKind : 'all');
        const snapshot = recentStore.clear(kind);
        broadcastRecent();
        return json(res, 200, { ok: true, ...snapshot });
      }
      return json(res, 405, { error: 'Method not allowed.' });
    }

    if (method === 'POST' && pathname === '/api/bridge/resolve') {
      if (!rateLimit(`resolve:${ctx.peerIp}`)) {
        return json(res, 429, { error: 'Rate limit exceeded. Try again shortly.' });
      }
      const body = await readJsonBody(req);
      const rawUrl = String(body.url || '').trim();
      const audioOnly = Boolean(body.audioOnly);
      const { parsed } = await assertSafeUrl(rawUrl);
      log(`[STREAM] Resolving ${parsed.hostname}${audioOnly ? ' (audio)' : ''}...`);

      const tools = toolManager.getPaths();
      const resolved = await remoteStream.resolveRemoteMedia(rawUrl, {
        ytDlpBin: tools.ytdlp,
        assertSafeUrl: async (uStr) => (await assertSafeUrl(uStr)).parsed,
      });

      let picked = null;
      let directTarget = resolved.directUrl || resolved.url || null;
      if (resolved.mode === 'extractor') {
        picked = remoteStream.selectRemoteStreams(resolved, '720');
        directTarget = (audioOnly && picked.audioUrl) ? picked.audioUrl : (picked.videoUrl || picked.directUrl || directTarget);
      }
      if (!directTarget) {
        throw new Error('No playable stream was found at this URL.');
      }
      await assertSafeUrl(directTarget);
      if (picked?.audioUrl) await assertSafeUrl(picked.audioUrl);

      const id = saveSession({ ...resolved, picked, directTarget, audioOnly });
      const isDirectAudio = audioOnly && (resolved.mode === 'direct' || (picked && !picked.isHls && ['mp3', 'm4a', 'aac', 'ogg', 'opus', 'wav', 'flac', 'webm'].includes(String(picked.ext || '').toLowerCase())));
      const isDirectPlayable = audioOnly
        ? isDirectAudio
        : (resolved.mode === 'direct' || (picked && !picked.audioUrl && !picked.isHls && (picked.ext === 'mp4' || picked.ext === 'webm')));
      log(`[STREAM] Resolved "${resolved.title}" (${resolved.mode}, ${audioOnly ? 'audio' : (isDirectPlayable ? 'direct' : 'ffmpeg')})`);

      const finalTitle = resolved.title || resolved.host || (audioOnly ? 'Online audio stream' : 'Online stream');
      const finalArtist = resolved.uploader || resolved.host || 'Online stream';
      if (getConfig().mode !== 'public') {
        recentStore.add(audioOnly ? 'audio' : 'video', {
          url: rawUrl,
          title: finalTitle,
          artist: audioOnly ? finalArtist : '',
          thumbnail: resolved.thumbnail || '',
          host: parsed.hostname,
          duration: resolved.duration || 0,
        });
        broadcastRecent();
      }

      return json(res, 200, {
        id,
        title: finalTitle,
        artist: finalArtist,
        thumbnail: resolved.thumbnail || '',
        mode: resolved.mode,
        audioOnly,
        directPlayable: Boolean(isDirectPlayable),
        isLive: Boolean(resolved.isLive),
        width: Number(resolved.width) || 0,
        height: Number(resolved.height) || 0,
        duration: resolved.duration || 0,
        codec: resolved.codec || (audioOnly ? 'AUDIO' : (isDirectPlayable ? 'MP4' : 'FFmpeg')),
        streamUrl: audioOnly
          ? (isDirectAudio ? `/api/bridge/media/${id}` : `/api/bridge/stream/${id}?audio=1`)
          : (isDirectPlayable ? `/api/bridge/media/${id}` : `/api/bridge/stream/${id}?q=720`),
        compatUrl: audioOnly ? `/api/bridge/stream/${id}?audio=1` : `/api/bridge/stream/${id}?q=720`,
      });
    }

    const abrMatch = /^\/api\/bridge\/abr\/([a-f0-9]+)\/segment$/.exec(pathname);
    if ((method === 'GET' || method === 'HEAD') && abrMatch) {
      if (!abr) return json(res, 503, { error: 'ABR manager unavailable.' });
      const sess = sessions.get(abrMatch[1]);
      if (!sess) return json(res, 404, { error: 'Stream session expired.' });
      if (sess.isLive) return json(res, 400, { error: 'Live streams do not use segmented ABR.' });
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
          sessionKey: `bridge:${ctx.peerIp}:${sess.id}:${sid}`,
          entry: sess,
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

    const mediaMatch = /^\/api\/bridge\/media\/([a-f0-9]+)$/.exec(pathname);
    if (method === 'GET' && mediaMatch) {
      const sess = sessions.get(mediaMatch[1]);
      if (!sess) return json(res, 404, { error: 'Stream session expired.' });
      const headers = { ...(sess.picked?.headers || sess.headers || {}) };
      if (req.headers.range) headers.Range = req.headers.range;
      const upstream = await openPinnedHttp(sess.directTarget, { method: 'GET', headers });
      const outH = {
        'Content-Type': upstream.res.headers['content-type'] || 'video/mp4',
        'Accept-Ranges': upstream.res.headers['accept-ranges'] || 'bytes',
        'Cache-Control': 'no-store',
      };
      if (upstream.res.headers['content-length']) outH['Content-Length'] = upstream.res.headers['content-length'];
      if (upstream.res.headers['content-range']) outH['Content-Range'] = upstream.res.headers['content-range'];
      res.writeHead(upstream.res.statusCode || 200, outH);
      upstream.res.pipe(res);
      res.on('close', () => { if (!res.writableEnded) { try { upstream.req.destroy(); } catch {} } });
      return true;
    }

    const streamMatch = /^\/api\/bridge\/stream\/([a-f0-9]+)$/.exec(pathname);
    if (method === 'GET' && streamMatch) {
      const sess = sessions.get(streamMatch[1]);
      if (!sess) return json(res, 404, { error: 'Stream session expired.' });
      const wantAudio = u.searchParams.get('audio') === '1' || Boolean(sess.audioOnly);
      const q = String(u.searchParams.get('q') || '720').toLowerCase();
      const startSec = Math.max(0, Math.floor(Number(u.searchParams.get('t')) || 0));

      let videoUrl = sess.directTarget;
      let audioUrl = sess.picked?.audioUrl || null;
      let headers = sess.picked?.headers || sess.headers || {};
      let isHls = sess.mode === 'hls' || Boolean(sess.picked?.isHls);
      let vcodec = sess.picked?.vcodec || sess.codec || '';

      if (wantAudio) {
        const target = audioUrl || videoUrl;
        await assertSafeUrl(target);
        return streamAudioFfmpeg(req, res, {
          audioUrl: target,
          startSec,
          isHls,
          isLive: Boolean(sess.isLive),
          headers,
        });
      }

      if (sess.mode === 'extractor') {
        const chosen = remoteStream.selectRemoteStreams(sess, q === 'original' ? 'original' : q);
        if (chosen?.videoUrl) {
          videoUrl = chosen.videoUrl;
          audioUrl = chosen.audioUrl || null;
          headers = chosen.headers || headers;
          isHls = Boolean(chosen.isHls);
          vcodec = chosen.vcodec || vcodec;
        }
      }
      await assertSafeUrl(videoUrl);
      if (audioUrl) await assertSafeUrl(audioUrl);
      return streamFfmpeg(req, res, {
        videoUrl,
        audioUrl,
        quality: q,
        startSec,
        isHls,
        isLive: Boolean(sess.isLive),
        headers,
        vcodec,
      });
    }

    return false;
  }

  return { handle };
}

module.exports = { createBridgeModule };
