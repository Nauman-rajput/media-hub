'use strict';

const fs = require('node:fs');
const path = require('node:path');
const { MIME } = require('./http');

function sendRangeFile(req, res, filePath, { download = false, contentType: explicitType = '' } = {}) {
  let stat;
  try { stat = fs.statSync(filePath); }
  catch { res.writeHead(404); res.end('Not found'); return; }
  if (!stat.isFile()) { res.writeHead(404); res.end('Not found'); return; }

  const ext = path.extname(filePath).toLowerCase();
  const contentType = explicitType || MIME[ext] || 'application/octet-stream';
  const total = stat.size;
  const isHead = (req.method || 'GET').toUpperCase() === 'HEAD';
  const extra = download
    ? { 'Content-Disposition': `attachment; filename="${path.basename(filePath).replace(/"/g, '')}"` }
    : {};
  const range = req.headers.range;

  const pipeFile = (opts) => {
    const stream = fs.createReadStream(filePath, opts);
    stream.on('error', () => {
      if (!res.headersSent) {
        res.writeHead(500);
        res.end('File read error');
      } else if (!res.writableEnded) {
        res.destroy();
      }
    });
    res.on('close', () => {
      if (!stream.destroyed) stream.destroy();
    });
    stream.pipe(res);
  };

  if (range) {
    const m = /^bytes=(\d*)-(\d*)$/.exec(String(range).trim());
    if (!m || (m[1] === '' && m[2] === '') || total === 0) {
      res.writeHead(416, { 'Content-Range': `bytes */${total}` });
      res.end();
      return;
    }
    let start;
    let end;
    if (m[1] === '') {
      // RFC 9110 suffix-byte range: bytes=-N (last N bytes)
      const suffixLen = parseInt(m[2], 10);
      if (!Number.isFinite(suffixLen) || suffixLen <= 0) {
        res.writeHead(416, { 'Content-Range': `bytes */${total}` });
        res.end();
        return;
      }
      start = Math.max(0, total - suffixLen);
      end = total - 1;
    } else {
      start = parseInt(m[1], 10);
      end = m[2] ? Math.min(parseInt(m[2], 10), total - 1) : total - 1;
    }
    if (!Number.isFinite(start) || !Number.isFinite(end) || start < 0 || start >= total || start > end) {
      res.writeHead(416, { 'Content-Range': `bytes */${total}` });
      res.end();
      return;
    }
    res.writeHead(206, {
      'Content-Range': `bytes ${start}-${end}/${total}`,
      'Accept-Ranges': 'bytes',
      'Content-Length': end - start + 1,
      'Content-Type': contentType,
      'Cache-Control': 'no-store',
      ...extra,
    });
    if (isHead) { res.end(); return; }
    pipeFile({ start, end });
  } else {
    res.writeHead(200, {
      'Content-Length': total,
      'Accept-Ranges': 'bytes',
      'Content-Type': contentType,
      'Cache-Control': 'no-store',
      ...extra,
    });
    if (isHead || total === 0) { res.end(); return; }
    pipeFile();
  }
}

module.exports = { sendRangeFile };
