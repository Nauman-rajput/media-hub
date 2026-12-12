'use strict';

const path = require('node:path');
const { execFile } = require('node:child_process');

const PROBE_TIMEOUT_MS = 4000;

function fallbackMetaFromFilename(fileName) {
  const base = path.basename(String(fileName || ''), path.extname(String(fileName || ''))).trim() || 'Untitled Track';
  // Parse common "Artist - Title" naming cleanly
  const sep = base.indexOf(' - ');
  if (sep > 0 && sep < base.length - 3) {
    return {
      artist: base.slice(0, sep).trim(),
      title: base.slice(sep + 3).trim(),
      album: '',
    };
  }
  return { artist: 'Local music', title: base, album: '' };
}

function pickTag(tags, keys) {
  if (!tags || typeof tags !== 'object') return '';
  for (const k of keys) {
    for (const [tk, tv] of Object.entries(tags)) {
      if (tk.toLowerCase() === k && typeof tv === 'string' && tv.trim()) {
        return tv.trim().slice(0, 200);
      }
    }
  }
  return '';
}

function createMetadataProber({ toolManager }) {
  const cache = new Map();

  function probeFile(filePath, { name, mtimeMs = 0, size = 0, ext = '' } = {}) {
    const cacheKey = `${filePath}|${mtimeMs}|${size}`;
    if (cache.has(cacheKey)) return Promise.resolve(cache.get(cacheKey));

    const fb = fallbackMetaFromFilename(name || filePath);
    const ffprobe = toolManager.getPaths().ffprobe;
    if (!ffprobe) {
      const meta = { ...fb, duration: 0, codec: ext.toUpperCase(), hasVideo: false, hasAudio: true };
      cache.set(cacheKey, meta);
      return Promise.resolve(meta);
    }

    return new Promise(resolve => {
      execFile(
        ffprobe,
        ['-v', 'quiet', '-print_format', 'json', '-show_format', '-show_streams', filePath],
        { timeout: PROBE_TIMEOUT_MS, windowsHide: true, maxBuffer: 512 * 1024 },
        (err, stdout) => {
          if (err) {
            const meta = { ...fb, duration: 0, codec: ext.toUpperCase(), hasVideo: false, hasAudio: true };
            cache.set(cacheKey, meta);
            return resolve(meta);
          }
          try {
            const parsed = JSON.parse(stdout || '{}');
            const streams = Array.isArray(parsed.streams) ? parsed.streams : [];
            const audioStream = streams.find(s => s.codec_type === 'audio');
            // Ignore embedded cover-art MJPEG/PNG attached_pic streams when checking hasVideo
            const realVideoStream = streams.find(s => s.codec_type === 'video' && !(s.disposition && s.disposition.attached_pic));
            const fmtTags = (parsed.format && parsed.format.tags) || {};
            const streamTags = (audioStream && audioStream.tags) || {};
            const tags = { ...streamTags, ...fmtTags };

            const title = pickTag(tags, ['title']) || fb.title;
            const artist = pickTag(tags, ['artist', 'album_artist', 'author', 'composer']) || fb.artist;
            const album = pickTag(tags, ['album']) || '';
            const rawDur = Number((parsed.format && parsed.format.duration) || (audioStream && audioStream.duration) || 0);
            const duration = Number.isFinite(rawDur) && rawDur > 0 ? Math.round(rawDur * 10) / 10 : 0;
            const rawCodec = String((audioStream && audioStream.codec_name) || ext || '').toLowerCase();
            const codec = rawCodec.startsWith('pcm_')
              ? 'WAV'
              : rawCodec === 'vorbis'
                ? 'OGG'
                : (rawCodec || ext || 'AUDIO').toUpperCase().slice(0, 12);

            const meta = {
              title,
              artist,
              album,
              duration,
              codec,
              hasAudio: Boolean(audioStream),
              hasVideo: Boolean(realVideoStream),
            };
            if (cache.size > 4000) cache.clear();
            cache.set(cacheKey, meta);
            resolve(meta);
          } catch {
            const meta = { ...fb, duration: 0, codec: ext.toUpperCase(), hasVideo: false, hasAudio: true };
            cache.set(cacheKey, meta);
            resolve(meta);
          }
        }
      );
    });
  }

  return { probeFile, fallbackMetaFromFilename };
}

module.exports = { createMetadataProber, fallbackMetaFromFilename };
