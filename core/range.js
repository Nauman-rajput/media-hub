'use strict';

const fs = require('node:fs');
const path = require('node:path');
const { MIME } = require('./http');

function sendRangeFile(req, res, filePath, { download = false, contentType: explicitType = '' } = {}) {
  let stat;
  try { stat = fs.statSync(filePath); }
  catch { res.writeHead(404); res.end('Not found'); return; }

  const ext = path.extname(filePath).toLowerCase();
  const contentType = explicitType || MIME[ext] || 'application/octet-stream';
  const total = stat.size;
  const isHead = (req.method || 'GET').toUpperCase() === 'HEAD';
  const extra = download
    ? { 'Content-Disposition': `attachment; filename="${path.basename(filePath).replace(/"/g, '')}"` }
    : {};
  const range = req.headers.range;

  if (range) {
    const m = /^bytes=(\d*)-(\d*)$/.exec(range);
    if (!m) { res.writeHead(416, { 'Content-Range': `bytes */${total}` }); res.end(); return; }
    const start = m[1] ? parseInt(m[1], 10) : 0;
    const end = m[2] ? Math.min(parseInt(m[2], 10), total - 1) : total - 1;
    if (start >= total || start > end) { res.writeHead(416, { 'Content-Range': `bytes */${total}` }); res.end(); return; }
    res.writeHead(206, {
      'Content-Range': `bytes ${start}-${end}/${total}`,
      'Accept-Ranges': 'bytes',
      'Content-Length': end - start + 1,
      'Content-Type': contentType,
      'Cache-Control': 'no-store',
      ...extra,
    });
    if (isHead) { res.end(); return; }
    fs.createReadStream(filePath, { start, end }).pipe(res);
  } else {
    res.writeHead(200, {
      'Content-Length': total,
      'Accept-Ranges': 'bytes',
      'Content-Type': contentType,
      'Cache-Control': 'no-store',
      ...extra,
    });
    if (isHead) { res.end(); return; }
    fs.createReadStream(filePath).pipe(res);
  }
}

module.exports = { sendRangeFile };
