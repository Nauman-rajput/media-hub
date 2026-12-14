'use strict';

const fs = require('node:fs');
const path = require('node:path');

const MAX_ITEMS = 16;

function sanitizeEntry(raw) {
  if (!raw || typeof raw !== 'object') return null;
  const url = String(raw.url || '').trim();
  if (!url || url.length > 2048) return null;
  let host = '';
  try {
    const parsed = new URL(url);
    if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') return null;
    host = parsed.hostname;
  } catch {
    return null;
  }
  const title = String(raw.title || host || 'Online stream').trim().slice(0, 240);
  const artist = String(raw.artist || '').trim().slice(0, 160);
  let thumbnail = '';
  if (typeof raw.thumbnail === 'string') {
    const tStr = raw.thumbnail.trim();
    if (tStr && tStr.length <= 2048) {
      try {
        const tp = new URL(tStr);
        if (tp.protocol === 'http:' || tp.protocol === 'https:') thumbnail = tStr;
      } catch {}
    }
  }
  const duration = Number.isFinite(Number(raw.duration)) && Number(raw.duration) > 0
    ? Math.round(Number(raw.duration))
    : 0;
  const playedAt = Number.isFinite(Number(raw.playedAt)) && Number(raw.playedAt) > 0
    ? Math.round(Number(raw.playedAt))
    : Date.now();
  return {
    url,
    title: title || host || 'Online stream',
    ...(artist ? { artist } : {}),
    ...(thumbnail ? { thumbnail } : {}),
    host: String(raw.host || host).trim().slice(0, 160) || host,
    ...(duration ? { duration } : {}),
    playedAt,
  };
}

function dedupeList(items) {
  const seen = new Set();
  const out = [];
  for (const item of items) {
    const clean = sanitizeEntry(item);
    if (!clean || seen.has(clean.url)) continue;
    seen.add(clean.url);
    out.push(clean);
    if (out.length >= MAX_ITEMS) break;
  }
  return out;
}

function createRecentStreamStore(baseDir) {
  const filePath = baseDir ? path.join(baseDir, 'recent-streams.json') : null;

  function load() {
    if (!filePath) return { video: [], audio: [] };
    try {
      if (!fs.existsSync(filePath)) return { video: [], audio: [] };
      const raw = JSON.parse(fs.readFileSync(filePath, 'utf8').replace(/^\uFEFF/, ''));
      return {
        video: Array.isArray(raw.video) ? dedupeList(raw.video) : [],
        audio: Array.isArray(raw.audio) ? dedupeList(raw.audio) : [],
      };
    } catch {
      return { video: [], audio: [] };
    }
  }

  let data = load();

  function save() {
    if (!filePath) return;
    const tmp = `${filePath}.${process.pid}.${Date.now()}.tmp`;
    fs.writeFileSync(tmp, JSON.stringify(data, null, 2), { encoding: 'utf8', mode: 0o600 });
    fs.renameSync(tmp, filePath);
  }

  function getAll() {
    return {
      video: data.video.map(x => ({ ...x })),
      audio: data.audio.map(x => ({ ...x })),
    };
  }

  function add(kind, entry) {
    const key = kind === 'audio' ? 'audio' : 'video';
    const clean = sanitizeEntry({ ...entry, playedAt: Date.now() });
    if (!clean) return false;
    data[key] = [clean, ...data[key].filter(x => x.url !== clean.url)].slice(0, MAX_ITEMS);
    save();
    return true;
  }

  function merge(kind, items = []) {
    const key = kind === 'audio' ? 'audio' : 'video';
    if (!Array.isArray(items) || !items.length) return getAll();
    const existingUrls = new Set(data[key].map(x => x.url));
    const additions = [];
    for (const raw of items) {
      const clean = sanitizeEntry(raw);
      if (!clean || existingUrls.has(clean.url)) continue;
      existingUrls.add(clean.url);
      additions.push(clean);
    }
    if (additions.length) {
      data[key] = [...data[key], ...additions].slice(0, MAX_ITEMS);
      save();
    }
    return getAll();
  }

  function clear(kind = 'all') {
    if (kind === 'video') data.video = [];
    else if (kind === 'audio') data.audio = [];
    else {
      data.video = [];
      data.audio = [];
    }
    save();
    return getAll();
  }

  return { getAll, add, merge, clear };
}

module.exports = { createRecentStreamStore };
