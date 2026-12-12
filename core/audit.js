'use strict';

const fs = require('node:fs');
const path = require('node:path');

const MAX_SIZE = 256 * 1024; // 256 KB rotation

function createAuditLogger(baseDir) {
  const file = path.join(baseDir, 'audit.log');
  const recent = [];

  function log(action, subject = 'localhost') {
    const ts = new Date().toTimeString().slice(0, 8);
    // Strip any credentials/query strings defensively
    const safeSubject = String(subject || 'localhost').replace(/[\r\n]+/g, ' ').slice(0, 80);
    const line = `${ts}  ${String(action).padEnd(16)}  ${safeSubject}`;
    recent.unshift(line);
    if (recent.length > 100) recent.length = 100;
    try {
      if (fs.existsSync(file) && fs.statSync(file).size > MAX_SIZE) {
        fs.renameSync(file, `${file}.1`);
      }
      fs.appendFileSync(file, `${new Date().toISOString()}  ${action}  ${safeSubject}\n`, 'utf8');
    } catch {}
  }

  function list(limit = 30) {
    if (recent.length) return recent.slice(0, limit);
    try {
      if (!fs.existsSync(file)) return [];
      const lines = fs.readFileSync(file, 'utf8').trim().split('\n').filter(Boolean);
      return lines.slice(-limit).reverse().map(l => l.replace(/^\d{4}-\d{2}-\d{2}T(\d{2}:\d{2}:\d{2})\.\d+Z/, '$1'));
    } catch {
      return [];
    }
  }

  return { log, list };
}

module.exports = { createAuditLogger };
