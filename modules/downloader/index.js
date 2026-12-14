'use strict';

const fs = require('node:fs');
const path = require('node:path');
const { spawn } = require('node:child_process');
const downloaderCore = require('./downloader-core');
const { assertSafeUrl } = require('../../core/net');
const { json, readJsonBody, MIME } = require('../../core/http');
const { sendRangeFile } = require('../../core/range');

function createDownloaderModule({ baseDir, getConfig, eventHub, jobLimiter, audit, rateLimit, log = () => {}, onCompleted }) {
  const manager = downloaderCore.createDownloadManager({
    baseDirectory: baseDir,
    historyFile: path.join(baseDir, 'download-history.json'),
    getConfig,
  });

  const lastLoggedPct = new Map();

  function syncActiveCount() {
    const active = manager.listJobs().filter(j =>
      ['queued', 'fetching', 'downloading', 'merging', 'converting'].includes(j.status)
    ).length;
    jobLimiter.setActiveDownloads(active);
  }

  manager.emitter.on('job', ({ job }) => {
    syncActiveCount();
    eventHub.broadcast({ type: 'job', job });
    const rawPct = job.percent ?? job.progress ?? 0;
    const pct = Math.floor(rawPct / 20) * 20;
    const prev = lastLoggedPct.get(job.id);
    if (job.status === 'downloading' && pct !== prev) {
      lastLoggedPct.set(job.id, pct);
      log(`[DL] ${job.title || job.id}: ${Math.round(rawPct)}% ${job.speed || ''} ${job.eta ? 'ETA ' + job.eta : ''}`);
    } else if (job.status === 'completed' && prev !== 'done') {
      lastLoggedPct.set(job.id, 'done');
      log(`[DL] COMPLETED: ${job.title || job.id}`);
      if (onCompleted) onCompleted(job);
      eventHub.broadcast({ type: 'library-changed' });
    } else if (job.status === 'failed' && prev !== 'fail') {
      lastLoggedPct.set(job.id, 'fail');
      log(`[DL] FAILED: ${job.title || job.id} (${job.error || 'unknown error'})`);
    }
  });

  manager.emitter.on('removed', ({ id }) => {
    lastLoggedPct.delete(id);
    syncActiveCount();
    eventHub.broadcast({ type: 'job-removed', id });
  });

  async function handle(req, res, u, ctx) {
    const pathname = u.pathname;
    const method = req.method || 'GET';

    if (method === 'POST' && pathname === '/api/dl/inspect') {
      if (!rateLimit(`inspect:${ctx.peerIp}`)) {
        return json(res, 429, { error: 'Rate limit exceeded.' });
      }
      const body = await readJsonBody(req);
      const { parsed } = await assertSafeUrl(body.url);
      log(`[DL] Inspecting ${parsed.hostname}...`);
      const info = await manager.inspect(body.url, { playlist: Boolean(body.playlist) });
      log(`[DL] Inspected "${info.title}" (${info.durationString || 'ok'})`);
      return json(res, 200, info);
    }

    if (method === 'GET' && pathname === '/api/dl/jobs') {
      return json(res, 200, { jobs: manager.listJobs() });
    }

    if (method === 'POST' && pathname === '/api/dl/jobs') {
      const body = await readJsonBody(req);
      const { parsed } = await assertSafeUrl(body.url);
      const job = await manager.enqueue(body);
      audit.log('download start', parsed.hostname);
      log(`[DL] Queued "${job.title || parsed.hostname}" (${job.mode}/${job.container})`);
      syncActiveCount();
      return json(res, 200, { id: job.id, job });
    }

    if (method === 'POST' && pathname === '/api/dl/jobs/clear') {
      manager.clearFinished();
      syncActiveCount();
      return json(res, 200, { jobs: manager.listJobs() });
    }

    const actMatch = /^\/api\/dl\/jobs\/([^/]+)\/(cancel|retry)$/.exec(pathname);
    if (method === 'POST' && actMatch) {
      const [, id, act] = actMatch;
      const job = act === 'cancel' ? manager.cancelJob(id) : manager.retryJob(id);
      log(`[DL] ${act.toUpperCase()} job ${id}`);
      syncActiveCount();
      return json(res, 200, { job });
    }

    const delMatch = /^\/api\/dl\/jobs\/([^/]+)$/.exec(pathname);
    if (method === 'DELETE' && delMatch) {
      manager.removeJob(delMatch[1]);
      syncActiveCount();
      return json(res, 200, { ok: true });
    }

    if (method === 'GET' && pathname === '/api/dl/files') {
      const files = await manager.listDownloadedFiles();
      return json(res, 200, { files });
    }

    if (method === 'GET' && pathname === '/api/dl/files/thumbnail') {
      const fp = manager.resolveThumbnailFile(u.searchParams.get('path') || '');
      if (!fp) { res.writeHead(404); res.end(); return true; }
      const ext = path.extname(fp).toLowerCase();
      res.writeHead(200, { 'Content-Type': MIME[ext] || 'image/jpeg', 'Cache-Control': 'public, max-age=86400' });
      const stream = fs.createReadStream(fp);
      stream.on('error', () => { if (!res.writableEnded) res.destroy(); });
      res.on('close', () => { if (!stream.destroyed) stream.destroy(); });
      stream.pipe(res);
      return true;
    }

    if (method === 'GET' && pathname === '/api/dl/files/stream') {
      const fp = manager.resolveDownloadFile(u.searchParams.get('path') || '');
      if (!fp) return json(res, 404, { error: 'File not found.' });
      sendRangeFile(req, res, fp, { download: u.searchParams.get('download') === '1' });
      return true;
    }

    if (method === 'POST' && pathname === '/api/dl/open-folder') {
      if (!ctx.local) return json(res, 403, { error: 'Localhost only.' });
      const dir = manager.getDownloadRoot();
      if (process.platform === 'win32') spawn('explorer.exe', [dir], { detached: true, stdio: 'ignore' }).unref();
      return json(res, 200, { ok: true, folder: dir });
    }

    return false;
  }

  return { handle, listJobs: () => manager.listJobs(), closeAll: () => manager.closeAll() };
}

module.exports = { createDownloaderModule };
