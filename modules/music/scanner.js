'use strict';

const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');

const AUDIO_MIME = {
  '.mp3': 'audio/mpeg',
  '.m4a': 'audio/mp4',
  '.aac': 'audio/aac',
  '.flac': 'audio/flac',
  '.wav': 'audio/wav',
  '.ogg': 'audio/ogg',
  '.opus': 'audio/opus',
  '.webm': 'audio/webm',
};

const AUDIO_EXTS = new Set(Object.keys(AUDIO_MIME));
const MAX_DEPTH = 6;
const MAX_FILES = 2000;
const SCAN_TIME_CAP_MS = 5000;

function makeTrackId(realPath) {
  const norm = process.platform === 'win32' ? realPath.toLowerCase() : realPath;
  return crypto.createHash('sha1').update(norm).digest('hex').slice(0, 16);
}

function isInsideRoot(realFile, realRoot) {
  if (!realFile || !realRoot) return false;
  const rel = path.relative(realRoot, realFile);
  return Boolean(rel) && !rel.startsWith('..') && !path.isAbsolute(rel);
}

function resolveRealRoot(folder) {
  if (!folder || typeof folder !== 'string') return null;
  try {
    const lst = fs.lstatSync(folder);
    if (lst.isSymbolicLink() || !lst.isDirectory()) return null;
    return fs.realpathSync(folder);
  } catch {
    return null;
  }
}

function scanMusicRoot(folder, source, { includeSubfolders = true, maxDepth = MAX_DEPTH, maxFiles = MAX_FILES, timeCapMs = SCAN_TIME_CAP_MS } = {}) {
  const realRoot = resolveRealRoot(folder);
  if (!realRoot) return [];

  const deadline = Date.now() + timeCapMs;
  const results = [];
  const seenReal = new Set();

  function walk(dir, depth) {
    if (results.length >= maxFiles || Date.now() > deadline) return;
    let entries;
    try {
      entries = fs.readdirSync(dir, { withFileTypes: true });
    } catch {
      return;
    }

    for (const entry of entries) {
      if (results.length >= maxFiles || Date.now() > deadline) return;
      if (entry.name.startsWith('.') || entry.name === 'node_modules' || entry.name === 'thumbnails') continue;
      if (entry.isSymbolicLink()) continue;

      const full = path.join(dir, entry.name);
      if (entry.isDirectory()) {
        if (includeSubfolders && depth < maxDepth) walk(full, depth + 1);
        continue;
      }
      if (!entry.isFile()) continue;

      const ext = path.extname(entry.name).toLowerCase();
      if (!AUDIO_EXTS.has(ext)) continue;

      let realFile;
      let stat;
      try {
        realFile = fs.realpathSync(full);
        if (!isInsideRoot(realFile, realRoot)) continue;
        stat = fs.statSync(realFile);
        if (!stat.isFile() || stat.size <= 0) continue;
      } catch {
        continue;
      }

      const key = process.platform === 'win32' ? realFile.toLowerCase() : realFile;
      if (seenReal.has(key)) continue;
      seenReal.add(key);

      results.push({
        id: makeTrackId(realFile),
        filePath: realFile,
        rootPath: realRoot,
        name: entry.name,
        ext: ext.slice(1),
        mime: AUDIO_MIME[ext],
        size: stat.size,
        mtimeMs: stat.mtimeMs,
        source,
      });
    }
  }

  walk(realRoot, 0);
  return results;
}

function verifyTrackPath(filePath, allowedFolders = []) {
  if (!filePath || typeof filePath !== 'string') return null;
  let realFile;
  try {
    const lst = fs.lstatSync(filePath);
    if (lst.isSymbolicLink() || !lst.isFile()) return null;
    realFile = fs.realpathSync(filePath);
  } catch {
    return null;
  }

  const ext = path.extname(realFile).toLowerCase();
  if (!AUDIO_EXTS.has(ext)) return null;

  for (const folder of allowedFolders) {
    const realRoot = resolveRealRoot(folder);
    if (realRoot && isInsideRoot(realFile, realRoot)) {
      return { realPath: realFile, mime: AUDIO_MIME[ext], ext: ext.slice(1) };
    }
  }
  return null;
}

module.exports = {
  AUDIO_MIME,
  AUDIO_EXTS,
  makeTrackId,
  isInsideRoot,
  resolveRealRoot,
  scanMusicRoot,
  verifyTrackPath,
};
