'use strict';

const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');

const MAX_PLAYLISTS = 200;
const MAX_PLAYLIST_TRACKS = 2000;
const MAX_HISTORY = 1000;

function createMusicStore(baseDir) {
  const filePath = path.join(baseDir, 'music-store.json');

  function load() {
    try {
      if (!fs.existsSync(filePath)) return { favorites: [], playlists: [], history: {} };
      const raw = JSON.parse(fs.readFileSync(filePath, 'utf8'));
      return {
        favorites: Array.isArray(raw.favorites) ? raw.favorites.filter(x => typeof x === 'string') : [],
        playlists: Array.isArray(raw.playlists) ? raw.playlists.filter(p => p && typeof p.id === 'string') : [],
        history: raw.history && typeof raw.history === 'object' && !Array.isArray(raw.history) ? raw.history : {},
      };
    } catch {
      return { favorites: [], playlists: [], history: {} };
    }
  }

  let data = load();

  function save() {
    const tmp = `${filePath}.${process.pid}.${Date.now()}.tmp`;
    fs.writeFileSync(tmp, JSON.stringify(data, null, 2), { encoding: 'utf8', mode: 0o600 });
    fs.renameSync(tmp, filePath);
  }

  function getFavorites() {
    return [...data.favorites];
  }

  function setFavorite(trackId, action) {
    const id = String(trackId || '').trim();
    if (!id || id.length > 64) return { ok: false, error: 'Invalid trackId.' };
    const set = new Set(data.favorites);
    if (action === 'add') set.add(id);
    else if (action === 'remove') set.delete(id);
    else return { ok: false, error: 'Action must be "add" or "remove".' };
    data.favorites = [...set];
    save();
    return { ok: true, favorites: getFavorites() };
  }

  function getPlaylists() {
    return data.playlists.map(p => ({ ...p, trackIds: [...p.trackIds] }));
  }

  function createPlaylist(name, trackIds = []) {
    const clean = String(name || '').trim().slice(0, 80);
    if (!clean) return { ok: false, error: 'Playlist name is required.' };
    if (data.playlists.length >= MAX_PLAYLISTS) return { ok: false, error: 'Playlist limit reached.' };
    const ids = Array.isArray(trackIds)
      ? [...new Set(trackIds.map(x => String(x || '').trim()).filter(Boolean))].slice(0, MAX_PLAYLIST_TRACKS)
      : [];
    const now = Date.now();
    const pl = {
      id: 'pl_' + crypto.randomBytes(6).toString('hex'),
      name: clean,
      trackIds: ids,
      createdAt: now,
      updatedAt: now,
    };
    data.playlists.unshift(pl);
    save();
    return { ok: true, playlist: { ...pl, trackIds: [...pl.trackIds] } };
  }

  function updatePlaylist(id, patch = {}) {
    const pl = data.playlists.find(p => p.id === id);
    if (!pl) return { ok: false, status: 404, error: 'Playlist not found.' };

    if (typeof patch.name === 'string') {
      const clean = patch.name.trim().slice(0, 80);
      if (!clean) return { ok: false, status: 400, error: 'Playlist name cannot be empty.' };
      pl.name = clean;
    }
    if (Array.isArray(patch.trackIds)) {
      pl.trackIds = [...new Set(patch.trackIds.map(x => String(x || '').trim()).filter(Boolean))].slice(0, MAX_PLAYLIST_TRACKS);
    }
    if (typeof patch.addTrackId === 'string' && patch.addTrackId.trim()) {
      const tid = patch.addTrackId.trim().slice(0, 64);
      if (!pl.trackIds.includes(tid) && pl.trackIds.length < MAX_PLAYLIST_TRACKS) {
        pl.trackIds.push(tid);
      }
    }
    if (typeof patch.removeTrackId === 'string' && patch.removeTrackId.trim()) {
      const tid = patch.removeTrackId.trim();
      pl.trackIds = pl.trackIds.filter(x => x !== tid);
    }
    pl.updatedAt = Date.now();
    save();
    return { ok: true, playlist: { ...pl, trackIds: [...pl.trackIds] } };
  }

  function deletePlaylist(id) {
    const idx = data.playlists.findIndex(p => p.id === id);
    if (idx < 0) return { ok: false, status: 404, error: 'Playlist not found.' };
    // Never touches any media file on disk — removes only the playlist entry in JSON store
    data.playlists.splice(idx, 1);
    save();
    return { ok: true };
  }

  function getHistory() {
    return { ...data.history };
  }

  function recordHistory(trackId, position = 0, completed = false) {
    const id = String(trackId || '').trim();
    if (!id || id.length > 64) return { ok: false, error: 'Invalid trackId.' };
    const pos = Math.max(0, Math.round((Number(position) || 0) * 10) / 10);
    data.history[id] = {
      position: completed ? 0 : pos,
      completed: Boolean(completed),
      updatedAt: Date.now(),
    };
    const keys = Object.keys(data.history);
    if (keys.length > MAX_HISTORY) {
      keys
        .sort((a, b) => (data.history[a].updatedAt || 0) - (data.history[b].updatedAt || 0))
        .slice(0, keys.length - MAX_HISTORY)
        .forEach(k => { delete data.history[k]; });
    }
    save();
    return { ok: true, entry: data.history[id] };
  }

  return {
    getFavorites,
    setFavorite,
    getPlaylists,
    createPlaylist,
    updatePlaylist,
    deletePlaylist,
    getHistory,
    recordHistory,
  };
}

module.exports = { createMusicStore };
