'use strict';

const fs = require('node:fs');
const path = require('node:path');
const { execFile } = require('node:child_process');

function isRunnableBinary(filePath) {
  try {
    if (!fs.existsSync(filePath)) return false;
    if (!fs.statSync(filePath).isFile()) return false;
    if (process.platform !== 'win32') {
      fs.accessSync(filePath, fs.constants.X_OK);
    }
    return true;
  } catch {
    return false;
  }
}

function findOnPath(name) {
  const suffix = process.platform === 'win32' ? '.exe' : '';
  for (const dir of (process.env.PATH || '').split(path.delimiter).filter(Boolean)) {
    const full = path.join(dir, name + suffix);
    if (isRunnableBinary(full)) return full;
  }
  return null;
}

function resolveBinary(name, cfg, baseDir) {
  const suffix = process.platform === 'win32' ? '.exe' : '';
  const dirs = [
    cfg.toolsFolder ? path.resolve(baseDir, cfg.toolsFolder) : null,
    path.resolve(baseDir, 'ffmpeg'),
    path.resolve(baseDir, 'tools'),
    path.resolve(baseDir, '../ffmpeg'),
  ].filter(Boolean);

  for (const d of dirs) {
    const candidate = path.join(d, name + suffix);
    if (isRunnableBinary(candidate)) return candidate;
  }
  return findOnPath(name);
}

function readVersion(binPath, args) {
  if (!binPath) return Promise.resolve('');
  return new Promise(resolve => {
    execFile(binPath, args, { timeout: 5000, windowsHide: true }, (err, stdout) => {
      if (err) return resolve('');
      const firstLine = String(stdout || '').split(/\r?\n/)[0] || '';
      const m = /(\d+\.\d+[\w.-]*)/.exec(firstLine);
      resolve(m ? m[1] : firstLine.slice(0, 32).trim());
    });
  });
}

function createToolManager({ getConfig, baseDir }) {
  let cache = null;
  let cacheAt = 0;
  let pathsCache = null;
  let pathsCacheAt = 0;
  let pathsCacheKey = '';
  const PATHS_TTL_MS = 10_000;

  function getPaths() {
    const cfg = getConfig();
    const key = String(cfg.toolsFolder || '');
    const now = Date.now();
    if (pathsCache && pathsCacheKey === key && now - pathsCacheAt < PATHS_TTL_MS) {
      return pathsCache;
    }
    pathsCache = {
      ffmpeg: resolveBinary('ffmpeg', cfg, baseDir),
      ffprobe: resolveBinary('ffprobe', cfg, baseDir),
      ytdlp: resolveBinary('yt-dlp', cfg, baseDir),
    };
    pathsCacheKey = key;
    pathsCacheAt = now;
    return pathsCache;
  }

  function invalidatePaths() {
    pathsCache = null;
    pathsCacheAt = 0;
  }

  async function inspect(force = false) {
    if (!force && cache && Date.now() - cacheAt < 60_000) return cache;
    const paths = getPaths();
    const [ffv, fpv, ytv] = await Promise.all([
      readVersion(paths.ffmpeg, ['-version']),
      readVersion(paths.ffprobe, ['-version']),
      readVersion(paths.ytdlp, ['--version']),
    ]);
    cache = {
      ffmpeg: { available: Boolean(paths.ffmpeg), version: ffv, path: paths.ffmpeg || '' },
      ffprobe: { available: Boolean(paths.ffprobe), version: fpv, path: paths.ffprobe || '' },
      ytdlp: { available: Boolean(paths.ytdlp), version: ytv, path: paths.ytdlp || '' },
    };
    cacheAt = Date.now();
    return cache;
  }

  return { getPaths, inspect, invalidatePaths };
}

module.exports = { createToolManager };
