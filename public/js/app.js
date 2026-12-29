'use strict';

const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const store = {
  get(k, d) { try { const v = localStorage.getItem('hub.' + k); return v === null ? d : JSON.parse(v); } catch { return d; } },
  set(k, v) { try { localStorage.setItem('hub.' + k, JSON.stringify(v)); } catch {} },
};
const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const fmt = t => {
  if (!isFinite(t) || t <= 0) return '0:00';
  t = Math.floor(t);
  const h = Math.floor(t / 3600), m = Math.floor((t % 3600) / 60), s = t % 60;
  return (h ? h + ':' + String(m).padStart(2, '0') : m) + ':' + String(s).padStart(2, '0');
};
function toast(msg) {
  let stack = $('#toastStack');
  if (!stack) {
    stack = document.createElement('div');
    stack.id = 'toastStack';
    stack.className = 'toast-stack';
    document.body.append(stack);
  }
  const t = document.createElement('div');
  t.className = 'toast';
  t.setAttribute('role', 'status');
  t.textContent = msg;
  stack.append(t);
  while (stack.children.length > 3) stack.firstElementChild.remove();
  setTimeout(() => {
    t.classList.add('is-leaving');
    setTimeout(() => t.remove(), 240);
  }, 2600);
}

const ICONS = {
  play: '<path d="M7 4.5v15l12-7.5z"/>', pause: '<path d="M8 5v14M16 5v14"/>',
  prev: '<path d="M19 20 9 12l10-8v16zM5 19V5"/>', next: '<path d="m5 4 10 8-10 8V4zM19 5v14"/>',
  download: '<path d="M12 4v11m0 0-4.5-4.5M12 15l4.5-4.5M5 19h14"/>',
  grid: '<rect x="4" y="4" width="7" height="7" rx="1.5"/><rect x="13" y="4" width="7" height="7" rx="1.5"/><rect x="4" y="13" width="7" height="7" rx="1.5"/><rect x="13" y="13" width="7" height="7" rx="1.5"/>',
  link: '<path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71"/><path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/>',
  search: '<circle cx="11" cy="11" r="7"/><path d="m21 21-4.35-4.35"/>',
  settings: '<path d="M4 6h10M18 6h2M4 12h4M12 12h8M4 18h12M20 18h0"/><circle cx="16" cy="6" r="2"/><circle cx="10" cy="12" r="2"/><circle cx="18" cy="18" r="2"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M4.93 4.93l1.41 1.41m11.32 11.32 1.41 1.41M2 12h2m16 0h2M4.93 19.07l1.41-1.41m11.32-11.32 1.41-1.41"/>',
  moon: '<path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z"/>',
  menu: '<path d="M4 6h16M4 12h16M4 18h16"/>', close: '<path d="M6 6l12 12M18 6 6 18"/>',
  film: '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M7 4v16M17 4v16M3 9h4M3 15h4M17 9h4M17 15h4"/>',
  camera: '<path d="M4 8h3l2-3h6l2 3h3v11H4z"/><circle cx="12" cy="13" r="3.5"/>',
  repeat: '<path d="M17 2l4 4-4 4"/><path d="M3 11V9a3 3 0 0 1 3-3h15M7 22l-4-4 4-4"/><path d="M21 13v2a3 3 0 0 1-3 3H3"/>',
  volume: '<path d="M4 9v6h4l5 4V5L8 9z"/><path d="M16.5 8.5a5 5 0 0 1 0 7"/>', mute: '<path d="M4 9v6h4l5 4V5L8 9z"/><path d="m17 9 5 6m0-6-5 6"/>',
  pip: '<rect x="3" y="5" width="18" height="14" rx="2"/><rect x="12" y="11" width="7" height="5" rx="1"/>',
  full: '<path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5"/>',
  heart: '<path d="M20.8 5.6a5.5 5.5 0 0 0-7.8 0L12 6.7l-1-1.1a5.5 5.5 0 0 0-7.8 7.8L12 22l8.8-8.6a5.5 5.5 0 0 0 0-7.8z"/>',
  eye: '<path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12z"/><circle cx="12" cy="12" r="3"/>',
  eyeoff: '<path d="M3 3l18 18M10.6 6.1A9.8 9.8 0 0 1 12 5c6.5 0 10 7 10 7a17 17 0 0 1-3.2 4M6.5 6.8A16.6 16.6 0 0 0 2 12s3.5 7 10 7a9.6 9.6 0 0 0 4-.9"/>',
  copy: '<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15V6a2 2 0 0 1 2-2h9"/>',
  home: '<path d="M3 11l9-7 9 7v9a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z"/>',
  pulse: '<path d="M3 12h4l3-8 4 16 3-8h4"/>',
  retry: '<path d="M3 12a9 9 0 1 0 3-6.7L3 8"/><path d="M3 3v5h5"/>',
  trash: '<path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3"/>',
  phone: '<rect x="7" y="2.5" width="10" height="19" rx="2.2"/><path d="M11 18h2"/>',
  monitor: '<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8M12 16v4"/>',
  music: '<path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/>',
  shuffle: '<path d="M16 3h5v5M4 20 21 3M21 16v5h-5M15 15l6 6M4 4l5 5"/>',
};
const icon = n => `<svg class="icon" viewBox="0 0 24 24" aria-hidden="true">${ICONS[n] || ICONS.film}</svg>`;
const paintIcons = (root = document) => $$('[data-icon]', root).forEach(el => { el.innerHTML = icon(el.dataset.icon); });

let splashActive = Boolean($('#splashScreen') && !$('#splashScreen').hidden);
let pendingPinUnlock = false;

function showPinUnlock() {
  if (splashActive) {
    pendingPinUnlock = true;
    return;
  }
  const dlg = $('#pinUnlockDialog');
  if (dlg && !dlg.open) {
    $('#unlockPinErr').hidden = true;
    $('#unlockPinInput').value = '';
    dlg.showModal();
    $('#unlockPinInput').focus();
  }
}

async function reqJson(url, opts = {}) {
  const timeoutMs = opts.timeoutMs || 0;
  let ctrl = null;
  let timer = null;
  if (timeoutMs && !opts.signal) {
    ctrl = new AbortController();
    timer = setTimeout(() => ctrl.abort(), timeoutMs);
  }
  let res;
  try {
    const { timeoutMs: _t, ...fetchOpts } = opts;
    res = await fetch(url, {
      credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json', ...(opts.headers || {}) },
      ...(ctrl ? { signal: ctrl.signal } : {}),
      ...fetchOpts,
    });
  } catch (netErr) {
    const err = new Error('Server unreachable.');
    err.offline = true;
    err.cause = netErr;
    throw err;
  } finally {
    if (timer) clearTimeout(timer);
  }
  const data = await res.json().catch(() => ({}));
  if (res.status === 401 && data.needsPin) {
    showPinUnlock();
    const err = new Error('PIN unlock required.');
    err.needsPin = true;
    throw err;
  }
  if (res.status >= 502 && res.status <= 504) {
    const err = new Error(`Server unavailable (${res.status})`);
    err.offline = true;
    throw err;
  }
  if (!res.ok) throw new Error(data.error || `Request failed (${res.status})`);
  return data;
}

$('#pinUnlockForm').addEventListener('submit', async e => {
  e.preventDefault();
  const pin = $('#unlockPinInput').value.trim();
  const errEl = $('#unlockPinErr');
  errEl.hidden = true;
  try {
    const res = await fetch('/auth', { credentials: 'same-origin', headers: { 'X-HUB-PIN': pin } });
    const data = await res.json().catch(() => ({}));
    if (!res.ok) {
      errEl.textContent = data.error || 'Invalid PIN';
      errEl.hidden = false;
      return;
    }
    $('#pinUnlockDialog').close();
    toast('Unlocked!');
    await bootData();
  } catch (err) {
    errEl.textContent = err.message;
    errEl.hidden = false;
  }
});

/* ---------- 2) REAL API ADAPTER ---------- */
const API = {
  status: () => reqJson('/api/status', { timeoutMs: 3000 }),
  tools: (refresh = false) => reqJson(`/api/tools${refresh ? '?refresh=1' : ''}`),
  audit: () => reqJson('/api/audit'),
  resolve: url => reqJson('/api/bridge/resolve', { method: 'POST', body: JSON.stringify({ url }) }),
  resolveAudio: url => reqJson('/api/bridge/resolve', { method: 'POST', body: JSON.stringify({ url, audioOnly: true }) }),
  recentStreams: () => reqJson('/api/bridge/recent'),
  syncRecentStreams: (kind, items) => reqJson('/api/bridge/recent', { method: 'POST', body: JSON.stringify({ kind, items }) }),
  clearRecentStreams: kind => reqJson(`/api/bridge/recent?kind=${encodeURIComponent(kind)}`, { method: 'DELETE', body: JSON.stringify({ kind }) }),
  musicTracks: (refresh = false) => reqJson(`/api/music/tracks${refresh ? '?refresh=1' : ''}`),
  musicFav: (trackId, action) => reqJson('/api/music/favorites', { method: 'POST', body: JSON.stringify({ trackId, action }) }),
  musicHistory: (trackId, position, completed = false) => reqJson('/api/music/history', { method: 'POST', body: JSON.stringify({ trackId, position, completed }) }),
  createPlaylist: (name, trackIds = []) => reqJson('/api/music/playlists', { method: 'POST', body: JSON.stringify({ name, trackIds }) }),
  updatePlaylist: (id, patch) => reqJson(`/api/music/playlists/${encodeURIComponent(id)}`, { method: 'PATCH', body: JSON.stringify(patch) }),
  deletePlaylist: id => reqJson(`/api/music/playlists/${encodeURIComponent(id)}`, { method: 'DELETE', body: '{}' }),
  inspect: url => reqJson('/api/dl/inspect', { method: 'POST', body: JSON.stringify({ url }) }),
  startDownload: spec => reqJson('/api/dl/jobs', { method: 'POST', body: JSON.stringify(spec) }),
  cancel: id => reqJson(`/api/dl/jobs/${encodeURIComponent(id)}/cancel`, { method: 'POST', body: '{}' }),
  retry: id => reqJson(`/api/dl/jobs/${encodeURIComponent(id)}/retry`, { method: 'POST', body: '{}' }),
  removeJob: id => reqJson(`/api/dl/jobs/${encodeURIComponent(id)}`, { method: 'DELETE', body: '{}' }),
  clearDone: () => reqJson('/api/dl/jobs/clear', { method: 'POST', body: '{}' }),
  library: () => reqJson('/api/lib/videos'),
  libInfo: id => reqJson(`/api/lib/info/${encodeURIComponent(id)}`),
  toggleFav: id => reqJson('/api/lib/favorites', { method: 'POST', body: JSON.stringify({ id }) }),
  saveProgress: (id, time, duration) => reqJson('/api/lib/history', { method: 'POST', body: JSON.stringify({ id, time, duration }) }),
  settings: () => reqJson('/api/settings'),
  saveSettings: payload => reqJson('/api/settings', { method: 'POST', body: JSON.stringify(payload) }),
  lanDevices: () => reqJson('/api/lan/devices'),
  disconnectDevice: id => reqJson(`/api/lan/devices/${encodeURIComponent(id)}`, { method: 'DELETE', body: '{}' }),
  disconnectAllDevices: () => reqJson('/api/lan/devices/clear', { method: 'POST', body: '{}' }),
  events(onMsg) {
    const es = new EventSource('/api/events');
    es.onmessage = e => { try { onMsg(JSON.parse(e.data)); } catch {} };
    return es;
  },
};

/* ---------- 3) Shell: router, nav, theme ---------- */
const VIEWS = {
  overview: ['Hub dashboard', 'Overview'],
  system: ['Tools & activity', 'System'],
  preferences: ['Make it yours', 'Settings'],
  player: ['Any link · any file', 'Player'],
  music: ['Beats · voice · vibes', 'Music'],
  downloader: ['yt-dlp & FFmpeg', 'Downloader'],
  library: ['Your local cinema', 'Library'],
};

function setNavOpen(open) {
  const next = Boolean(open);
  document.body.classList.toggle('nav-open', next);
  $('#navBackdrop').hidden = !next;
  $('#menuBtn').setAttribute('aria-expanded', String(next));
}

let currentView = 'overview';
let serverOffline = false;
let reconnectTimer = null;

function applyViewVisibility() {
  if (serverOffline) {
    $$('.view').forEach(v => { v.hidden = true; });
    if ($('#view-offline')) $('#view-offline').hidden = false;
  } else {
    if ($('#view-offline')) $('#view-offline').hidden = true;
    $$('.view').forEach(v => { v.hidden = v.id !== 'view-' + currentView; });
  }
}

function setServerOffline(offline) {
  const changed = serverOffline !== offline;
  serverOffline = offline;
  applyViewVisibility();

  if (offline) {
    if ($('#toolDot')) $('#toolDot').classList.add('bad');
    if ($('#toolText')) $('#toolText').textContent = 'Server offline';
    if ($('#headerToolDot')) $('#headerToolDot').classList.add('bad');
    if ($('#headerToolText')) $('#headerToolText').textContent = 'Server offline';
    if ($('#lanDot')) $('#lanDot').classList.add('off');
    if ($('#lanStatus')) $('#lanStatus').textContent = 'LAN: offline';
    if ($('#sidebarLanBadge')) $('#sidebarLanBadge').hidden = true;
    if ($('#sidebarLanDevices')) $('#sidebarLanDevices').hidden = true;
    if ($('#offlineStatusText')) $('#offlineStatusText').textContent = 'Offline · Auto-retrying every 5s';
    if (!reconnectTimer) {
      reconnectTimer = setInterval(() => { probeAndReconnect(false); }, 5000);
    }
  } else {
    if (reconnectTimer) { clearInterval(reconnectTimer); reconnectTimer = null; }
    if (changed) {
      toast('Connected to Media Hub');
      if (currentView === 'overview') renderOverview();
      if (currentView === 'system') renderSystem();
      if (currentView === 'preferences') renderAudit();
    }
  }
}

let probingServer = false;
async function probeAndReconnect(manual = false) {
  if (probingServer) return;
  probingServer = true;
  if (manual && $('#retryConnBtn')) $('#retryConnBtn').disabled = true;
  if ($('#offlineStatusText')) $('#offlineStatusText').textContent = 'Checking server connection…';
  try {
    const ok = await bootData();
    if (!ok && serverOffline && $('#offlineStatusText')) {
      $('#offlineStatusText').textContent = manual
        ? 'Still unreachable · Auto-retrying every 5s'
        : 'Offline · Auto-retrying every 5s';
    }
  } finally {
    probingServer = false;
    if ($('#retryConnBtn')) $('#retryConnBtn').disabled = false;
  }
}

function go(view) {
  if (!VIEWS[view]) view = 'overview';
  currentView = view;
  applyViewVisibility();
  $$('.nav-item').forEach(b => {
    const on = b.dataset.view === view;
    b.classList.toggle('active', on);
    on ? b.setAttribute('aria-current', 'page') : b.removeAttribute('aria-current');
  });
  const onSettings = view === 'preferences';
  $('#settingsBtn').classList.toggle('on', onSettings);
  onSettings ? $('#settingsBtn').setAttribute('aria-current', 'page') : $('#settingsBtn').removeAttribute('aria-current');
  $('#eyebrow').textContent = VIEWS[view][0];
  $('#pageTitle').innerHTML = esc(VIEWS[view][1]) + '<span aria-hidden="true">.</span>';
  document.title = 'Media Hub — ' + VIEWS[view][1];
  setNavOpen(false);
  if (view !== 'player' && !video.paused) video.pause();
  if (view === 'music') {
    requestAnimationFrame(resizeViz);
    startVizLoop();
  } else {
    stopVizLoop();
  }
  if (!serverOffline) {
    if (view === 'overview') renderOverview();
    if (view === 'system') renderSystem();
    if (view === 'preferences') { renderAudit(); refreshLanDevices(); refreshYoutubeCookies(); }
  }
}

$$('.nav-item').forEach(b => b.addEventListener('click', () => {
  const target = '#' + b.dataset.view;
  if (location.hash === target) setNavOpen(false);
  else location.hash = target;
}));
document.addEventListener('click', e => {
  const g = e.target.closest('[data-go]');
  if (!g) return;
  const target = '#' + g.dataset.go;
  const jumpSec = g.dataset.jumpSec;
  if (location.hash === target) setNavOpen(false);
  else location.hash = target;
  if (jumpSec) {
    setTimeout(() => {
      setActiveSubnav(jumpSec);
      document.getElementById(jumpSec)?.scrollIntoView({ behavior: 'smooth', block: 'start' });
    }, 60);
  }
});
$('.brand').addEventListener('click', () => setNavOpen(false));
addEventListener('hashchange', () => go(location.hash.slice(1)));
$('#menuBtn').addEventListener('click', () => setNavOpen(!document.body.classList.contains('nav-open')));
$('#navCloseBtn').addEventListener('click', () => { setNavOpen(false); $('#menuBtn').focus(); });
$('#navBackdrop').addEventListener('click', () => setNavOpen(false));
addEventListener('keydown', e => {
  if (e.key === 'Escape' && document.body.classList.contains('nav-open')) {
    setNavOpen(false);
    $('#menuBtn').focus();
  }
});
matchMedia('(min-width: 861px)').addEventListener('change', e => {
  if (e.matches && document.body.classList.contains('nav-open')) setNavOpen(false);
});

function setTheme(t) {
  document.documentElement.dataset.theme = t;
  store.set('theme', t);
  const nextIcon = t === 'dark' ? 'sun' : 'moon';
  const nextLabel = t === 'dark' ? 'Switch to light theme' : 'Switch to dark theme';
  $('#themeBtn').dataset.icon = nextIcon;
  $('#themeBtn').innerHTML = icon(nextIcon);
  $('#themeBtn').setAttribute('aria-label', nextLabel);
  $('#themeBtn').setAttribute('title', nextLabel);
  $('#optLight').checked = t === 'light';
  $('meta[name=theme-color]').content = t === 'dark' ? '#0b1018' : '#eef1f6';
}
$('#themeBtn').addEventListener('click', () => setTheme(document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark'));

/* ---------- 4) Player (Media-Bridge style + MSE Segmented ABR) ---------- */
const video = $('#video');
const theater = $('#theater');
const rawRecent = store.get('recent', []);
const recent = [];
for (const item of rawRecent) {
  if (item?.url && !recent.some(x => x.url === item.url)) recent.push(item);
}
if (recent.length !== rawRecent.length) store.set('recent', recent);
let activeMedia = null;
let pendingResumeSec = 0;
let pendingSeek = null;
let lastHistorySave = 0;
let isSeeking = false;
let hideControlsTimer = null;
let activeSubUrl = null;

// Adaptive Bitrate Streaming (MSE + aligned 2s fMP4 segments, dB/dt = C/R - 1)
const ABR_SEG_LEN = 2;
const ABR_TARGET_BUFFER = 10;   // Keep ~8-10s buffered ahead of playback
const ABR_PANIC_BUFFER = 2.5;
const ABR_LOW_BUFFER = 4.5;
const ABR_HIGH_BUFFER = 8.5;
const ABR_LADDER = ['360', '480', '720', '1080'];
const ABR_NOMINAL_BPS = { '360': 900_000, '480': 1_650_000, '720': 3_200_000, '1080': 5_800_000 };
const MSE_SUPPORTED = typeof MediaSource !== 'undefined'
  && typeof MediaSource.isTypeSupported === 'function'
  && MediaSource.isTypeSupported('video/mp4; codecs="avc1.4d401f, mp4a.40.2"');

let abrState = null;
let abrForceFallback = false;
let autoQuality = '720';
let autoCeiling = 'original';
let pendingQualityLabel = null;
let pendingAbrQualityTarget = null;
let qualityNoticeTimer = null;

function abrLadderForCurrent() {
  const h = activeMedia?.height || video.videoHeight || 0;
  if (h > 0 && h <= 360) return ['360'];
  if (h > 0 && h <= 480) return ['360', '480'];
  if (h > 0 && h <= 720) return ['360', '480', '720'];
  return ABR_LADDER;
}

function clampToAbrLadder(q) {
  const ladder = abrLadderForCurrent();
  if (ladder.includes(q)) return q;
  if (q === 'original') return ladder[ladder.length - 1];
  const n = Number(q) || 720;
  return ladder.filter(item => Number(item) <= n).pop() || ladder[0];
}

function pickAutoQuality() {
  const conn = navigator.connection;
  const isLan = !['localhost', '127.0.0.1'].includes(location.hostname);
  if (conn) {
    if (conn.saveData) return clampToAbrLadder((conn.effectiveType === '2g' || conn.effectiveType === 'slow-2g') ? '360' : '480');
    if (conn.effectiveType === '2g' || conn.effectiveType === 'slow-2g') return clampToAbrLadder('360');
    if (conn.effectiveType === '3g' || (typeof conn.downlink === 'number' && conn.downlink > 0 && conn.downlink < 2.5)) return clampToAbrLadder('480');
    if (isLan && typeof conn.downlink === 'number' && conn.downlink > 0 && conn.downlink < 6) return clampToAbrLadder('720');
  }
  return clampToAbrLadder(isLan ? '720' : '1080');
}

function activeQualityValue() {
  const sel = $('#quality').value;
  if (sel === 'auto') return isAbrMode() ? clampToAbrLadder(autoQuality) : (activeMedia?.autoQ || pickAutoQuality());
  return sel;
}

function isAbrMode() {
  if (!MSE_SUPPORTED || !activeMedia || activeMedia.isLive || abrForceFallback) return false;
  if (activeMedia.type !== 'bridge' && activeMedia.type !== 'lib') return false;
  const sel = $('#quality').value;
  if (sel === 'original') return false;
  const q = sel === 'auto' ? clampToAbrLadder(autoQuality) : sel;
  return ABR_LADDER.includes(q);
}

function abrEndpointFor(media) {
  if (!media) return '';
  return media.type === 'lib'
    ? `/api/lib/abr/${media.id}/segment`
    : `/api/bridge/abr/${media.id}/segment`;
}

function buildNowLabel() {
  if (!activeMedia) return 'Ready to stream';
  const prefix = activeMedia.type === 'lib' ? 'Library' : 'Streaming';
  if (activeMedia.isLive) return `${prefix} · LIVE`;
  const sel = $('#quality').value;
  const q = activeQualityValue();
  if (isAbrMode()) {
    return sel === 'auto' ? `${prefix} · ABR Auto (${q}p)` : `${prefix} · ABR ${q}p`;
  }
  if (sel === 'original') return `${prefix} · Original`;
  return sel === 'auto' ? `${prefix} · ${q}p (Auto)` : `${prefix} · ${q}p`;
}

function syncNowLabel() {
  if (!activeMedia) return;
  $('#nowLabel').textContent = buildNowLabel();
  const c = $('#codecChip');
  if (isAbrMode()) {
    c.hidden = false;
    c.textContent = `MSE · ${activeQualityValue()}p`;
  } else if (activeMedia.codec) {
    c.hidden = false;
    c.textContent = activeMedia.codec;
  }
}

function effectiveDuration() {
  if (activeMedia?.knownDuration > 0) {
    if (isAbrMode() || isPipedStream() || !isFinite(video.duration) || !video.duration || video.duration < activeMedia.knownDuration * 0.9) {
      return activeMedia.knownDuration;
    }
  }
  return isFinite(video.duration) && video.duration > 0 ? video.duration : 0;
}

function effectiveCurrentTime() {
  if (pendingSeek !== null) return pendingSeek;
  return (activeMedia?.offsetSec || 0) + (video.currentTime || 0);
}

function bufferedAhead() {
  const t = video.currentTime || 0;
  for (let i = 0; i < video.buffered.length; i++) {
    if (video.buffered.start(i) <= t + 0.5 && video.buffered.end(i) > t) {
      return video.buffered.end(i) - t;
    }
  }
  return 0;
}

function bufferedRangeAt(t) {
  for (let i = 0; i < video.buffered.length; i++) {
    if (video.buffered.start(i) <= t + 0.05 && video.buffered.end(i) > t) {
      return [video.buffered.start(i), video.buffered.end(i)];
    }
  }
  return null;
}

function isPipedStream() {
  if (isAbrMode() || abrState) return false;
  return Boolean(video.src && (video.src.includes('/api/bridge/stream/') || video.src.includes('/api/lib/stream/')));
}

let loopEnabled = false;
function syncNativeLoop() {
  // Keep native video.loop disabled for MSE ABR and piped streams so `ended` always fires cleanly
  // and our loop handler can restart seamlessly even if early MSE segments were evicted.
  video.loop = loopEnabled && !abrState && !isAbrMode() && !isPipedStream();
}

function teardownAbr() {
  if (!abrState) return;
  abrState.aborted = true;
  abrState.abortCtrl?.abort();
  if (abrState.objectUrl) {
    try { URL.revokeObjectURL(abrState.objectUrl); } catch {}
  }
  abrState = null;
  pendingAbrQualityTarget = null;
}

function enqueueSbOp(state, fn) {
  state.queue = state.queue.then(async () => {
    if (state.aborted || !state.mediaSource || state.mediaSource.readyState !== 'open') return;
    await fn();
  });
  return state.queue;
}

function waitSourceBufferUpdate(sb) {
  if (!sb.updating) return Promise.resolve();
  return new Promise(resolve => sb.addEventListener('updateend', resolve, { once: true }));
}

function stepQualityUp(from) {
  const ladder = abrLadderForCurrent();
  const cur = clampToAbrLadder(from);
  const idx = ladder.indexOf(cur);
  if (idx < 0 || idx >= ladder.length - 1) return null;
  const candidate = ladder[idx + 1];
  if (autoCeiling !== 'original' && ladder.includes(autoCeiling) && ladder.indexOf(candidate) > ladder.indexOf(autoCeiling)) return null;
  return candidate;
}

function evaluateAbrDecision(state, q, bytes, elapsedMs) {
  const durSec = Math.max(0.05, elapsedMs / 1000);
  const sampleC = Math.min(60_000_000, (bytes * 8) / durSec);
  state.ewmaC = state.ewmaC ? (state.ewmaC * 0.65 + sampleC * 0.35) : sampleC;
  const sampleR = (bytes * 8) / ABR_SEG_LEN;
  state.measuredR[q] = state.measuredR[q] ? (state.measuredR[q] * 0.6 + sampleR * 0.4) : sampleR;
  if ($('#quality').value !== 'auto') return null;

  const ladder = abrLadderForCurrent();
  const cur = clampToAbrLadder(autoQuality);
  const C = state.ewmaC;
  const R = state.measuredR[cur] || ABR_NOMINAL_BPS[cur] || 2_500_000;
  const B = bufferedAhead();
  const dBdt = (C / Math.max(100_000, R)) - 1;
  const now = Date.now();
  const warm = state.lastAppendedSeg >= 2;

  if (((warm && B < ABR_PANIC_BUFFER) || (B < ABR_LOW_BUFFER && dBdt < 0.08)) && now - state.lastSwitchAt >= 4000) {
    const curIdx = ladder.indexOf(cur);
    let chosen = null;
    for (let i = curIdx - 1; i >= 0; i--) {
      const cand = ladder[i];
      const estR = state.measuredR[cand] || ABR_NOMINAL_BPS[cand] || 1_000_000;
      if (estR <= C * 0.85) { chosen = cand; break; }
    }
    if (!chosen && curIdx > 0) chosen = ladder[curIdx - 1];
    if (chosen && chosen !== cur) {
      if (state.lastStepUpAt && now - state.lastStepUpAt < 25000) autoCeiling = chosen;
      state.lastSwitchAt = now;
      autoQuality = chosen;
      syncNowLabel();
      showQualityNotice(`ABR Auto → ${chosen}p`, true, 2600);
      toast(`ABR: Auto → ${chosen}p`);
      return chosen;
    }
  } else if (B >= ABR_HIGH_BUFFER && dBdt >= 0.35 && now - state.lastSwitchAt >= 12000) {
    const up = stepQualityUp(cur);
    if (up) {
      const upR = state.measuredR[up] || ABR_NOMINAL_BPS[up] || 4_000_000;
      if (C >= upR * 1.3) {
        state.lastSwitchAt = now;
        state.lastStepUpAt = now;
        autoQuality = up;
        syncNowLabel();
        showQualityNotice(`ABR Auto → ${up}p`, true, 2600);
        toast(`ABR: Auto → ${up}p`);
        return up;
      }
    }
  }
  return null;
}

async function appendAbrSegment(state, res, bytes, q) {
  const mime = res.headers.get('X-ABR-Mime') || 'video/mp4; codecs="avc1.4d401f, mp4a.40.2"';
  const producerStart = Number(res.headers.get('X-ABR-Producer-Start') || 0);
  const segIndex = Number(res.headers.get('X-ABR-Segment') || 0);
  const isEof = res.headers.get('X-ABR-EOF') === '1';

  await enqueueSbOp(state, async () => {
    if (!state.sb) {
      if (!MediaSource.isTypeSupported(mime)) throw new Error('Unsupported MSE codec: ' + mime);
      state.sb = state.mediaSource.addSourceBuffer(mime);
      state.sb.mode = 'segments';
    }
    const sb = state.sb;
    await waitSourceBufferUpdate(sb);

    // Keep MSE buffer lean behind playhead
    if (video.currentTime > 30 && video.buffered.length) {
      const clearTo = Math.floor(video.currentTime - 20);
      if (clearTo > video.buffered.start(0) + 2) {
        try {
          sb.remove(0, clearTo);
          await waitSourceBufferUpdate(sb);
        } catch {}
      }
    }

    if (state.lastProducerStart !== producerStart || state.lastProducerQuality !== q) {
      try { sb.timestampOffset = producerStart; } catch {}
      state.lastProducerStart = producerStart;
      state.lastProducerQuality = q;
    }

    try {
      sb.appendBuffer(bytes);
      await waitSourceBufferUpdate(sb);
    } catch (err) {
      if (err.name === 'QuotaExceededError' && video.currentTime > 12) {
        sb.remove(0, Math.max(0, video.currentTime - 10));
        await waitSourceBufferUpdate(sb);
        sb.appendBuffer(bytes);
        await waitSourceBufferUpdate(sb);
      } else {
        throw err;
      }
    }

    if (state.pendingSeekTarget !== null) {
      let target = state.pendingSeekTarget;
      // If keyframe-aligned segment starts slightly after target, snap to buffered start so playback doesn't stall
      if (video.buffered.length) {
        const range = bufferedRangeAt(target);
        if (!range) {
          for (let i = 0; i < video.buffered.length; i++) {
            const s = video.buffered.start(i), e = video.buffered.end(i);
            if (s >= target - 0.5 && s <= target + ABR_SEG_LEN + 1) {
              target = Math.min(e - 0.1, s + 0.05);
              break;
            }
          }
        }
      }
      if (Math.abs((video.currentTime || 0) - target) > 0.2) {
        try { video.currentTime = target; } catch {}
      }
      state.pendingSeekTarget = null;
      pendingSeek = null;
    } else if (pendingSeek !== null) {
      pendingSeek = null;
    }

    if (isEof) {
      state.eof = true;
      if (state.mediaSource.readyState === 'open' && !sb.updating) {
        try { state.mediaSource.endOfStream(); } catch {}
      }
    }
    state.lastAppendedSeg = segIndex;

    if (pendingAbrQualityTarget && pendingAbrQualityTarget.q === q) {
      const doneLabel = pendingAbrQualityTarget.label;
      pendingAbrQualityTarget = null;
      pendingQualityLabel = null;
      syncNowLabel();
      showQualityNotice(`✓ Quality changed to ${doneLabel}`, true, 3200);
      toast(`Quality changed to ${doneLabel}`);
    }
    updateBufferedBar();
  });
}

async function pumpAbr(state) {
  if (!state || state.aborted || state.pumping || state.eof || !activeMedia || state !== abrState) return;
  if (!state.mediaSource || state.mediaSource.readyState !== 'open') return;
  state.pumping = true;
  const epoch = state.epoch;
  try {
    while (!state.aborted && state === abrState && state.epoch === epoch && !state.eof) {
      const cursorSec = state.nextSeg * ABR_SEG_LEN;
      const aheadFromPlay = bufferedAhead();
      const targetCursor = Math.max(video.currentTime || 0, state.pendingSeekTarget ?? 0);
      if (cursorSec - targetCursor >= ABR_TARGET_BUFFER && aheadFromPlay >= ABR_TARGET_BUFFER - 1.5) break;
      if (activeMedia.knownDuration > 0 && cursorSec >= activeMedia.knownDuration + 0.5) {
        state.eof = true;
        await enqueueSbOp(state, async () => {
          if (state.mediaSource.readyState === 'open' && (!state.sb || !state.sb.updating)) {
            try { state.mediaSource.endOfStream(); } catch {}
          }
        });
        break;
      }

      const q = activeQualityValue();
      const needInit = !state.sb || state.lastProducerQuality !== q || state.needInitNext;
      const ctrl = new AbortController();
      state.abortCtrl = ctrl;
      const startedAt = performance.now();
      const endpoint = abrEndpointFor(activeMedia);
      const res = await fetch(
        `${endpoint}?sid=${encodeURIComponent(state.sid)}&seg=${state.nextSeg}&q=${encodeURIComponent(q)}&init=${needInit ? '1' : '0'}`,
        { credentials: 'same-origin', cache: 'no-store', signal: ctrl.signal }
      );
      if (state.aborted || state !== abrState || state.epoch !== epoch) break;
      if (res.status === 401) { showPinUnlock(); return; }
      if (res.status === 204) {
        state.eof = true;
        await enqueueSbOp(state, async () => {
          if (state.mediaSource.readyState === 'open' && (!state.sb || !state.sb.updating)) {
            try { state.mediaSource.endOfStream(); } catch {}
          }
        });
        break;
      }
      if (!res.ok) {
        let msg = 'Unable to stream ABR segment.';
        try { const errJson = await res.json(); msg = errJson.error || msg; } catch {}
        throw new Error(msg);
      }

      const buf = await res.arrayBuffer();
      const elapsedMs = performance.now() - startedAt;
      if (state.aborted || state !== abrState || state.epoch !== epoch) break;
      state.needInitNext = false;

      await appendAbrSegment(state, res, buf, q);
      if (state.aborted || state !== abrState || state.epoch !== epoch) break;

      state.nextSeg++;
      setBusy(false);
      evaluateAbrDecision(state, q, buf.byteLength, elapsedMs);
    }
  } catch (error) {
    if (error.name === 'AbortError' || state.aborted || state !== abrState || state.epoch !== epoch) return;
    const at = Math.floor(effectiveCurrentTime());
    const resume = !video.paused;
    abrForceFallback = true;
    teardownAbr();
    startMediaPlayback(at, resume);
  } finally {
    if (state === abrState) state.pumping = false;
  }
}

function switchAbrQualitySeamless() {
  const state = abrState;
  if (!state || state.aborted) return;
  const nowPos = effectiveCurrentTime();
  const range = bufferedRangeAt(nowPos);
  const nextBoundary = (Math.floor(nowPos / ABR_SEG_LEN) + 1) * ABR_SEG_LEN;
  let targetSeg;
  let needSeek = false;
  if (range && range[1] >= nextBoundary) {
    const safeEndSeg = Math.floor(range[1] / ABR_SEG_LEN);
    targetSeg = Math.min(Math.ceil((nowPos + 2) / ABR_SEG_LEN), safeEndSeg);
  } else {
    targetSeg = Math.max(0, Math.floor(nowPos / ABR_SEG_LEN));
    needSeek = true;
  }
  const cutoff = targetSeg * ABR_SEG_LEN;
  state.epoch++;
  state.abortCtrl?.abort();
  state.pumping = false;
  state.eof = false;
  state.needInitNext = true;
  state.nextSeg = targetSeg;
  state.lastProducerQuality = null;
  if (needSeek) {
    state.pendingSeekTarget = nowPos;
    pendingSeek = nowPos;
  }
  enqueueSbOp(state, async () => {
    if (!state.sb) return;
    await waitSourceBufferUpdate(state.sb);
    try {
      state.sb.remove(cutoff, Infinity);
      await waitSourceBufferUpdate(state.sb);
    } catch {}
    updateBufferedBar();
  }).then(() => {
    if (!state.aborted && state === abrState) pumpAbr(state);
  });
}

function startAbrPlayback(at = 0, autoplay = true) {
  teardownAbr();
  activeMedia.offsetSec = 0;
  pendingResumeSec = 0;
  pendingSeek = at > 0 ? at : null;
  $('#seek').value = 0;
  $('#seek').style.setProperty('--fill', '0%');
  $('#bufferedBar').style.left = '0%';
  $('#bufferedBar').style.width = '0%';
  $('#elapsed').textContent = fmt(at);
  $('#duration').textContent = fmt(activeMedia.knownDuration || 0);
  setBusy(true, 'Buffering adaptive stream…');
  nowPlaying(activeMedia.title, buildNowLabel(), `MSE · ${activeQualityValue()}p`);

  const ms = new MediaSource();
  const objectUrl = URL.createObjectURL(ms);
  const state = {
    sid: Math.random().toString(36).slice(2, 10),
    mediaSource: ms,
    objectUrl,
    sb: null,
    epoch: 0,
    nextSeg: Math.max(0, Math.floor(at / ABR_SEG_LEN)),
    lastProducerStart: null,
    lastProducerQuality: null,
    lastAppendedSeg: -1,
    pendingSeekTarget: at > 0 ? at : null,
    needInitNext: true,
    pumping: false,
    eof: false,
    aborted: false,
    abortCtrl: null,
    queue: Promise.resolve(),
    ewmaC: 0,
    measuredR: {},
    lastSwitchAt: 0,
    lastStepUpAt: 0,
  };
  abrState = state;

  ms.addEventListener('sourceopen', () => {
    if (state.aborted || state !== abrState) return;
    if (activeMedia?.knownDuration > 0) {
      try { ms.duration = activeMedia.knownDuration; } catch {}
    }
    pumpAbr(state);
  }, { once: true });

  video.src = objectUrl;
  syncNativeLoop();
  video.playbackRate = +$('#speed').value || 1;
  if (autoplay) video.play().catch(() => {});
  showControlsTemporarily();
}

function startMediaPlayback(at = 0, autoplay = true) {
  if (!activeMedia) return;
  at = Math.max(0, Math.floor(Number(at) || 0));
  const dur = effectiveDuration();
  if (dur > 0 && at >= dur - 1) at = 0;

  if (isAbrMode()) {
    startAbrPlayback(at, autoplay);
    return;
  }

  teardownAbr();
  const val = $('#quality').value;
  if (activeMedia.type === 'bridge') {
    if (val === 'original' && activeMedia.directPlayable) {
      activeMedia.offsetSec = 0;
      loadVideo(`/api/bridge/media/${activeMedia.id}`, activeMedia.title, 'Streaming · Original', activeMedia.codec, at, autoplay);
    } else if (val === 'auto' && activeMedia.directPlayable) {
      activeMedia.offsetSec = 0;
      loadVideo(activeMedia.streamUrl, activeMedia.title, 'Streaming · Auto', activeMedia.codec, at, autoplay);
    } else {
      const q = val === 'auto' ? (activeMedia.autoQ || pickAutoQuality()) : val;
      activeMedia.offsetSec = at;
      const lbl = val === 'auto' ? `${q}p (Auto)` : (val === 'original' ? 'Original' : `${q}p`);
      loadVideo(`/api/bridge/stream/${activeMedia.id}?q=${q}&t=${at}&r=${Date.now()}`, activeMedia.title, `Streaming · ${lbl}`, activeMedia.codec, 0, autoplay);
    }
  } else if (activeMedia.type === 'lib') {
    if (val === 'auto' || val === 'original') {
      activeMedia.offsetSec = 0;
      loadVideo(activeMedia.streamUrl, activeMedia.title, `Library · ${val === 'original' ? 'Original' : 'Auto'}`, activeMedia.codec || '', at, autoplay);
    } else {
      activeMedia.offsetSec = at;
      loadVideo(`/api/lib/stream/${activeMedia.id}?q=${val}&t=${at}&r=${Date.now()}`, activeMedia.title, `Library · ${val}p`, 'FFmpeg', 0, autoplay);
    }
  }
}

function seekTo(targetSec) {
  const dur = effectiveDuration();
  const target = dur > 0 ? Math.max(0, Math.min(dur - 0.5, targetSec)) : Math.max(0, targetSec);

  if (abrState && isAbrMode()) {
    const state = abrState;
    const range = bufferedRangeAt(target);
    if (range) {
      pendingSeek = null;
      state.pendingSeekTarget = null;
      video.currentTime = target;
      if (range[1] - target < ABR_TARGET_BUFFER - 1 && !state.eof) {
        state.nextSeg = Math.max(0, Math.floor(range[1] / ABR_SEG_LEN));
        pumpAbr(state);
      }
    } else if (!state.mediaSource || state.mediaSource.readyState !== 'open') {
      startAbrPlayback(target, !video.paused);
    } else {
      state.epoch++;
      state.abortCtrl?.abort();
      state.pumping = true;
      state.eof = false;
      state.needInitNext = true;
      state.pendingSeekTarget = target;
      pendingSeek = target;
      state.nextSeg = Math.max(0, Math.floor(target / ABR_SEG_LEN));
      setBusy(true, 'Seeking…');
      try { video.currentTime = target; } catch {}
      state.pumping = false;
      pumpAbr(state);
    }
    showControlsTemporarily();
    return;
  }

  if (isPipedStream() && activeMedia) {
    startMediaPlayback(Math.floor(target), !video.paused);
  } else if (isFinite(video.duration) && video.duration > 0) {
    video.currentTime = target;
  }
}

function showControlsTemporarily() {
  theater.classList.remove('controls-hidden');
  clearTimeout(hideControlsTimer);
  if (!video.paused && !theater.classList.contains('is-idle')) {
    hideControlsTimer = setTimeout(() => {
      if (!video.paused && !isSeeking) theater.classList.add('controls-hidden');
    }, 2800);
  }
}
theater.addEventListener('mousemove', showControlsTemporarily);
theater.addEventListener('touchstart', showControlsTemporarily, { passive: true });
$('#deck').addEventListener('mouseenter', () => clearTimeout(hideControlsTimer));
$('#deck').addEventListener('mouseleave', showControlsTemporarily);

function renderRecent() {
  const box = $('#recent');
  $('#clearRecent').disabled = recent.length === 0;
  box.innerHTML = recent.length
    ? recent.map((r, i) => `<button type="button" class="recent-card" data-i="${i}" title="${esc(r.title)}">
        <span class="recent-badge" style="--h:${(i * 61) % 360}">${icon('play')}</span>
        <span class="recent-copy"><b>${esc(r.title)}</b><span class="muted">${esc(r.host || '')}</span></span>
      </button>`).join('')
    : '<p class="muted">Streams you open will appear here.</p>';
  $$('.recent-card', box).forEach(p => p.addEventListener('click', () => {
    $('#streamUrl').value = recent[p.dataset.i].url;
    $('#streamForm').requestSubmit();
  }));
}

function setBusy(on, text) { $('#busy').hidden = !on; if (text) $('#busyText').textContent = text; }
function nowPlaying(title, label, codec) {
  theater.classList.remove('is-idle');
  $('#nowTitle').textContent = title;
  $('#nowLabel').textContent = label;
  $('#welcome').hidden = true;
  $('#replayOverlay').hidden = true;
  $('#playerError').hidden = true;
  $('#closePlayerBtn').hidden = false;
  const isLib = activeMedia?.type === 'lib' && videos.length > 1;
  $('#prevBtn').hidden = !isLib;
  $('#nextBtn').hidden = !isLib;
  const c = $('#codecChip');
  c.hidden = !codec;
  c.textContent = codec || '';
}
function loadVideo(src, title, label, codec, resumeSec = 0, autoplay = true) {
  pendingResumeSec = resumeSec;
  pendingSeek = null;
  $('#seek').value = 0;
  $('#seek').style.setProperty('--fill', '0%');
  $('#bufferedBar').style.left = '0%';
  $('#bufferedBar').style.width = '0%';
  $('#elapsed').textContent = fmt(activeMedia?.offsetSec || resumeSec || 0);
  $('#duration').textContent = fmt(activeMedia?.knownDuration || 0);
  video.src = src;
  syncNativeLoop();
  video.playbackRate = +$('#speed').value || 1;
  nowPlaying(title, label, codec);
  if (autoplay) video.play().catch(() => {});
  showControlsTemporarily();
}

function closePlayer() {
  teardownAbr();
  pendingSeek = null;
  pendingResumeSec = 0;
  pendingQualityLabel = null;
  pendingAbrQualityTarget = null;
  $('#qualityNotice').hidden = true;
  video.pause();
  video.removeAttribute('src');
  video.load();
  activeMedia = null;
  theater.classList.add('is-idle');
  theater.classList.remove('controls-hidden');
  $('#welcome').hidden = false;
  $('#replayOverlay').hidden = true;
  $('#playerError').hidden = true;
  $('#closePlayerBtn').hidden = true;
  $('#prevBtn').hidden = true;
  $('#nextBtn').hidden = true;
  $('#codecChip').hidden = true;
  $('#nowLabel').textContent = 'Ready to stream';
  $('#nowTitle').textContent = 'Paste a link above to start watching';
  $('#playBtn').innerHTML = icon('play');
  $('#quality').value = 'auto';
  $('#seekTooltip').hidden = true;
  $('#elapsed').textContent = '0:00';
  $('#duration').textContent = '0:00';
  $('#seek').value = 0;
  $('#seek').style.setProperty('--fill', '0%');
  $('#bufferedBar').style.left = '0%';
  $('#bufferedBar').style.width = '0%';
}
$('#closePlayerBtn').addEventListener('click', closePlayer);

$('#streamForm').addEventListener('submit', async e => {
  e.preventDefault();
  const url = $('#streamUrl').value.trim();
  setBusy(true, 'Resolving stream…');
  $('#playerError').hidden = true;
  try {
    const r = await API.resolve(url);
    abrForceFallback = false;
    autoCeiling = 'original';
    activeMedia = {
      type: 'bridge',
      id: r.id,
      streamUrl: r.streamUrl,
      compatUrl: r.compatUrl,
      directPlayable: Boolean(r.directPlayable),
      isLive: Boolean(r.isLive),
      width: Number(r.width) || 0,
      height: Number(r.height) || 0,
      autoQ: '720',
      title: r.title,
      codec: r.codec,
      knownDuration: Number(r.duration) || 0,
      offsetSec: 0,
    };
    autoQuality = pickAutoQuality();
    activeMedia.autoQ = autoQuality;
    const prevIdx = recent.findIndex(x => x.url === url);
    if (prevIdx >= 0) recent.splice(prevIdx, 1);
    recent.unshift({ url, title: r.title, host: new URL(url).hostname, duration: Number(r.duration) || 0, playedAt: Date.now() });
    recent.splice(16);
    store.set('recent', recent);
    renderRecent();
    if (!$('#view-overview').hidden) renderOverview();

    startMediaPlayback(0, true);
    toast(isAbrMode() ? `Adaptive stream ready (${activeQualityValue()}p)` : 'Stream ready');
  } catch (err) {
    toast(err.message);
    setBusy(false);
  }
});

function showQualityNotice(text, done = false, ms = 0) {
  const el = $('#qualityNotice');
  el.textContent = text;
  el.classList.toggle('done', done);
  el.hidden = false;
  clearTimeout(qualityNoticeTimer);
  if (ms) qualityNoticeTimer = setTimeout(() => { el.hidden = true; }, ms);
}
video.addEventListener('playing', () => {
  if (pendingQualityLabel && !pendingAbrQualityTarget) {
    const label = pendingQualityLabel;
    pendingQualityLabel = null;
    showQualityNotice(`✓ Quality changed to ${label}`, true, 3000);
    toast(`Quality changed to ${label}`);
  }
});

$('#quality').addEventListener('change', e => {
  if (!activeMedia) return;
  const val = e.target.value;
  if (val === 'auto') {
    autoCeiling = 'original';
    autoQuality = pickAutoQuality();
    activeMedia.autoQ = autoQuality;
  }
  const prevAbr = Boolean(abrState);
  const nextAbr = isAbrMode();
  const nextQ = activeQualityValue();
  const labelQ = val === 'auto' ? `Auto (${nextQ}p)` : (val === 'original' ? 'Original' : `${val}p`);

  if (isFinite(video.duration) && video.duration > 0 && !activeMedia.knownDuration) {
    activeMedia.knownDuration = video.duration;
  }

  if (prevAbr && nextAbr) {
    // Seamless ABR quality switch: current buffer keeps playing while next aligned segment loads!
    pendingQualityLabel = null;
    pendingAbrQualityTarget = { q: nextQ, label: labelQ };
    showQualityNotice(`Switching quality to ${labelQ}…`);
    syncNowLabel();
    switchAbrQualitySeamless();
  } else {
    // Switching between ABR and Original (or non-MSE fallback)
    pendingAbrQualityTarget = null;
    pendingQualityLabel = labelQ;
    showQualityNotice(`Switching quality to ${labelQ}…`);
    const at = Math.floor(effectiveCurrentTime());
    const wasPlaying = !video.paused && !video.ended;
    startMediaPlayback(at, wasPlaying);
  }
});

$('#prevBtn').addEventListener('click', () => {
  if (activeMedia?.type !== 'lib' || videos.length < 2) return;
  const idx = videos.findIndex(v => v.id === activeMedia.id);
  playLibraryItem(videos[(idx - 1 + videos.length) % videos.length]);
});
$('#nextBtn').addEventListener('click', () => {
  if (activeMedia?.type !== 'lib' || videos.length < 2) return;
  const idx = videos.findIndex(v => v.id === activeMedia.id);
  playLibraryItem(videos[(idx + 1) % videos.length]);
});

$('#replayBtn').addEventListener('click', () => {
  $('#replayOverlay').hidden = true;
  if (activeMedia && (isAbrMode() || abrState || isPipedStream())) {
    startMediaPlayback(0, true);
  } else {
    video.currentTime = 0;
    video.play().catch(() => {});
  }
});
$('#retryCompatBtn').addEventListener('click', () => {
  if (!activeMedia?.compatUrl) return;
  $('#playerError').hidden = true;
  abrForceFallback = true;
  teardownAbr();
  $('#quality').value = '720';
  const at = Math.floor(effectiveCurrentTime());
  activeMedia.offsetSec = at;
  loadVideo(`${activeMedia.compatUrl}${activeMedia.compatUrl.includes('?') ? '&' : '?'}t=${at}`, activeMedia.title, 'Compatible mode (720p)', 'FFmpeg');
});

// Subtitles (SRT -> VTT)
$('#subBtn').addEventListener('click', () => {
  if ($('#subBtn').classList.contains('on')) {
    video.querySelectorAll('track').forEach(t => t.remove());
    $('#subBtn').classList.remove('on');
    toast('Subtitles removed');
  } else {
    $('#subInput').click();
  }
});
$('#subInput').addEventListener('change', e => {
  const file = e.target.files[0];
  if (!file) return;
  const reader = new FileReader();
  reader.onload = () => {
    let txt = String(reader.result || '');
    if (file.name.toLowerCase().endsWith('.srt')) {
      txt = 'WEBVTT\n\n' + txt.replace(/\r+/g, '').replace(/(\d{2}:\d{2}:\d{2}),(\d{3})/g, '$1.$2');
    }
    if (activeSubUrl) URL.revokeObjectURL(activeSubUrl);
    activeSubUrl = URL.createObjectURL(new Blob([txt], { type: 'text/vtt' }));
    video.querySelectorAll('track').forEach(t => t.remove());
    const tr = document.createElement('track');
    tr.kind = 'subtitles'; tr.label = file.name; tr.src = activeSubUrl; tr.default = true;
    video.appendChild(tr);
    $('#subBtn').classList.add('on');
    toast('Subtitles loaded');
  };
  reader.readAsText(file);
  e.target.value = '';
});

$('#pasteBtn').addEventListener('click', async () => { try { $('#streamUrl').value = (await navigator.clipboard.readText()).trim(); } catch { toast('Clipboard blocked — paste manually'); } });
$('#fileBtn').addEventListener('click', () => $('#fileInput').click());
$('#fileInput').addEventListener('change', e => {
  const f = e.target.files[0];
  if (f) { teardownAbr(); activeMedia = null; loadVideo(URL.createObjectURL(f), f.name.replace(/\.[^.]+$/, ''), 'Local file', ''); }
});
$('#clearRecent').addEventListener('click', () => {
  recent.length = 0;
  store.set('recent', recent);
  renderRecent();
  if (!$('#view-overview').hidden) renderOverview();
  API.clearRecentStreams('video').catch(() => {});
});
$('#playBtn').addEventListener('click', () => video.paused ? video.play().catch(() => {}) : video.pause());
video.addEventListener('click', () => $('#playBtn').click());
video.addEventListener('dblclick', () => $('#fsBtn').click());
video.addEventListener('play', () => {
  if (typeof pauseMusicPlayback === 'function') pauseMusicPlayback();
  $('#playBtn').innerHTML = icon('pause');
  $('#replayOverlay').hidden = true;
  $('#playerError').hidden = true;
  showControlsTemporarily();
});
video.addEventListener('pause', () => {
  $('#playBtn').innerHTML = icon('play');
  if ($('#busyText').textContent === 'Buffering…') setBusy(false);
  theater.classList.remove('controls-hidden');
  clearTimeout(hideControlsTimer);
});
video.addEventListener('loadedmetadata', () => {
  const dur = effectiveDuration();
  if (dur > 0) $('#duration').textContent = fmt(dur);
  if (pendingResumeSec > 2 && isFinite(video.duration) && pendingResumeSec < video.duration - 5) {
    video.currentTime = pendingResumeSec;
  }
  pendingResumeSec = 0;
});
function updateBufferedBar() {
  const dur = effectiveDuration();
  const bar = $('#bufferedBar');
  if (!dur || !video.buffered.length) {
    bar.style.left = '0%';
    bar.style.width = '0%';
    return;
  }
  const offset = activeMedia?.offsetSec || 0;
  const curRaw = video.currentTime || 0;
  let start = offset + video.buffered.start(0);
  let end = offset + video.buffered.end(video.buffered.length - 1);
  for (let i = 0; i < video.buffered.length; i++) {
    const s = video.buffered.start(i);
    const e = video.buffered.end(i);
    if (curRaw >= s - 0.5 && curRaw <= e + 0.5) {
      start = offset + s;
      end = offset + e;
      break;
    }
  }
  const leftPct = Math.max(0, Math.min(100, (start / dur) * 100));
  const rightPct = Math.max(leftPct, Math.min(100, (end / dur) * 100));
  bar.style.left = leftPct + '%';
  bar.style.width = (rightPct - leftPct) + '%';
}

video.addEventListener('progress', updateBufferedBar);
video.addEventListener('loadeddata', updateBufferedBar);
video.addEventListener('canplaythrough', updateBufferedBar);
setInterval(() => {
  if (video.getAttribute('src') && !theater.classList.contains('is-idle')) {
    updateBufferedBar();
    if (abrState && isAbrMode() && !abrState.pumping && !abrState.eof && bufferedAhead() < ABR_TARGET_BUFFER - 1.5) {
      pumpAbr(abrState);
    }
  }
}, 500);
video.addEventListener('seeked', () => { updateBufferedBar(); setBusy(false); });
video.addEventListener('waiting', () => { if (video.getAttribute('src') && !video.paused) setBusy(true, 'Buffering…'); });
video.addEventListener('playing', () => setBusy(false));
video.addEventListener('canplay', () => setBusy(false));

video.addEventListener('timeupdate', () => {
  const dur = effectiveDuration();
  const cur = effectiveCurrentTime();
  $('#elapsed').textContent = fmt(cur);
  if (dur > 0) {
    $('#duration').textContent = fmt(dur);
    if (!isSeeking) {
      const p = Math.min(1000, Math.max(0, (cur / dur) * 1000));
      $('#seek').value = p;
      $('#seek').style.setProperty('--fill', (p / 10) + '%');
    }
    updateBufferedBar();
    if (abrState && isAbrMode() && !abrState.pumping && !abrState.eof && bufferedAhead() < ABR_TARGET_BUFFER - 1.5) {
      pumpAbr(abrState);
    }
    if (activeMedia?.type === 'lib' && Date.now() - lastHistorySave > 4000) {
      lastHistorySave = Date.now();
      API.saveProgress(activeMedia.id, cur, dur).catch(() => {});
    }
  }
});
video.addEventListener('ended', () => {
  if (loopEnabled) {
    $('#replayOverlay').hidden = true;
    if (activeMedia && abrState && isAbrMode()) {
      const startBuf = bufferedRangeAt(0.1);
      if (startBuf && startBuf[0] <= 0.25 && startBuf[1] >= 1.0) {
        video.currentTime = startBuf[0];
        video.play().catch(() => {});
      } else {
        startAbrPlayback(0, true);
      }
      return;
    }
    if (activeMedia && (isPipedStream() || (activeMedia.offsetSec || 0) > 0)) {
      startMediaPlayback(0, true);
      return;
    }
    video.currentTime = 0;
    video.play().catch(() => {});
    return;
  }
  if (activeMedia?.type === 'lib' && $('#optAuto').checked && videos.length > 1) {
    const idx = videos.findIndex(v => v.id === activeMedia.id);
    if (idx >= 0 && idx + 1 < videos.length) {
      playLibraryItem(videos[idx + 1]);
      return;
    }
  }
  $('#replayOverlay').hidden = false;
  theater.classList.remove('controls-hidden');
});
video.addEventListener('error', () => {
  if (!video.getAttribute('src')) return;
  if (abrState && activeMedia && !abrForceFallback) {
    const at = Math.floor(effectiveCurrentTime());
    const resume = !video.paused;
    abrForceFallback = true;
    teardownAbr();
    startMediaPlayback(at, resume);
    return;
  }
  setBusy(false);
  $('#playerErrorText').textContent = activeMedia?.compatUrl
    ? 'Direct browser decoding failed. Click below for FFmpeg 720p compatible playback.'
    : 'This video could not be decoded by the browser.';
  $('#retryCompatBtn').hidden = !activeMedia?.compatUrl;
  $('#playerError').hidden = false;
  theater.classList.remove('controls-hidden');
});

// Smooth seek + hover time tooltip (commit ABR/piped seek on release/change to avoid restarting on drag)
$('#seek').addEventListener('pointerdown', () => { isSeeking = true; });
$('#seek').addEventListener('pointerup', () => { isSeeking = false; });
$('#seek').addEventListener('input', e => {
  const val = +e.target.value;
  e.target.style.setProperty('--fill', (val / 10) + '%');
  const dur = effectiveDuration();
  if (dur > 0) {
    const target = (val / 1000) * dur;
    $('#elapsed').textContent = fmt(target);
    if (!isPipedStream() && !isAbrMode() && isFinite(video.duration)) {
      video.currentTime = target;
    }
  }
});
$('#seek').addEventListener('change', e => {
  isSeeking = false;
  const dur = effectiveDuration();
  if (dur > 0) seekTo((+e.target.value / 1000) * dur);
});
$('#seekWrap').addEventListener('mousemove', e => {
  const dur = effectiveDuration();
  if (dur <= 0) return;
  const r = e.currentTarget.getBoundingClientRect();
  const ratio = Math.max(0, Math.min(1, (e.clientX - r.left) / r.width));
  const tip = $('#seekTooltip');
  tip.textContent = fmt(ratio * dur);
  tip.style.left = (ratio * 100) + '%';
  tip.hidden = false;
});
$('#seekWrap').addEventListener('mouseleave', () => { $('#seekTooltip').hidden = true; });

function syncMuteUI() {
  const m = video.muted || video.volume === 0;
  $('#muteBtn').innerHTML = icon(m ? 'mute' : 'volume');
  $('#muteBtn').classList.toggle('on', m);
  $('#muteBtn').setAttribute('aria-pressed', String(m));
  $('#muteBtn').setAttribute('aria-label', m ? 'Unmute' : 'Mute');
  $('#muteBtn').setAttribute('title', m ? 'Unmute (M)' : 'Mute (M)');
}
$('#vol').addEventListener('input', e => {
  video.volume = +e.target.value;
  video.muted = video.volume === 0;
  e.target.style.setProperty('--fill', (video.volume * 100) + '%');
  syncMuteUI();
});
$('#muteBtn').addEventListener('click', () => {
  video.muted = !video.muted;
  syncMuteUI();
});
$('#loopBtn').addEventListener('click', e => {
  loopEnabled = !loopEnabled;
  syncNativeLoop();
  e.currentTarget.setAttribute('aria-pressed', loopEnabled);
  e.currentTarget.classList.toggle('on', loopEnabled);
  toast(loopEnabled ? 'Loop enabled' : 'Loop disabled');
});
$('#speed').addEventListener('change', e => { video.playbackRate = +e.target.value; });
$('#pipBtn').addEventListener('click', () => {
  document.pictureInPictureEnabled
    ? (document.pictureInPictureElement ? document.exitPictureInPicture() : video.requestPictureInPicture().catch(() => {}))
    : toast('PiP not supported');
});
$('#fsBtn').addEventListener('click', () => document.fullscreenElement ? document.exitFullscreen() : theater.requestFullscreen?.());
$('#shotBtn').addEventListener('click', () => {
  if (!video.videoWidth) return toast('Play a video first');
  try {
    const c = document.createElement('canvas'); c.width = video.videoWidth; c.height = video.videoHeight;
    c.getContext('2d').drawImage(video, 0, 0);
    const a = document.createElement('a'); a.download = 'frame.png'; a.href = c.toDataURL('image/png'); a.click();
    toast('Screenshot saved');
  } catch { toast('Screenshot blocked by cross-origin stream'); }
});
let osdTimer = 0;
function showPlayerOsd(label) {
  const el = $('#playerOsd');
  if (!el) return;
  el.textContent = label;
  el.classList.add('show');
  clearTimeout(osdTimer);
  osdTimer = setTimeout(() => el.classList.remove('show'), 820);
}
$('#screen')?.addEventListener('dblclick', e => {
  if (theater.classList.contains('is-idle') || e.target.closest('button,select,input,.now-row')) return;
  const r = e.currentTarget.getBoundingClientRect();
  const rel = (e.clientX - r.left) / r.width;
  if (rel < 0.35) {
    seekTo(Math.max(0, effectiveCurrentTime() - 10));
    showPlayerOsd('⏪ -10s');
  } else if (rel > 0.65) {
    seekTo(effectiveCurrentTime() + 10);
    showPlayerOsd('⏩ +10s');
  } else {
    $('#fsBtn').click();
  }
});
addEventListener('keydown', e => {
  if (/INPUT|SELECT|TEXTAREA/.test(e.target.tagName) || $('#view-player').hidden || document.querySelector('dialog[open]')) return;
  const k = e.key.toLowerCase();
  if (k === ' ' || k === 'k') { e.preventDefault(); $('#playBtn').click(); showPlayerOsd(video.paused ? '▶ Playing' : '⏸ Paused'); }
  else if (e.key === 'ArrowRight') { seekTo(effectiveCurrentTime() + 5); showPlayerOsd('⏩ +5s'); }
  else if (e.key === 'ArrowLeft') { seekTo(Math.max(0, effectiveCurrentTime() - 5)); showPlayerOsd('⏪ -5s'); }
  else if (k === 'l') { seekTo(effectiveCurrentTime() + 10); showPlayerOsd('⏩ +10s'); }
  else if (k === 'j') { seekTo(Math.max(0, effectiveCurrentTime() - 10)); showPlayerOsd('⏪ -10s'); }
  else if (e.key === 'ArrowUp') { e.preventDefault(); video.volume = Math.min(1, video.volume + 0.1); $('#vol').value = video.volume; $('#vol').style.setProperty('--fill', video.volume * 100 + '%'); syncMuteUI(); showPlayerOsd(`🔊 ${Math.round(video.volume * 100)}%`); }
  else if (e.key === 'ArrowDown') { e.preventDefault(); video.volume = Math.max(0, video.volume - 0.1); $('#vol').value = video.volume; $('#vol').style.setProperty('--fill', video.volume * 100 + '%'); syncMuteUI(); showPlayerOsd(`🔉 ${Math.round(video.volume * 100)}%`); }
  else if (k === 'f') $('#fsBtn').click();
  else if (k === 'm') { $('#muteBtn').click(); showPlayerOsd(video.muted ? '🔇 Muted' : '🔊 Unmuted'); }
  else if (k === 'p') $('#pipBtn').click();
});

/* ---------- 5) Downloader ---------- */
const jobs = new Map();
const expandedLogs = new Set();
let dlMode = 'video';
let inspectedMeta = null;
let inspectedUrl = '';

function cleanDisplayText(s) {
  return String(s || '').replace(/\uFFFD/g, "'");
}

function mapJobState(status) {
  if (status === 'completed') return 'done';
  if (status === 'failed') return 'error';
  if (status === 'cancelled') return 'cancelled';
  return 'running';
}

function clearDlPreview() {
  inspectedMeta = null;
  inspectedUrl = '';
  $('#dlPreview').hidden = true;
}

function syncPreviewQualityChips() {
  const cur = $('#dlQuality').value;
  $$('#dlPrevQualities .chip').forEach(x => x.classList.toggle('active', x.dataset.qpick === cur));
}

$$('[data-mode]').forEach(b => b.addEventListener('click', () => {
  dlMode = b.dataset.mode;
  const isAudio = dlMode === 'audio';
  $$('[data-mode]').forEach(x => x.classList.toggle('active', x === b));
  $('#dlQuality').disabled = isAudio;
  $('#dlQualityWrap').classList.toggle('is-disabled', isAudio);
  $('#dlSubs').disabled = isAudio;
  $('#dlSubsWrap').classList.toggle('is-disabled', isAudio);
  $('#dlContainer').innerHTML = isAudio
    ? '<option>mp3</option><option>m4a</option><option>opus</option><option>flac</option><option>wav</option>'
    : '<option>mkv</option><option>mp4</option><option>webm</option>';
}));

$('#dlPaste').addEventListener('click', async () => {
  try {
    const pasted = (await navigator.clipboard.readText()).trim();
    if (pasted !== $('#dlUrl').value.trim()) clearDlPreview();
    $('#dlUrl').value = pasted;
  } catch { toast('Clipboard blocked — paste manually'); }
});

$('#dlUrl').addEventListener('input', () => {
  const cur = $('#dlUrl').value.trim();
  if (inspectedMeta && (!cur || cur !== inspectedUrl)) clearDlPreview();
});

$('#dlPreviewClose').addEventListener('click', clearDlPreview);
$('#dlQuality').addEventListener('change', syncPreviewQualityChips);

$('#inspectBtn').addEventListener('click', async () => {
  const url = $('#dlUrl').value.trim();
  if (!url) return toast('Enter a URL first');
  $('#inspectBtn').disabled = true;
  if ($('#inspectBtnText')) $('#inspectBtnText').textContent = 'Inspecting…';
  toast('Inspecting metadata…');
  try {
    const info = await API.inspect(url);
    inspectedMeta = info;
    inspectedUrl = url;
    $('#dlPreview').hidden = false;
    $('#dlPrevThumb').src = info.thumbnail || '';
    $('#dlPrevTitle').textContent = info.title || 'Untitled';
    $('#dlPrevMeta').textContent = `${info.uploader || 'Unknown'}${info.durationString ? ' · ' + info.durationString : ''}${info.isPlaylist ? ` · Playlist (${info.entryCount || info.playlistCount || ''})` : ''}`;
    $('#dlPrevQualities').innerHTML = (info.qualities || []).slice(0, 8).map(q =>
      `<button type="button" class="chip" data-qpick="${esc(q.height || 'best')}">${esc(q.label || q.height + 'p')}</button>`
    ).join('');
    syncPreviewQualityChips();
    toast(`Inspected: ${info.title}`);
  } catch (err) {
    toast(err.message);
  } finally {
    $('#inspectBtn').disabled = false;
    if ($('#inspectBtnText')) $('#inspectBtnText').textContent = 'Inspect';
  }
});

$('#dlPrevQualities').addEventListener('click', e => {
  const b = e.target.closest('[data-qpick]');
  if (!b) return;
  const pick = b.dataset.qpick;
  const sel = $('#dlQuality');
  if (![...sel.options].some(o => o.value === pick)) {
    const opt = document.createElement('option');
    opt.value = pick;
    opt.textContent = /^\d+$/.test(pick) ? `${pick}p` : pick;
    sel.appendChild(opt);
  }
  sel.value = pick;
  syncPreviewQualityChips();
});

function renderJobs() {
  const list = [...jobs.values()];
  const runningCount = list.filter(j => mapJobState(j.status) === 'running').length;
  const finishedCount = list.length - runningCount;

  $('#queue').innerHTML = list.map(j => {
    const st = mapJobState(j.status);
    const pct = st === 'done' ? 100 : Math.min(100, Math.max(0, Math.round(j.percent ?? j.progress ?? 0)));
    const showLog = expandedLogs.has(j.id);
    const errText = cleanDisplayText(j.error || '');
    const logText = cleanDisplayText((j.logs || []).join('\n') || 'Waiting for yt-dlp output…');
    return `<article class="card job" data-id="${esc(j.id)}" data-state="${st}">
      <div class="job-thumb">${j.thumbnail ? `<img src="${esc(j.thumbnail)}" alt="">` : icon(j.mode === 'audio' ? 'volume' : 'film')}</div>
      <div style="min-width:0">
        <div class="job-title" title="${esc(j.title || j.url)}">${esc(j.title || j.url)}</div>
        <div class="bar" style="--p:${pct}%"><i></i></div>
        <div class="job-meta muted">
          <span class="badge">${esc(j.phase || j.status)}</span>
          <span>${st === 'running' || st === 'done' ? `${pct}%` : ''}${st === 'running' && j.speed ? ' · ' + esc(j.speed) : ''}${st === 'running' && j.eta ? ' · ETA ' + esc(j.eta) : ''}</span>
          <span>${esc(j.mode)} · ${esc(j.container)}</span>
        </div>
        ${errText ? `<div class="job-err" title="${esc(errText)}">${esc(errText)}</div>` : ''}
      </div>
      <div class="job-actions">
        <button type="button" class="icon-button ${showLog ? 'on' : ''}" data-act="logs" title="Toggle logs" aria-label="Toggle logs" aria-pressed="${showLog}">${icon('eye')}</button>
        ${st === 'running' ? `<button type="button" class="icon-button" data-act="cancel" title="Cancel download" aria-label="Cancel">${icon('close')}</button>` : ''}
        ${(st === 'error' || st === 'cancelled') ? `<button type="button" class="icon-button" data-act="retry" title="Retry download" aria-label="Retry">${icon('retry')}</button>` : ''}
        ${st !== 'running' ? `<button type="button" class="icon-button" data-act="remove" title="Remove from queue" aria-label="Remove">${icon('trash')}</button>` : ''}
      </div>
      ${showLog ? `<pre class="job-logs">${esc(logText)}</pre>` : ''}
    </article>`;
  }).join('');

  // Auto-scroll expanded logs to latest lines
  $$('#queue .job-logs').forEach(pre => { pre.scrollTop = pre.scrollHeight; });

  $('#queueEmpty').hidden = list.length > 0;
  $('#jobCount').textContent = runningCount;
  $('#clearDone').disabled = finishedCount === 0;
  $('#queueSummary').textContent = list.length
    ? `${runningCount ? runningCount + ' active · ' : ''}${list.length} total`
    : '';
}

$('#queue').addEventListener('click', async e => {
  const b = e.target.closest('[data-act]'); if (!b) return;
  const id = b.closest('.job').dataset.id;
  const act = b.dataset.act;
  if (act === 'logs') { expandedLogs.has(id) ? expandedLogs.delete(id) : expandedLogs.add(id); return renderJobs(); }
  try {
    if (act === 'cancel') await API.cancel(id);
    else if (act === 'retry') await API.retry(id);
    else if (act === 'remove') await API.removeJob(id);
  } catch (err) { toast(err.message); }
});

$('#dlForm').addEventListener('submit', async e => {
  e.preventDefault();
  const url = $('#dlUrl').value.trim();
  const useMeta = inspectedMeta && inspectedUrl === url;
  const spec = {
    url,
    title: useMeta ? (inspectedMeta.title || '') : '',
    thumbnail: useMeta ? (inspectedMeta.thumbnail || '') : '',
    mode: dlMode,
    quality: $('#dlQuality').value,
    container: $('#dlContainer').value,
    subtitles: dlMode === 'video' && $('#dlSubs').checked,
    saveThumbnail: true,
    embedThumbnail: dlMode === 'audio',
  };
  try {
    await API.startDownload(spec);
    $('#dlUrl').value = '';
    clearDlPreview();
    toast('Download queued');
  } catch (err) { toast(err.message); }
});

$('#clearDone').addEventListener('click', async () => {
  try {
    const res = await API.clearDone();
    jobs.clear();
    (res.jobs || []).forEach(j => jobs.set(j.id, j));
    renderJobs();
  } catch (err) { toast(err.message); }
});

/* ---------- 6) Library ---------- */
let videos = [], filter = 'all', query = '', src = 'all', libSort = 'newest';

async function playLibraryItem(v) {
  teardownAbr();
  abrForceFallback = false;
  autoCeiling = 'original';
  activeMedia = {
    type: 'lib',
    id: v.id,
    streamUrl: v.mediaUrl,
    compatUrl: v.streamUrl + '?q=720',
    title: v.title,
    codec: v.ext || '',
    width: Number(v.width) || 0,
    height: Number(v.height) || 0,
    knownDuration: Number(v.duration) || 0,
    offsetSec: 0,
    isLive: false,
    autoQ: '720',
  };
  const playId = v.id;
  location.hash = '#player';
  nowPlaying(v.title, `Library · ${v.source}`, v.ext || '');
  setBusy(true, 'Preparing adaptive stream…');

  if (!activeMedia.knownDuration || !activeMedia.height) {
    try {
      const info = await API.libInfo(v.id);
      if (!activeMedia || activeMedia.id !== playId) return;
      if (info.duration > 0) { activeMedia.knownDuration = info.duration; v.duration = info.duration; }
      if (info.width > 0) { activeMedia.width = info.width; v.width = info.width; }
      if (info.height > 0) { activeMedia.height = info.height; v.height = info.height; }
      if (info.codec) activeMedia.codec = info.codec.toUpperCase();
    } catch {}
  }
  if (!activeMedia || activeMedia.id !== playId) return;
  autoQuality = pickAutoQuality();
  activeMedia.autoQ = autoQuality;
  const resumeSec = ($('#optResume').checked && v.progress > 0 && activeMedia.knownDuration > 0)
    ? Math.floor(v.progress * activeMedia.knownDuration)
    : 0;
  startMediaPlayback(resumeSec, true);
}

let libLoading = false;
const libSkeletonHtml = n => Array.from({ length: n }, () =>
  '<div class="poster skeleton" aria-hidden="true"><div class="skel-thumb"></div><div class="skel-line"></div><div class="skel-line w60"></div></div>'
).join('');

async function loadLibrary() {
  libLoading = true;
  if (!videos.length) renderLibrary();
  try {
    videos = await API.library();
  } catch {}
  libLoading = false;
  renderLibrary();
}

let libKind = 'all';

function setLibraryKind(kind) {
  libKind = ['all', 'videos', 'audios'].includes(kind) ? kind : 'all';
  $$('#libKindSeg .seg-btn').forEach(x => x.classList.toggle('active', x.dataset.kind === libKind));
  renderLibrary();
}

function renderLibrary() {
  const q = query.trim().toLowerCase();
  const showVideos = libKind === 'all' || libKind === 'videos';
  const showAudios = libKind === 'all' || libKind === 'audios';

  const list = showVideos ? videos.filter(v =>
    v.title.toLowerCase().includes(q) &&
    (src === 'all' || v.source === src) &&
    (filter === 'all' || (filter === 'favorites' && v.favorite) || (filter === 'progress' && v.progress > 0))
  ) : [];
  if (libSort === 'title') {
    list.sort((a, b) => a.title.localeCompare(b.title, undefined, { numeric: true, sensitivity: 'base' }));
  } else if (libSort === 'size') {
    list.sort((a, b) => (b.sizeBytes || 0) - (a.sizeBytes || 0));
  } else {
    list.sort((a, b) => (b.mtimeMs || 0) - (a.mtimeMs || 0));
  }

  $('#grid').innerHTML = (libLoading && !videos.length)
    ? libSkeletonHtml(8)
    : list.map(v => {
    const pct = v.progress > 0 ? Math.min(100, Math.max(2, Math.round(v.progress * 100))) : 0;
    const metaParts = [esc(v.size), esc(v.source)];
    if (pct > 0) metaParts.push(`${pct}% watched`);
    return `<article class="poster" data-id="${esc(v.id)}">
      <button type="button" class="poster-trigger" data-play="${esc(v.id)}" aria-label="Play ${esc(v.title)}">
        <div class="thumb" style="--h:${v.hue}">
          <img class="thumb-img" src="${esc(v.thumbnailUrl)}" alt="" loading="lazy">
          <span class="thumb-play" aria-hidden="true">${icon('play')}</span>
          ${v.ext ? `<span class="thumb-badge thumb-ext">${esc(v.ext)}</span>` : ''}
          ${v.duration ? `<span class="thumb-badge thumb-dur">${fmt(v.duration)}</span>` : ''}
          ${pct > 0 ? `<div class="thumb-progress" style="--p:${pct}%"><i></i></div>` : ''}
        </div>
        <div class="meta">
          <b title="${esc(v.title)}">${esc(v.title)}</b>
          <span class="muted">${metaParts.join(' · ')}</span>
        </div>
      </button>
      <button type="button" class="fav ${v.favorite ? 'on' : ''}" data-fav="${esc(v.id)}" aria-label="${v.favorite ? 'Remove from favorites' : 'Add to favorites'}" aria-pressed="${v.favorite}">${icon('heart')}</button>
    </article>`;
  }).join('');
  $('#count').textContent = (libLoading && !videos.length)
    ? 'Loading…'
    : list.length + ' video' + (list.length === 1 ? '' : 's');

  const visibleAudioCount = showAudios ? renderMusicTracks() : 0;
  if ($('#libVideosSection')) {
    $('#libVideosSection').hidden = !showVideos || (libKind === 'all' && list.length === 0 && visibleAudioCount > 0);
  }
  if ($('#libAudiosSection')) {
    $('#libAudiosSection').hidden = !showAudios || (libKind === 'all' && M.libraryTracks.length === 0);
  }
  const totalShown = list.length + visibleAudioCount;
  $('#empty').hidden = totalShown > 0 || (libLoading && !videos.length);
  $('#libCount').textContent = videos.length + M.libraryTracks.length;
}

// CSP-safe delegated thumbnail error fallback (no inline onerror handler)
$('#grid').addEventListener('error', e => {
  if (e.target && e.target.matches?.('img.thumb-img')) e.target.remove();
}, true);

$('#grid').addEventListener('click', async e => {
  const f = e.target.closest('[data-fav]');
  if (f) {
    e.stopPropagation();
    const id = f.dataset.fav;
    try {
      const res = await API.toggleFav(id);
      const favSet = new Set(res.favorites || []);
      videos.forEach(v => { v.favorite = favSet.has(v.id); });
      const isOn = favSet.has(id);
      if (filter === 'favorites' && !isOn) {
        renderLibrary();
      } else {
        // Update button in place — zero flicker, preserves focus
        f.classList.toggle('on', isOn);
        f.classList.remove('pop');
        void f.offsetWidth;
        f.classList.add('pop');
        f.setAttribute('aria-pressed', String(isOn));
        f.setAttribute('aria-label', isOn ? 'Remove from favorites' : 'Add to favorites');
      }
      toast(isOn ? 'Added to favorites' : 'Removed from favorites');
    } catch (err) { toast(err.message); }
    return;
  }
  const trigger = e.target.closest('[data-play]');
  if (trigger) {
    const v = videos.find(x => x.id === trigger.dataset.play);
    if (v) playLibraryItem(v);
  }
});

$('#libKindSeg')?.addEventListener('click', e => {
  const b = e.target.closest('[data-kind]');
  if (!b) return;
  setLibraryKind(b.dataset.kind);
});
$('#srcSeg').addEventListener('click', e => {
  const b = e.target.closest('[data-src]');
  if (!b) return;
  src = b.dataset.src;
  $$('#srcSeg .seg-btn').forEach(x => x.classList.toggle('active', x === b));
  renderLibrary();
});
let suppressSlashUntil = 0;
$('#search').addEventListener('beforeinput', e => {
  if (Date.now() < suppressSlashUntil && e.data === '/') {
    e.preventDefault();
    suppressSlashUntil = 0;
  }
});
$('#search').addEventListener('input', e => {
  if (Date.now() < suppressSlashUntil && e.target.value === '/') {
    e.target.value = '';
    suppressSlashUntil = 0;
  }
  query = e.target.value;
  renderLibrary();
});
$('#chips').addEventListener('click', e => {
  const c = e.target.closest('.chip');
  if (!c) return;
  filter = c.dataset.filter;
  $$('#chips .chip').forEach(x => {
    x.classList.toggle('active', x === c);
    x.setAttribute('aria-pressed', String(x === c));
  });
  renderLibrary();
});
$('#libSort').addEventListener('change', e => { libSort = e.target.value; renderLibrary(); });
$('#resetLibFilters').addEventListener('click', () => {
  query = '';
  libKind = 'all';
  src = 'all';
  filter = 'all';
  libSort = 'newest';
  M.activePlaylistId = null;
  $('#search').value = '';
  $('#libSort').value = 'newest';
  $$('#libKindSeg .seg-btn').forEach(x => x.classList.toggle('active', x.dataset.kind === 'all'));
  $$('#srcSeg .seg-btn').forEach(x => x.classList.toggle('active', x.dataset.src === 'all'));
  $$('#chips .chip').forEach(x => {
    const on = x.dataset.filter === 'all';
    x.classList.toggle('active', on);
    x.setAttribute('aria-pressed', String(on));
  });
  renderMusicPlaylists();
  renderLibrary();
});
addEventListener('keydown', e => {
  if (e.key === '/' && !e.ctrlKey && !e.metaKey && !e.altKey && !/INPUT|TEXTAREA|SELECT/.test(e.target.tagName) && !$('#view-library').hidden && !document.querySelector('dialog[open]')) {
    e.preventDefault();
    suppressSlashUntil = Date.now() + 180;
    $('#search').focus();
  }
});
$('#search')?.addEventListener('keydown', e => {
  if (e.key === 'Escape') e.target.blur();
});

/* Keyboard shortcuts help dialog (press ?) */
addEventListener('keydown', e => {
  if (e.key !== '?' || e.ctrlKey || e.metaKey || e.altKey) return;
  if (/INPUT|TEXTAREA|SELECT/.test(e.target.tagName)) return;
  const dlg = $('#shortcutsDialog');
  if (!dlg) return;
  if (dlg.open) {
    dlg.close();
  } else if (!document.querySelector('dialog[open]')) {
    dlg.showModal();
    $('#shortcutsClose')?.focus();
  }
});
$('#shortcutsClose')?.addEventListener('click', () => $('#shortcutsDialog')?.close());
$('#shortcutsDialog')?.addEventListener('click', e => {
  if (e.target === $('#shortcutsDialog')) $('#shortcutsDialog').close();
});

/* ---------- 7) Settings, Overview, System & Audit ---------- */
$('#settingsBtn').addEventListener('click', () => { location.hash = '#preferences'; });

function setActiveSubnav(id) {
  $$('#subnav .chip').forEach(c => {
    const on = c.dataset.jump === id;
    c.classList.toggle('active', on);
    if (on) c.setAttribute('aria-current', 'true');
    else c.removeAttribute('aria-current');
  });
}

$('#subnav').addEventListener('click', e => {
  const b = e.target.closest('[data-jump]');
  if (!b) return;
  setActiveSubnav(b.dataset.jump);
  document.getElementById(b.dataset.jump)?.scrollIntoView({ behavior: 'smooth', block: 'start' });
});

addEventListener('scroll', () => {
  if ($('#view-preferences').hidden) return;
  const secs = $$('#view-preferences .sec');
  let activeId = secs[0]?.id;
  for (const s of secs) {
    if (s.getBoundingClientRect().top <= 170) activeId = s.id;
  }
  if (activeId) setActiveSubnav(activeId);
}, { passive: true });

$('#saveStorage').addEventListener('click', async () => {
  try {
    const payload = {
      libraryFolder: $('#libFolder').value.trim(),
      downloadFolder: $('#dlFolder').value.trim(),
    };
    const mf = $('#musicFolder')?.value.trim();
    if (mf) payload.musicFolder = mf;
    const adf = $('#audioDlFolder')?.value.trim();
    if (adf) payload.audioDownloadFolder = adf;
    const res = await API.saveSettings(payload);
    if (res?.folders) {
      $('#libFolder').value = res.folders.libraryFolder || '';
      $('#dlFolder').value = res.folders.downloadFolder || '';
      if ($('#musicFolder')) $('#musicFolder').value = res.folders.musicFolder || '';
      if ($('#audioDlFolder')) $('#audioDlFolder').value = res.folders.audioDownloadFolder || '';
    }
    toast('Folders saved');
    await Promise.all([loadLibrary(), loadMusicLibrary(true)]);
    renderAudit();
  } catch (err) { toast(err.message); }
});

/* ---- YouTube Cookies Settings ---- */
let youtubeCookiesState = null;

function renderYoutubeCookies(info) {
  youtubeCookiesState = info && typeof info === 'object' ? info : null;
  const pill = $('#ytCookieStatus');
  const dot = $('#ytCookieDot');
  const textEl = $('#ytCookieStatusText');
  const sel = $('#ytCookiesBrowser');
  const configured = Boolean(info && info.configured && info.source && info.source !== 'none');
  let label = 'Not set';
  if (configured) {
    if (info.source === 'file') {
      const n = Number(info.cookieLines) || 0;
      label = `cookies.txt active (${n} cookies)`;
    } else if (info.source === 'browser') {
      label = `Browser: ${info.browser || 'auto'}`;
    }
  }
  if (textEl) textEl.textContent = label;
  if (pill) pill.classList.toggle('is-active', configured);
  if (dot) {
    dot.classList.toggle('off', !configured);
    dot.classList.remove('bad');
  }
  if (sel) {
    const browserVal = (info && typeof info.browser === 'string') ? info.browser.trim() : '';
    if (browserVal && ![...sel.options].some(o => o.value === browserVal)) {
      const opt = document.createElement('option');
      opt.value = browserVal;
      opt.textContent = browserVal;
      sel.append(opt);
    }
    sel.value = browserVal;
  }
  const editable = canManageLan && statusCache?.mode !== 'public';
  ['#ytCookiesText', '#ytSaveCookiesBtn', '#ytUploadCookiesBtn', '#ytClearCookiesBtn', '#ytCookiesBrowser'].forEach(s => {
    const el = $(s);
    if (el) el.disabled = !editable;
  });
}

async function refreshYoutubeCookies() {
  if (!canManageLan || statusCache?.mode === 'public') {
    if (statusCache?.youtubeCookies) renderYoutubeCookies(statusCache.youtubeCookies);
    return;
  }
  try {
    const st = await API.settings();
    if (st?.youtubeCookies) renderYoutubeCookies(st.youtubeCookies);
  } catch {
    if (statusCache?.youtubeCookies) renderYoutubeCookies(statusCache.youtubeCookies);
  }
}

function setYoutubeTestStatus(state, message) {
  const el = $('#ytTestStatus');
  if (!el) return;
  if (!message) {
    el.hidden = true;
    el.textContent = '';
    el.className = 'yt-test-status';
    return;
  }
  el.hidden = false;
  el.className = 'yt-test-status' + (state === 'ok' ? ' ok' : state === 'err' ? ' err' : '');
  el.textContent = message;
}

async function saveYoutubeCookiesText(rawText) {
  const text = String(rawText || '').trim();
  if (!text) {
    toast('Paste cookies.txt contents first');
    $('#ytCookiesText')?.focus();
    return;
  }
  const saveBtn = $('#ytSaveCookiesBtn');
  const uploadBtn = $('#ytUploadCookiesBtn');
  if (saveBtn) saveBtn.disabled = true;
  if (uploadBtn) uploadBtn.disabled = true;
  try {
    const res = await API.saveSettings({ youtubeCookiesText: text });
    if (res?.youtubeCookies) renderYoutubeCookies(res.youtubeCookies);
    else await refreshYoutubeCookies();
    if ($('#ytCookiesText')) $('#ytCookiesText').value = '';
    toast('YouTube cookies saved');
    renderAudit();
  } catch (err) {
    toast(err.message || 'Failed to save YouTube cookies');
  } finally {
    const editable = canManageLan && statusCache?.mode !== 'public';
    if (saveBtn) saveBtn.disabled = !editable;
    if (uploadBtn) uploadBtn.disabled = !editable;
  }
}

$('#ytSaveCookiesBtn')?.addEventListener('click', () => {
  saveYoutubeCookiesText($('#ytCookiesText')?.value || '');
});

$('#ytUploadCookiesBtn')?.addEventListener('click', () => {
  $('#ytCookiesFile')?.click();
});

$('#ytCookiesFile')?.addEventListener('change', async e => {
  const file = e.target.files?.[0];
  e.target.value = '';
  if (!file) return;
  if (file.size > 512 * 1024) {
    toast('cookies.txt file is too large (max 512 KB)');
    return;
  }
  try {
    const text = await file.text();
    if ($('#ytCookiesText')) $('#ytCookiesText').value = text;
    await saveYoutubeCookiesText(text);
  } catch {
    toast('Could not read selected file');
  }
});

$('#ytClearCookiesBtn')?.addEventListener('click', async () => {
  const btn = $('#ytClearCookiesBtn');
  if (btn) btn.disabled = true;
  try {
    const res = await API.saveSettings({ clearYoutubeCookies: true });
    if (res?.youtubeCookies) renderYoutubeCookies(res.youtubeCookies);
    else await refreshYoutubeCookies();
    if ($('#ytCookiesText')) $('#ytCookiesText').value = '';
    setYoutubeTestStatus('', '');
    toast('YouTube cookies cleared');
    renderAudit();
  } catch (err) {
    toast(err.message || 'Failed to clear YouTube cookies');
  } finally {
    const editable = canManageLan && statusCache?.mode !== 'public';
    if (btn) btn.disabled = !editable;
  }
});

$('#ytCookiesBrowser')?.addEventListener('change', async e => {
  const sel = e.target;
  const val = sel.value;
  const prev = youtubeCookiesState?.browser || '';
  sel.disabled = true;
  try {
    const res = await API.saveSettings({ ytdlpCookiesBrowser: val });
    if (res?.youtubeCookies) renderYoutubeCookies(res.youtubeCookies);
    else await refreshYoutubeCookies();
    toast(val ? `Browser cookies set to ${val}` : 'Browser cookies disabled');
    renderAudit();
  } catch (err) {
    sel.value = prev;
    toast(err.message || 'Failed to update browser cookies');
  } finally {
    const editable = canManageLan && statusCache?.mode !== 'public';
    sel.disabled = !editable;
  }
});

$('#ytTestBtn')?.addEventListener('click', async () => {
  const btn = $('#ytTestBtn');
  if (btn) btn.disabled = true;
  setYoutubeTestStatus('pending', 'Testing YouTube streaming…');
  try {
    const res = await API.resolve('https://www.youtube.com/watch?v=jNQXAC9IVRw');
    const title = res?.title ? ` (${res.title})` : '';
    setYoutubeTestStatus('ok', `✓ YouTube streaming is working${title}`);
  } catch (err) {
    setYoutubeTestStatus('err', err?.message || 'YouTube streaming test failed');
  } finally {
    if (btn) btn.disabled = false;
  }
});
$('#optLight').addEventListener('change', e => setTheme(e.target.checked ? 'light' : 'dark'));

function syncRangeFill(el, min, max) {
  const v = Number(el.value);
  const pct = Math.max(0, Math.min(100, ((v - min) / (max - min)) * 100));
  el.style.setProperty('--fill', pct + '%');
}

function syncDownloaderDefaults() {
  const q = $('#setQuality').value;
  const c = $('#setContainer').value;
  if ($('#dlQuality')?.querySelector(`option[value="${q}"]`)) $('#dlQuality').value = q;
  if (dlMode === 'video' && $('#dlContainer')?.querySelector(`option[value="${c}"], option`)) {
    const opts = [...$('#dlContainer').options].map(o => o.value);
    if (opts.includes(c)) $('#dlContainer').value = c;
  }
}

function applyPrefs() {
  const root = document.documentElement;
  root.dataset.ambient = $('#optAmbient').checked ? 'on' : 'off';
  root.dataset.glass = $('#optGlass').checked ? 'on' : 'off';
  const strengthEl = $('#optStrength');
  const strengthVal = Number(strengthEl.value) || 0.65;
  root.style.setProperty('--ambient-strength', String(strengthVal));
  syncRangeFill(strengthEl, 0.1, 1);
  if ($('#optStrengthVal')) $('#optStrengthVal').textContent = Math.round(strengthVal * 100) + '%';
  store.set('prefs', {
    ambient: $('#optAmbient').checked, glass: $('#optGlass').checked, strength: strengthEl.value,
    auto: $('#optAuto').checked, resume: $('#optResume').checked,
    quality: $('#setQuality').value, container: $('#setContainer').value, max: $('#setMax').value,
  });
}
['optAmbient', 'optGlass', 'optStrength', 'optAuto', 'optResume'].forEach(id => $('#' + id).addEventListener('input', applyPrefs));
['setQuality', 'setContainer', 'setMax'].forEach(id => $('#' + id).addEventListener('change', async () => {
  applyPrefs();
  syncDownloaderDefaults();
  try {
    await API.saveSettings({
      defaultQuality: $('#setQuality').value,
      defaultContainer: $('#setContainer').value,
      maxConcurrentDownloads: Number($('#setMax').value),
    });
    toast('Defaults saved');
  } catch {}
}));

let statusCache = null;
function toolCard(name, t) {
  return `<div class="card tool-card"><span class="eyebrow">${esc(name)}</span><b>${t.available ? 'Available' : 'Missing'} <span class="status-dot ${t.available ? '' : 'bad'}" style="display:inline-block;margin-left:6px"></span></b><span class="muted">v${esc(t.version || '—')}</span><code>${esc(t.path || '')}</code></div>`;
}
async function loadTools(refresh = false) {
  try {
    const t = await API.tools(refresh);
    const html = Object.entries({ FFmpeg: t.ffmpeg, FFprobe: t.ffprobe, 'yt-dlp': t.ytdlp }).map(([n, info]) => toolCard(n, info)).join('');
    $('#sysTools').innerHTML = html;
    $('#setTools').innerHTML = html;
    const avail = Object.values(t).filter(x => x.available).length;
    $('#ovTools').textContent = `${avail} / 3`;
    $('#toolDot').classList.toggle('bad', avail < 3);
    $('#toolText').textContent = avail === 3 ? 'Tools ready' : `${avail}/3 tools`;
    if ($('#headerToolDot')) $('#headerToolDot').classList.toggle('bad', avail < 3);
    if ($('#headerToolText')) $('#headerToolText').textContent = avail === 3 ? 'yt-dlp · FFmpeg' : `${avail}/3 tools`;
  } catch {}
}

function renderOverview() {
  const runningDl = [...jobs.values()].filter(j => mapJobState(j.status) === 'running').length;
  const activeStream = (video.getAttribute('src') && !video.paused) ? 1 : (statusCache?.activeStreams || 0);
  $('#ovStreams').textContent = activeStream;
  $('#ovDl').textContent = runningDl;
  $('#ovLib').textContent = videos.length + M.libraryTracks.length;
  const combinedRecent = [
    ...recent.map((r, i) => ({ ...r, kind: 'video', idx: i, _t: r.playedAt || (recent.length - i) })),
    ...musicRecent.map((r, i) => ({ ...r, kind: 'audio', idx: i, _t: r.playedAt || (musicRecent.length - i) })),
  ].sort((a, b) => (b._t || 0) - (a._t || 0)).slice(0, 4);

  $('#ovRecent').innerHTML = combinedRecent.length
    ? combinedRecent.map((r, i) => `<button type="button" class="recent-row" data-recent-kind="${r.kind}" data-recent="${r.idx}" title="${esc(r.title)}">
        <span class="recent-badge" style="--h:${(i * 61 + (r.kind === 'audio' ? 28 : 0)) % 360}">${icon(r.kind === 'audio' ? 'music' : 'play')}</span>
        <span class="recent-copy"><b>${esc(r.title)}</b><span class="muted">${esc(r.kind === 'audio' ? (r.artist || r.host || 'Audio stream') : (r.host || 'Video stream'))}</span></span>
        <span class="recent-cta">${r.kind === 'audio' ? 'Listen →' : 'Play →'}</span>
      </button>`).join('')
    : '<p class="muted">Nothing streamed yet. Open the Player or Music and paste a link.</p>';
  $$('[data-recent]', $('#ovRecent')).forEach(b => b.addEventListener('click', () => {
    const kind = b.dataset.recentKind;
    const item = kind === 'audio' ? musicRecent[+b.dataset.recent] : recent[+b.dataset.recent];
    if (!item?.url) return;
    if (kind === 'audio') {
      location.hash = '#music';
      $('#musicUrl').value = item.url;
      $('#musicForm').requestSubmit();
    } else {
      location.hash = '#player';
      $('#streamUrl').value = item.url;
      $('#streamForm').requestSubmit();
    }
  }));
}

async function renderSystem() {
  await loadTools(true);
  try {
    statusCache = await API.status();
    $('#sysStreams').textContent = statusCache.activeStreams;
    $('#sysMaxStreams').textContent = statusCache.maxStreams;
    $('#sysDl').textContent = statusCache.activeDownloads;
    $('#sysMaxDl').textContent = statusCache.maxDownloads;
    $('#sysMode').textContent = statusCache.mode;
    $('#sysUp').textContent = Math.max(1, Math.round((statusCache.uptimeSec || 0) / 60)) + 'm';
  } catch {}
}
$('#sysRefresh').addEventListener('click', renderSystem);

async function renderAudit() {
  try {
    const lines = await API.audit();
    $('#auditLog').innerHTML = lines.length ? lines.map(l => `<span>${esc(l)}</span>`).join('') : '<span>No audit entries yet.</span>';
  } catch {
    $('#auditLog').innerHTML = '<span>Audit log is localhost only.</span>';
  }
}

/* ---- LAN + Server-Generated PIN + Connected Devices ---- */
let lanPin = '', pinShown = false;
let lanDevices = [];
let canManageLan = true;

function formatAgo(ts) {
  if (!ts) return '';
  const diff = Math.max(0, Math.floor((Date.now() - ts) / 1000));
  if (diff < 15) return 'Just now';
  if (diff < 60) return `${diff}s ago`;
  const m = Math.floor(diff / 60);
  if (m < 60) return `${m}m ago`;
  return `${Math.floor(m / 60)}h ago`;
}

function renderLanDevices() {
  const lanOn = Boolean($('#optLan').checked) && !serverOffline;
  const count = lanDevices.length;

  // 1) Sidebar badge & compact device preview
  const badge = $('#sidebarLanBadge');
  if (badge) {
    badge.hidden = !lanOn;
    badge.textContent = String(count);
    badge.classList.toggle('has-dev', count > 0);
  }
  const sideList = $('#sidebarLanDevices');
  if (sideList) {
    if (!lanOn || count === 0) {
      sideList.hidden = true;
      sideList.innerHTML = '';
    } else {
      sideList.hidden = false;
      const visible = lanDevices.slice(0, 3);
      sideList.innerHTML = visible.map(d => `<button type="button" class="sidebar-dev" data-go="preferences" data-jump-sec="sec-network" title="${esc(d.name)} (${esc(d.ip)})">
        <span class="status-dot ${d.active ? '' : 'off'}"></span>
        <span class="sidebar-dev-name">${esc(d.name)}</span>
        <span class="sidebar-dev-ip">${esc(d.ip.split('.').slice(-1)[0] ? '.' + d.ip.split('.').slice(-1)[0] : d.ip)}</span>
      </button>`).join('') + (count > 3 ? `<span class="sidebar-dev-more">+${count - 3} more</span>` : '');
    }
  }

  // 2) Settings -> Network & LAN connected devices card
  const box = $('#lanDevicesBox');
  if (!box) return;
  box.hidden = !lanOn;
  const cntEl = $('#lanDevCount');
  if (cntEl) {
    cntEl.textContent = String(count);
    cntEl.classList.toggle('has-dev', count > 0);
  }
  const clearBtn = $('#disconnectAllLan');
  if (clearBtn) {
    clearBtn.hidden = !canManageLan;
    clearBtn.disabled = count === 0;
  }
  const listEl = $('#lanDevicesList');
  if (!listEl) return;
  if (!count) {
    listEl.innerHTML = '<p class="lan-dev-empty">No LAN devices connected yet. Open the LAN URL on your phone and enter the PIN.</p>';
    return;
  }
  listEl.innerHTML = lanDevices.map(d => `<div class="lan-dev-row" data-dev-id="${esc(d.id)}">
    <span class="lan-dev-icon" aria-hidden="true">${icon(d.kind === 'mobile' || d.kind === 'tablet' ? 'phone' : 'monitor')}</span>
    <div class="lan-dev-copy">
      <div class="lan-dev-top">
        <b title="${esc(d.name)}">${esc(d.name)}</b>
        <span class="lan-dev-state ${d.active ? 'active' : ''}">${d.active ? 'Active' : 'Idle'}</span>
      </div>
      <span class="lan-dev-meta">${esc(d.ip)} · ${esc(formatAgo(d.lastSeenAt))}</span>
    </div>
    ${canManageLan ? `<button type="button" class="icon-button lan-dev-kick" data-kick="${esc(d.id)}" title="Disconnect device" aria-label="Disconnect ${esc(d.name)}">${icon('close')}</button>` : ''}
  </div>`).join('');
}

async function refreshLanDevices() {
  try {
    const res = await API.lanDevices();
    lanDevices = Array.isArray(res.devices) ? res.devices : [];
    if (typeof res.canManage === 'boolean') canManageLan = res.canManage;
    renderLanDevices();
  } catch {}
}

$('#lanDevicesList')?.addEventListener('click', async e => {
  const btn = e.target.closest('[data-kick]');
  if (!btn) return;
  btn.disabled = true;
  try {
    const res = await API.disconnectDevice(btn.dataset.kick);
    lanDevices = res.devices || [];
    renderLanDevices();
    renderAudit();
    toast('Device disconnected');
  } catch (err) {
    btn.disabled = false;
    toast(err.message);
  }
});

$('#disconnectAllLan')?.addEventListener('click', async () => {
  try {
    const res = await API.disconnectAllDevices();
    lanDevices = res.devices || [];
    renderLanDevices();
    renderAudit();
    toast('All LAN devices disconnected');
  } catch (err) { toast(err.message); }
});

function paintPin() {
  const f = $('#pinField');
  f.value = lanPin;
  f.type = pinShown ? 'text' : 'password';
  $('#pinShow').innerHTML = icon(pinShown ? 'eyeoff' : 'eye');
  $('#pinShow').classList.toggle('on', pinShown);
  $('#pinShow').setAttribute('aria-pressed', String(pinShown));
}
async function applyLan(regenerate = false) {
  const on = $('#optLan').checked;
  $('#pinBox').hidden = !on || !canManageLan;
  try {
    const res = await API.saveSettings({ lanAccess: on, regeneratePin: regenerate, pinLength: Number($('#pinLen').value) });
    if (res.lanPin) {
      lanPin = res.lanPin;
      if ($('#pinLen').querySelector(`option[value="${lanPin.length}"]`)) $('#pinLen').value = String(lanPin.length);
      paintPin();
    }
    if (res.lanUrls?.length) $('#lanUrlHint').textContent = 'Open on mobile: ' + res.lanUrls.join('  |  ');
    $('#lanStatus').textContent = 'LAN: ' + (res.lanAccess ? 'on' : 'off');
    if ($('#lanDot')) $('#lanDot').classList.toggle('off', !res.lanAccess);
    $('#lanSub').textContent = res.lanAccess ? 'On — open the URL below on your phone and enter the PIN' : 'Other devices on your Wi-Fi can open this hub';
    if (Array.isArray(res.lanDevices)) lanDevices = res.lanDevices;
    renderLanDevices();
    if (regenerate) toast('New server PIN generated');
    renderAudit();
  } catch (err) { toast(err.message); }
}
$('#optLan').addEventListener('change', () => applyLan(false));
$('#pinNew').addEventListener('click', () => applyLan(true));
$('#pinLen').addEventListener('change', () => applyLan(true));
$('#pinShow').addEventListener('click', () => { pinShown = !pinShown; paintPin(); });
$('#pinCopy').addEventListener('click', async () => {
  try { await navigator.clipboard.writeText(lanPin); toast('PIN copied'); }
  catch { pinShown = true; paintPin(); toast('Copy blocked — select PIN manually'); }
});

/* ---------- 8) Music Module: Persistent Audio + Web Audio Visualizer (Bars / Wave / Orb) ---------- */
const M = {
  queue: [],
  libraryTracks: [],
  i: -1,
  mode: 'idle',
  playing: false,
  shuffle: false,
  repeat: 'off',
  favorites: new Set(),
  playlists: [],
  activePlaylistId: null,
};
const rawMusicRecent = store.get('musicRecent', []);
let musicRecent = [];
for (const item of Array.isArray(rawMusicRecent) ? rawMusicRecent : []) {
  if (item?.url && !musicRecent.some(x => x.url === item.url)) musicRecent.push(item);
}
if (musicRecent.length !== (Array.isArray(rawMusicRecent) ? rawMusicRecent.length : 0)) store.set('musicRecent', musicRecent);
const musicAudio = new Audio();
musicAudio.preload = 'auto';
musicAudio.crossOrigin = 'anonymous';

let mActx = null, mAnalyser = null, mMaster = null, mOut = null, mSynth = null, mSynthT0 = 0, mNoiseBuf = null;
let mVol = 0.8, mMuted = false, mSeeking = false, mLastHistSave = 0, mOffsetSec = 0;
const VIZ_MODES = new Set(['mirror', 'bars', 'wave', 'orb']);
let mVizMode = VIZ_MODES.has(store.get('vizModeV2', 'mirror')) ? store.get('vizModeV2', 'mirror') : 'mirror';
let mVizOn = store.get('viz', true);
let mHasArt = false;
let mVW = 0, mVH = 0, mPulse = 0, mGlow = 0, mBassAvg = 0, mLastBeat = 0, mRot = 0, mBeatHitTimer = 0;
const mBeatTimes = [];
const mReducedMotionMQ = matchMedia('(prefers-reduced-motion: reduce)');
const mFq = new Uint8Array(1024), mPrevFq = new Uint8Array(1024), mWv = new Uint8Array(2048);
const mFluxHist = new Float32Array(42);
let mFluxIdx = 0, mFluxCount = 0;
const mPeaks = new Float32Array(160), mSmooth = new Float32Array(160);
const mMeterVals = new Float32Array(8), mMeterPeaks = new Float32Array(8);

const EQ_FREQS = [40, 100, 250, 600, 1500, 3500, 7000, 14000];
const EQ_NAMES = ['Sub', 'Bass', 'Low Mid', 'Mids', 'Vocals', 'Presence', 'Brilliance', 'Air'];
let mEqFilters = [];
const savedEq = store.get('eqBoosts', []);
const mEqBoosts = EQ_FREQS.map((_, i) => Boolean(Array.isArray(savedEq) && savedEq[i]));
const mPointer = { x: -1, y: -1, active: false };
const mRipples = [];

function applyEqGains() {
  if (!mActx || !mEqFilters.length) return;
  const now = mActx.currentTime;
  mEqFilters.forEach((flt, i) => {
    flt.gain.setTargetAtTime(mEqBoosts[i] ? 5.5 : 0, now, 0.04);
  });
}

function ensureMusicAudio() {
  if (mActx) return;
  const Ctx = window.AudioContext || window.webkitAudioContext;
  if (!Ctx) return;
  mActx = new Ctx();
  mAnalyser = mActx.createAnalyser();
  mAnalyser.fftSize = 2048;
  mAnalyser.smoothingTimeConstant = 0.8;
  mOut = mActx.createGain();
  mMaster = mActx.createGain();
  mMaster.gain.value = 0.55;
  mEqFilters = EQ_FREQS.map((freq, i) => {
    const f = mActx.createBiquadFilter();
    f.type = 'peaking';
    f.frequency.value = freq;
    f.Q.value = 1.15;
    f.gain.value = mEqBoosts[i] ? 5.5 : 0;
    return f;
  });
  for (let i = 0; i < mEqFilters.length - 1; i++) mEqFilters[i].connect(mEqFilters[i + 1]);
  mEqFilters[mEqFilters.length - 1].connect(mAnalyser);
  mMaster.connect(mEqFilters[0]);
  mAnalyser.connect(mOut);
  mOut.connect(mActx.destination);
  mActx.createMediaElementSource(musicAudio).connect(mEqFilters[0]);
  mNoiseBuf = mActx.createBuffer(1, mActx.sampleRate, mActx.sampleRate);
  const d = mNoiseBuf.getChannelData(0);
  for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
  applyMusicVol();
}

function applyMusicVol() {
  const level = mMuted ? 0 : mVol;
  if (mOut) mOut.gain.value = level;
  musicAudio.volume = level;
}

function mEnv(g, t, a, peak, dur) {
  g.gain.setValueAtTime(0.0001, t);
  g.gain.exponentialRampToValueAtTime(peak, t + a);
  g.gain.exponentialRampToValueAtTime(0.0001, t + dur);
}
function mKick(t) {
  const o = mActx.createOscillator(), g = mActx.createGain();
  o.frequency.setValueAtTime(160, t);
  o.frequency.exponentialRampToValueAtTime(42, t + 0.13);
  mEnv(g, t, 0.005, 1, 0.38);
  o.connect(g).connect(mMaster);
  o.start(t);
  o.stop(t + 0.4);
}
function mNoise(t, type, freq, peak, dur) {
  const n = mActx.createBufferSource();
  n.buffer = mNoiseBuf;
  const f = mActx.createBiquadFilter();
  f.type = type;
  f.frequency.value = freq;
  const g = mActx.createGain();
  mEnv(g, t, 0.002, peak, dur);
  n.connect(f).connect(g).connect(mMaster);
  n.start(t, Math.random() * 0.5);
  n.stop(t + dur + 0.02);
}
function mBassNote(t, f, dur) {
  const o = mActx.createOscillator(), fl = mActx.createBiquadFilter(), g = mActx.createGain();
  o.type = 'sawtooth';
  o.frequency.value = f;
  fl.type = 'lowpass';
  fl.frequency.value = 380;
  mEnv(g, t, 0.01, 0.42, dur);
  o.connect(fl).connect(g).connect(mMaster);
  o.start(t);
  o.stop(t + dur + 0.05);
}
function mVoiceNote(t, f, dur) {
  const o = mActx.createOscillator(), lfo = mActx.createOscillator(), lg = mActx.createGain(), g = mActx.createGain();
  o.type = 'sawtooth';
  o.frequency.value = f;
  lfo.frequency.value = 5.5;
  lg.gain.value = f * 0.012;
  lfo.connect(lg).connect(o.frequency);
  g.gain.setValueAtTime(0.0001, t);
  g.gain.exponentialRampToValueAtTime(0.5, t + 0.06);
  g.gain.setValueAtTime(0.5, t + dur * 0.7);
  g.gain.exponentialRampToValueAtTime(0.0001, t + dur);
  [[800, 9], [1250, 10]].forEach(([fr, q]) => {
    const b = mActx.createBiquadFilter();
    b.type = 'bandpass';
    b.frequency.value = fr;
    b.Q.value = q;
    o.connect(b);
    b.connect(g);
  });
  g.connect(mMaster);
  o.start(t);
  lfo.start(t);
  o.stop(t + dur + 0.05);
  lfo.stop(t + dur + 0.05);
}
const M_BASS_PAT = [0, -1, -1, 0, -1, -1, 3, -1, 0, -1, -1, 5, -1, -1, 3, -1];
const M_SCALE = [0, 3, 5, 7, 10, 12, 15, 17];
function startMusicSynth(seed) {
  stopMusicSynth();
  const bpm = 86 + (seed % 7) * 7;
  const step = 60 / bpm / 4;
  const root = [55, 49, 58.27, 65.41, 43.65][seed % 5];
  let n = 0;
  let next = mActx.currentTime + 0.08;
  mSynthT0 = mActx.currentTime;
  const sched = (idx, t) => {
    const s = idx % 16, bar = Math.floor(idx / 16);
    if (s % 4 === 0) mKick(t);
    if (s === 4 || s === 12) mNoise(t, 'bandpass', 1800, 0.5, 0.18);
    if (s % 2 === 0) mNoise(t, 'highpass', 7000, s % 4 === 2 ? 0.22 : 0.1, 0.05);
    if (M_BASS_PAT[s] >= 0) mBassNote(t, root * Math.pow(2, M_BASS_PAT[s] / 12), step * 2);
    if ([0, 6, 8, 12].includes(s)) mVoiceNote(t, root * 8 * Math.pow(2, M_SCALE[(bar * 3 + s) % 8] / 12), step * (s === 6 ? 2 : 3.5));
  };
  mSynth = {
    id: setInterval(() => {
      if (!mActx) return;
      while (next < mActx.currentTime + 0.16) { sched(n, next); next += step; n++; }
    }, 25),
  };
}
function stopMusicSynth() {
  if (mSynth) { clearInterval(mSynth.id); mSynth = null; }
}

const curMusicTrack = () => M.queue[M.i] || null;
function isPipedMusicTrack(t) {
  return Boolean(t && t.url && t.url.includes('/api/bridge/stream/'));
}
function syncMusicNativeLoop() {
  const t = curMusicTrack();
  // Native gapless loop for local/direct audio; keep false for piped streams so `ended` triggers a fresh pipe reload
  musicAudio.loop = Boolean(M.repeat === 'one' && M.mode === 'real' && t && !isPipedMusicTrack(t));
}
function buildPipedAudioUrl(baseUrl, startSec = 0) {
  const u = new URL(baseUrl, location.origin);
  u.searchParams.set('audio', '1');
  if (startSec > 0) u.searchParams.set('t', String(Math.floor(startSec)));
  else u.searchParams.delete('t');
  u.searchParams.set('r', String(Date.now()));
  return u.pathname + u.search;
}
function getMusicTime() {
  return M.mode === 'real'
    ? (mOffsetSec + (musicAudio.currentTime || 0))
    : (M.mode === 'synth' && mActx ? Math.max(0, mActx.currentTime - mSynthT0) : 0);
}
function getMusicDur() {
  const t = curMusicTrack();
  if (M.mode === 'real') {
    if (isPipedMusicTrack(t) && t.duration > 0) return t.duration;
    if (isFinite(musicAudio.duration) && musicAudio.duration > 0) return mOffsetSec + musicAudio.duration;
    return t?.duration || 0;
  }
  return t?.duration || 0;
}
function setMusicPlaying(p) {
  M.playing = Boolean(p);
  if ($('#mPlay')) $('#mPlay').innerHTML = icon(M.playing ? 'pause' : 'play');
  if ($('#stage')) $('#stage').classList.toggle('playing', M.playing);
  if ($('#miniEq')) $('#miniEq').classList.toggle('off', !M.playing);
  if ($('#miniNow')) $('#miniNow').hidden = M.i < 0;
  renderMusicTracks();
}
function pauseMusicPlayback() {
  if (!M.playing) return;
  if (M.mode === 'real') musicAudio.pause();
  else if (M.mode === 'synth' && mActx) mActx.suspend().catch(() => {});
  setMusicPlaying(false);
}
function loadMusicAt(i, startSec = 0) {
  const t = M.queue[i];
  if (!t) return;
  if (!video.paused) video.pause();
  ensureMusicAudio();
  if (mActx && mActx.state === 'suspended') mActx.resume().catch(() => {});
  M.i = i;
  stopMusicSynth();
  musicAudio.pause();
  const seekStart = Math.max(0, Math.floor(Number(startSec) || 0));
  $('#mSeek').disabled = false;
  $('#mSpeed').disabled = false;
  if (t.url) {
    M.mode = 'real';
    if (isPipedMusicTrack(t)) {
      mOffsetSec = seekStart;
      $('#mLabel').textContent = seekStart > 0 ? `Seeking to ${fmt(seekStart)}…` : 'Buffering stream…';
      musicAudio.src = buildPipedAudioUrl(t.url, seekStart);
      musicAudio.load();
    } else {
      mOffsetSec = 0;
      const sameSrc = musicAudio.getAttribute('src') === t.url;
      if (!sameSrc) {
        musicAudio.src = t.url;
        musicAudio.load();
      }
      try { musicAudio.currentTime = seekStart; } catch {}
      $('#mLabel').textContent = t.source === 'stream' ? 'Streaming' : 'Now playing';
    }
    syncMusicNativeLoop();
    musicAudio.playbackRate = +$('#mSpeed').value || 1;
    musicAudio.play().catch(err => {
      if (err && err.name === 'AbortError') return;
      const onReady = () => {
        musicAudio.removeEventListener('canplay', onReady);
        if (M.playing) musicAudio.play().catch(() => {});
      };
      musicAudio.addEventListener('canplay', onReady, { once: true });
    });
  } else {
    mOffsetSec = 0;
    M.mode = 'synth';
    syncMusicNativeLoop();
    startMusicSynth(t.seed || 1);
    $('#mSeek').disabled = true;
    $('#mSpeed').disabled = true;
    $('#mSpeed').value = '1';
    $('#mLabel').textContent = 'Demo beat';
  }
  $('#mTitle').textContent = t.title || 'Untitled';
  $('#mArtist').textContent = (t.artist || 'Local music') + (t.album ? ` · ${t.album}` : '') + (t.url ? '' : ' · synthesized');
  if ($('#miniTitle')) $('#miniTitle').textContent = t.title || 'Music';
  setMusicArtwork(resolveTrackThumb(t));
  updateMusicBufferedBar();
  setMusicPlaying(true);
  musicTick();
}
function seekMusicTo(targetSec) {
  const t = curMusicTrack();
  if (!t || M.mode !== 'real') return;
  const dur = getMusicDur();
  const clamped = dur > 0 ? Math.max(0, Math.min(dur - 0.5, targetSec)) : Math.max(0, targetSec);
  if (isPipedMusicTrack(t)) {
    loadMusicAt(M.i, clamped);
    return;
  }
  try { musicAudio.currentTime = clamped; } catch {}
  $('#mElapsed').textContent = fmt(clamped);
  if (dur > 0) {
    const p = Math.min(1000, (clamped / dur) * 1000);
    $('#mSeek').value = p;
    $('#mSeek').style.setProperty('--fill', (p / 10) + '%');
  }
  updateMusicBufferedBar();
}
function toggleMusicPlay() {
  if (M.i < 0) {
    if (!M.queue.length) {
      toast('Pick a track or paste an audio link to stream');
      $('#musicUrl')?.focus();
      return;
    }
    return loadMusicAt(0);
  }
  ensureMusicAudio();
  if (M.mode === 'real') {
    if (musicAudio.paused) {
      if (!video.paused) video.pause();
      if (mActx) mActx.resume().catch(() => {});
      if (musicAudio.ended && isPipedMusicTrack(curMusicTrack())) {
        loadMusicAt(M.i, 0);
      } else {
        musicAudio.play().catch(() => {});
      }
    } else {
      musicAudio.pause();
    }
  } else if (M.mode === 'synth') {
    if (M.playing) {
      if (mActx) mActx.suspend().catch(() => {});
      setMusicPlaying(false);
    } else {
      if (!video.paused) video.pause();
      if (mActx) mActx.resume().catch(() => {});
      setMusicPlaying(true);
    }
  }
}
function nextMusicTrack(auto) {
  if (!M.queue.length) return;
  if (auto && M.repeat === 'one') return loadMusicAt(M.i, 0);
  let idx = M.shuffle && M.queue.length > 1
    ? (() => { let r; do { r = Math.floor(Math.random() * M.queue.length); } while (r === M.i); return r; })()
    : M.i + 1;
  if (idx >= M.queue.length) {
    if (M.repeat === 'all' || !auto) idx = 0;
    else {
      setMusicPlaying(false);
      if (M.mode === 'synth' && mActx) mActx.suspend().catch(() => {});
      else musicAudio.pause();
      return;
    }
  }
  loadMusicAt(idx, 0);
}
function prevMusicTrack() {
  if (M.i < 0 || !M.queue.length) return;
  if (getMusicTime() > 3) {
    if (M.mode === 'real') seekMusicTo(0);
    else loadMusicAt(M.i, 0);
    return;
  }
  loadMusicAt((M.i - 1 + M.queue.length) % M.queue.length, 0);
}

musicAudio.addEventListener('play', () => {
  if (M.mode === 'real') setMusicPlaying(true);
});
musicAudio.addEventListener('playing', () => {
  const t = curMusicTrack();
  if (M.mode === 'real' && t) {
    $('#mLabel').textContent = t.source === 'stream' ? 'Streaming' : 'Now playing';
    setMusicPlaying(true);
  }
});
musicAudio.addEventListener('waiting', () => {
  if (M.mode === 'real' && !musicAudio.paused) $('#mLabel').textContent = 'Buffering stream…';
});
musicAudio.addEventListener('pause', () => { if (M.mode === 'real' && !musicAudio.ended) setMusicPlaying(false); });
musicAudio.addEventListener('ended', () => {
  const cur = curMusicTrack();
  if (cur && cur.serverTrack) API.musicHistory(cur.id, 0, true).catch(() => {});
  nextMusicTrack(true);
});
musicAudio.addEventListener('error', () => {
  if (musicAudio.getAttribute('src')) toast('Cannot play this audio (unsupported format or network error)');
});

function updateMusicBufferedBar() {
  const bar = $('#mBufferedBar');
  if (!bar) return;
  const dur = getMusicDur();
  if (M.mode !== 'real' || !dur || !musicAudio.buffered.length) {
    bar.style.left = '0%';
    bar.style.width = '0%';
    return;
  }
  const t = musicAudio.currentTime || 0;
  let start = 0, end = 0;
  for (let i = 0; i < musicAudio.buffered.length; i++) {
    const s = musicAudio.buffered.start(i), e = musicAudio.buffered.end(i);
    if (s <= t + 0.5 && e >= end) { start = s; end = e; }
  }
  if (end <= 0) {
    start = musicAudio.buffered.start(musicAudio.buffered.length - 1);
    end = musicAudio.buffered.end(musicAudio.buffered.length - 1);
  }
  const absStart = mOffsetSec + start;
  const absEnd = Math.min(dur, mOffsetSec + end);
  bar.style.left = Math.max(0, Math.min(100, (absStart / dur) * 100)) + '%';
  bar.style.width = Math.max(0, Math.min(100, ((absEnd - absStart) / dur) * 100)) + '%';
}

musicAudio.addEventListener('progress', updateMusicBufferedBar);
musicAudio.addEventListener('loadedmetadata', updateMusicBufferedBar);
musicAudio.addEventListener('canplay', updateMusicBufferedBar);
musicAudio.addEventListener('timeupdate', updateMusicBufferedBar);

function musicTick() {
  if (M.i < 0) return;
  const d = getMusicDur(), t = getMusicTime();
  if (!mSeeking) {
    $('#mElapsed').textContent = fmt(t);
    $('#mDuration').textContent = fmt(d);
    const p = d ? Math.min(1000, (t / d) * 1000) : 0;
    $('#mSeek').value = p;
    $('#mSeek').style.setProperty('--fill', (p / 10) + '%');
  }
  if (M.mode === 'real' && M.playing && Date.now() - mLastHistSave > 6000) {
    const cur = curMusicTrack();
    if (cur && cur.serverTrack) {
      mLastHistSave = Date.now();
      API.musicHistory(cur.id, t, false).catch(() => {});
    }
  }
  if (M.mode === 'synth' && M.playing && d && t >= d) nextMusicTrack(true);
}
setInterval(musicTick, 250);

function commitMusicSeek(rawVal) {
  const d = getMusicDur();
  const pct = Math.max(0, Math.min(1000, Number(rawVal) || 0));
  $('#mSeek').style.setProperty('--fill', (pct / 10) + '%');
  if (M.mode === 'real' && d > 0) {
    seekMusicTo((pct / 1000) * d);
  }
}

$('#mSeek')?.addEventListener('pointerdown', () => { mSeeking = true; });
addEventListener('pointerup', () => { if (mSeeking) mSeeking = false; });
addEventListener('pointercancel', () => { if (mSeeking) mSeeking = false; });
$('#mSeek')?.addEventListener('input', e => {
  const val = Number(e.target.value) || 0;
  e.target.style.setProperty('--fill', (val / 10) + '%');
  const d = getMusicDur();
  if (d > 0) $('#mElapsed').textContent = fmt((val / 1000) * d);
});
$('#mSeek')?.addEventListener('change', e => {
  mSeeking = false;
  commitMusicSeek(e.target.value);
});
$('#mSeekWrap')?.addEventListener('mousemove', e => {
  const tip = $('#mSeekTooltip');
  const d = getMusicDur();
  if (!tip || M.mode !== 'real' || !d) { if (tip) tip.hidden = true; return; }
  const r = e.currentTarget.getBoundingClientRect();
  const frac = Math.max(0, Math.min(1, (e.clientX - r.left) / r.width));
  tip.textContent = fmt(frac * d);
  tip.style.left = (frac * 100) + '%';
  tip.hidden = false;
});
$('#mSeekWrap')?.addEventListener('mouseleave', () => {
  const tip = $('#mSeekTooltip');
  if (tip) tip.hidden = true;
});
$('#mPlay')?.addEventListener('click', toggleMusicPlay);
$('#mNext')?.addEventListener('click', () => nextMusicTrack(false));
$('#mPrev')?.addEventListener('click', prevMusicTrack);
$('#mShuffle')?.addEventListener('click', e => {
  M.shuffle = !M.shuffle;
  e.currentTarget.classList.toggle('on', M.shuffle);
  e.currentTarget.setAttribute('aria-pressed', String(M.shuffle));
});
$('#mRepeat')?.addEventListener('click', e => {
  // First click immediately enables looping the current track (Repeat: one), then Repeat: all, then off
  M.repeat = { off: 'one', one: 'all', all: 'off' }[M.repeat];
  syncMusicNativeLoop();
  const b = e.currentTarget;
  b.dataset.repeat = M.repeat;
  b.classList.toggle('on', M.repeat !== 'off');
  b.setAttribute('aria-pressed', String(M.repeat !== 'off'));
  b.setAttribute('aria-label', 'Repeat: ' + M.repeat);
  b.title = M.repeat === 'one' ? 'Loop current track (Repeat: one)' : (M.repeat === 'all' ? 'Loop all tracks (Repeat: all)' : 'Repeat: off');
  toast(M.repeat === 'one' ? 'Loop current track (1)' : (M.repeat === 'all' ? 'Loop all tracks' : 'Loop off'));
});
$('#mVol')?.addEventListener('input', e => {
  mVol = +e.target.value;
  mMuted = false;
  $('#mMute').innerHTML = icon('volume');
  e.target.style.setProperty('--fill', (mVol * 100) + '%');
  applyMusicVol();
});
$('#mMute')?.addEventListener('click', () => {
  mMuted = !mMuted;
  $('#mMute').innerHTML = icon(mMuted ? 'mute' : 'volume');
  applyMusicVol();
});
$('#mSpeed')?.addEventListener('change', e => { musicAudio.playbackRate = +e.target.value || 1; });
addEventListener('keydown', e => {
  if (/INPUT|SELECT|TEXTAREA/.test(e.target.tagName) || $('#view-music')?.hidden || document.querySelector('dialog[open]')) return;
  const k = e.key.toLowerCase();
  if (k === ' ') { e.preventDefault(); toggleMusicPlay(); }
  else if (k === 'n') nextMusicTrack(false);
  else if (k === 'p' && M.i >= 0) prevMusicTrack();
  else if (e.key === 'ArrowRight' && M.mode === 'real') seekMusicTo(getMusicTime() + 5);
  else if (e.key === 'ArrowLeft' && M.mode === 'real') seekMusicTo(getMusicTime() - 5);
  else if (k === 'm') $('#mMute')?.click();
});

function renderMusicPlaylists() {
  const wrap = $('#mPlaylists');
  if (!wrap) return;
  const chips = [
    `<button type="button" class="music-pl-chip ${!M.activePlaylistId ? 'active' : ''}" data-pl="">All tracks</button>`,
    ...M.playlists.map(pl => `<span class="music-pl-chip ${M.activePlaylistId === pl.id ? 'active' : ''}" data-pl="${esc(pl.id)}">
      <button type="button" data-pl-select="${esc(pl.id)}">${esc(pl.name)} (${pl.trackIds.length})</button>
      <button type="button" class="music-pl-del" data-pl-del="${esc(pl.id)}" title="Delete playlist (keeps files safe)" aria-label="Delete playlist ${esc(pl.name)}">×</button>
    </span>`),
  ];
  wrap.innerHTML = chips.join('');
}

$('#mPlaylists')?.addEventListener('click', async e => {
  const del = e.target.closest('[data-pl-del]');
  if (del) {
    e.stopPropagation();
    try {
      const res = await API.deletePlaylist(del.dataset.plDel);
      M.playlists = res.playlists || [];
      if (M.activePlaylistId === del.dataset.plDel) M.activePlaylistId = null;
      renderMusicPlaylists();
      renderLibrary();
      toast('Playlist deleted (audio files untouched)');
    } catch (err) { toast(err.message); }
    return;
  }
  const sel = e.target.closest('[data-pl-select]') || e.target.closest('[data-pl]');
  if (!sel) return;
  M.activePlaylistId = sel.dataset.plSelect ?? sel.dataset.pl ?? '';
  if (!M.activePlaylistId) M.activePlaylistId = null;
  renderMusicPlaylists();
  renderLibrary();
});

function togglePlaylistForm(show) {
  const form = $('#mPlaylistForm');
  const btn = $('#mNewPlaylist');
  if (!form || !btn) return;
  form.hidden = !show;
  btn.hidden = show;
  if (show) {
    $('#mPlaylistInput').value = '';
    $('#mPlaylistInput').focus();
  }
}

$('#mNewPlaylist')?.addEventListener('click', () => togglePlaylistForm(true));
$('#mPlaylistCancel')?.addEventListener('click', () => togglePlaylistForm(false));
$('#mPlaylistInput')?.addEventListener('keydown', e => {
  if (e.key === 'Escape') { e.preventDefault(); togglePlaylistForm(false); }
});
$('#mPlaylistForm')?.addEventListener('submit', async e => {
  e.preventDefault();
  const name = ($('#mPlaylistInput')?.value || '').trim();
  if (!name) return;
  const cur = curMusicTrack();
  const initialIds = cur && cur.serverTrack ? [cur.id] : [];
  try {
    const res = await API.createPlaylist(name, initialIds);
    M.playlists = res.playlists || [];
    M.activePlaylistId = res.playlist?.id || null;
    togglePlaylistForm(false);
    renderMusicPlaylists();
    renderLibrary();
    toast(`Playlist "${name}" created`);
  } catch (err) { toast(err.message); }
});

function renderMusicRecent() {
  const box = $('#mRecent');
  if (!box) return;
  if ($('#clearMusicRecent')) $('#clearMusicRecent').disabled = musicRecent.length === 0;
  box.innerHTML = musicRecent.length
    ? musicRecent.map((r, i) => `<button type="button" class="recent-card" data-mrec="${i}" title="${esc(r.title)}">
        <span class="recent-badge" style="--h:${(i * 67 + 28) % 360}">${icon('music')}</span>
        <span class="recent-copy"><b>${esc(r.title)}</b><span class="muted">${esc(r.artist || r.host || 'Online audio')}${r.duration ? ' · ' + fmt(r.duration) : ''}</span></span>
      </button>`).join('')
    : '<p class="muted">Audio streams you play will appear here. Local audio files live in <b>Library → Audios</b>.</p>';
  $$('[data-mrec]', box).forEach(p => p.addEventListener('click', () => {
    const item = musicRecent[+p.dataset.mrec];
    if (!item?.url) return;
    $('#musicUrl').value = item.url;
    $('#musicForm')?.requestSubmit();
  }));
}

$('#clearMusicRecent')?.addEventListener('click', () => {
  musicRecent = [];
  store.set('musicRecent', musicRecent);
  renderMusicRecent();
  if (!$('#view-overview').hidden) renderOverview();
  API.clearRecentStreams('audio').catch(() => {});
});

$('#openLibAudios')?.addEventListener('click', () => {
  setLibraryKind('audios');
  location.hash = '#library';
});

function renderMusicTracks() {
  const box = $('#trackList');
  if (!box) return 0;
  const activePl = M.activePlaylistId ? M.playlists.find(p => p.id === M.activePlaylistId) : null;
  const plSet = activePl ? new Set(activePl.trackIds) : null;
  const q = query.trim().toLowerCase();
  const playingId = curMusicTrack()?.id || null;

  const list = M.libraryTracks
    .filter(t => {
      if (plSet && !plSet.has(t.id)) return false;
      if (src !== 'all' && t.source !== src) return false;
      if (filter === 'favorites' && !M.favorites.has(t.id)) return false;
      if (filter === 'progress' && !(t.position > 0)) return false;
      if (q && !`${t.title} ${t.artist} ${t.album || ''}`.toLowerCase().includes(q)) return false;
      return true;
    });

  if (libSort === 'title') {
    list.sort((a, b) => a.title.localeCompare(b.title, undefined, { numeric: true, sensitivity: 'base' }));
  } else if (libSort === 'size') {
    list.sort((a, b) => (b.size || 0) - (a.size || 0));
  } else {
    list.sort((a, b) => (b.mtimeMs || 0) - (a.mtimeMs || 0));
  }

  if ($('#audioCount')) $('#audioCount').textContent = list.length + ' audio' + (list.length === 1 ? '' : 's');

  box.innerHTML = list.length
    ? list.map((t, idx) => {
      const isFav = M.favorites.has(t.id);
      const isCurrent = playingId === t.id;
      const favBtn = `<button type="button" class="track-fav ${isFav ? 'on' : ''}" data-mfav="${esc(t.id)}" aria-label="${isFav ? 'Remove favorite' : 'Add favorite'}" title="${isFav ? 'Unfavorite' : 'Favorite'}">${icon('heart')}</button>`;
      const plBtn = M.playlists.length
        ? (activePl
          ? `<button type="button" class="track-pl-btn" data-mpl-rem="${esc(t.id)}" title="Remove from ${esc(activePl.name)}" aria-label="Remove from playlist">−</button>`
          : `<button type="button" class="track-pl-btn" data-mpl-add="${esc(t.id)}" title="Add to ${esc(M.playlists[0].name)}" aria-label="Add to playlist">+</button>`)
        : '';
      const thumbSrc = t.thumbUrl || `/api/music/thumb/${t.id}`;
      return `<div class="track ${isCurrent ? 'current' : ''}" data-mid="${esc(t.id)}" role="button" tabindex="0">
        <span class="track-thumb"><img src="${esc(thumbSrc)}" alt="" loading="lazy"><span class="idx">${isCurrent ? `<span class="eqbars ${M.playing ? '' : 'off'}"><i></i><i></i><i></i><i></i></span>` : (idx + 1)}</span></span>
        <span class="track-meta"><b>${esc(t.title)}</b><span class="muted">${esc(t.artist)}${t.album ? ' · ' + esc(t.album) : ''} · ${esc(t.source)}</span></span>
        <span class="badge">${esc(t.codec || t.source)}</span>
        <span class="muted">${t.duration ? fmt(t.duration) : '—'}</span>
        <span class="track-actions">${plBtn}${favBtn}</span>
      </div>`;
    }).join('')
    : '<div class="empty-state"><p>No local audio files found in your Audios folder yet.</p></div>';
  $$('.track-thumb img', box).forEach(img => {
    img.addEventListener('error', () => img.remove(), { once: true });
  });
  return list.length;
}

function playLocalAudioById(id) {
  const idx = M.libraryTracks.findIndex(t => t.id === id);
  if (idx < 0) return;
  M.queue = [...M.libraryTracks];
  location.hash = '#music';
  loadMusicAt(idx, 0);
}

$('#trackList')?.addEventListener('click', async e => {
  const plAdd = e.target.closest('[data-mpl-add]');
  if (plAdd && M.playlists.length) {
    e.stopPropagation();
    const targetPl = M.playlists[0];
    try {
      const res = await API.updatePlaylist(targetPl.id, { addTrackId: plAdd.dataset.mplAdd });
      M.playlists = res.playlists || [];
      renderMusicPlaylists();
      renderLibrary();
      toast(`Added to "${targetPl.name}"`);
    } catch (err) { toast(err.message); }
    return;
  }
  const plRem = e.target.closest('[data-mpl-rem]');
  if (plRem && M.activePlaylistId) {
    e.stopPropagation();
    try {
      const res = await API.updatePlaylist(M.activePlaylistId, { removeTrackId: plRem.dataset.mplRem });
      M.playlists = res.playlists || [];
      renderMusicPlaylists();
      renderLibrary();
      toast('Removed from playlist');
    } catch (err) { toast(err.message); }
    return;
  }
  const fav = e.target.closest('[data-mfav]');
  if (fav) {
    e.stopPropagation();
    const id = fav.dataset.mfav;
    const action = M.favorites.has(id) ? 'remove' : 'add';
    try {
      const res = await API.musicFav(id, action);
      M.favorites = new Set(res.favorites || []);
      renderLibrary();
    } catch (err) { toast(err.message); }
    return;
  }
  const row = e.target.closest('[data-mid]');
  if (row) playLocalAudioById(row.dataset.mid);
});
$('#trackList')?.addEventListener('keydown', e => {
  if (e.key === 'Enter' || e.key === ' ') {
    const row = e.target.closest('[data-mid]');
    if (row) { e.preventDefault(); playLocalAudioById(row.dataset.mid); }
  }
});

function addMusicTrack(t, play = true) {
  M.queue.push(t);
  renderMusicTracks();
  if (play) loadMusicAt(M.queue.length - 1);
}
function addMusicDemo() {
  const n = M.queue.filter(t => t.title.startsWith('Demo beat')).length + 1;
  addMusicTrack({
    id: 'demo-' + Date.now(),
    title: 'Demo beat ' + n,
    artist: 'Synthesized in your browser',
    duration: 150,
    source: 'local',
    codec: 'SYNTH',
    seed: Math.floor(Math.random() * 20) + 1,
    url: null,
    serverTrack: false,
  }, true);
}
let mInspectedMeta = null;
let mInspectedUrl = '';

function clearMusicPreview() {
  mInspectedMeta = null;
  mInspectedUrl = '';
  if ($('#mPreview')) $('#mPreview').hidden = true;
}

$('#mPaste')?.addEventListener('click', async () => {
  try {
    const pasted = (await navigator.clipboard.readText()).trim();
    if (pasted !== $('#musicUrl').value.trim()) clearMusicPreview();
    $('#musicUrl').value = pasted;
    $('#musicUrl').focus();
  } catch {
    toast('Clipboard blocked — paste manually');
    $('#musicUrl')?.focus();
  }
});

$('#musicUrl')?.addEventListener('input', () => {
  const cur = $('#musicUrl').value.trim();
  if (mInspectedMeta && (!cur || cur !== mInspectedUrl)) clearMusicPreview();
});

$('#mPreviewClose')?.addEventListener('click', clearMusicPreview);

$('#mInspect')?.addEventListener('click', async () => {
  const url = $('#musicUrl').value.trim();
  if (!url) return toast('Enter an audio URL first');
  $('#mInspect').disabled = true;
  if ($('#mInspectText')) $('#mInspectText').textContent = 'Inspecting…';
  toast('Inspecting audio metadata…');
  try {
    const info = await API.inspect(url);
    mInspectedMeta = info;
    mInspectedUrl = url;
    $('#mPreview').hidden = false;
    $('#mPrevThumb').src = info.thumbnail || '';
    $('#mPrevTitle').textContent = info.title || 'Untitled';
    const durText = info.duration ? fmt(info.duration) : (info.durationString || '');
    $('#mPrevMeta').textContent = `${info.uploader || 'Unknown'}${durText ? ' · ' + durText : ''}${info.isPlaylist ? ` · Playlist (${info.entryCount || info.playlistCount || ''})` : ''}`;
    toast(`Inspected: ${info.title || 'Audio link'}`);
  } catch (err) {
    clearMusicPreview();
    toast(err.message || 'Inspect failed');
  } finally {
    $('#mInspect').disabled = false;
    if ($('#mInspectText')) $('#mInspectText').textContent = 'Inspect';
  }
});

$('#mPrevStream')?.addEventListener('click', () => {
  if (mInspectedUrl) $('#musicUrl').value = mInspectedUrl;
  $('#musicForm')?.requestSubmit();
});

$('#mPrevDownload')?.addEventListener('click', async () => {
  const url = mInspectedUrl || $('#musicUrl').value.trim();
  if (!url) return;
  try {
    await API.startDownload({
      url,
      mode: 'audio',
      quality: 'best',
      container: 'mp3',
      subtitles: false,
      saveThumbnail: true,
      embedThumbnail: true,
      title: mInspectedMeta?.title || '',
      thumbnail: mInspectedMeta?.thumbnail || '',
      uploader: mInspectedMeta?.uploader || '',
      durationString: mInspectedMeta?.durationString || '',
    });
    toast('Audio download queued to Audios folder');
  } catch (err) {
    toast(err.message || 'Failed to queue audio download');
  }
});

$('#musicForm')?.addEventListener('submit', async e => {
  e.preventDefault();
  const url = $('#musicUrl').value.trim();
  if (!url) return;
  const submitBtn = $('#musicForm button[type="submit"]');
  if (submitBtn) submitBtn.disabled = true;
  $('#mLabel').textContent = 'Resolving audio…';
  try {
    const r = await API.resolveAudio(url);
    const streamThumb = r.thumbnail || (mInspectedUrl === url ? mInspectedMeta?.thumbnail : '') || ytThumbFromUrl(url);
    const streamTrack = {
      id: 'stream-' + r.id,
      title: r.title || 'Online audio stream',
      artist: r.artist || 'Online stream',
      duration: r.duration || 0,
      source: 'stream',
      codec: r.codec || 'AUDIO',
      url: r.streamUrl,
      origUrl: url,
      thumbnail: streamThumb,
      serverTrack: false,
    };
    let host = '';
    try { host = new URL(url).hostname; } catch {}
    musicRecent = [
      { url, title: streamTrack.title, artist: streamTrack.artist, thumbnail: streamThumb, host, duration: streamTrack.duration, playedAt: Date.now() },
      ...musicRecent.filter(x => x.url !== url),
    ].slice(0, 16);
    store.set('musicRecent', musicRecent);
    renderMusicRecent();
    if (!$('#view-overview').hidden) renderOverview();

    M.queue = [streamTrack];
    loadMusicAt(0, 0);
    $('#musicUrl').value = '';
    clearMusicPreview();
  } catch (err) {
    $('#mLabel').textContent = 'Ready';
    toast(err.message || 'Unable to stream audio URL');
  } finally {
    if (submitBtn) submitBtn.disabled = false;
  }
});

async function loadMusicLibrary(refresh = false) {
  try {
    const data = await API.musicTracks(refresh);
    const currentId = curMusicTrack()?.id || null;
    const serverTracks = (data.tracks || []).map(t => ({ ...t, url: t.audioUrl || t.url, thumbUrl: t.thumbUrl || `/api/music/thumb/${t.id}`, serverTrack: true }));
    M.libraryTracks = serverTracks;
    // If the active playback queue is local tracks, keep it synced cleanly
    if (M.queue.length && M.queue.every(t => t.serverTrack)) {
      M.queue = [...serverTracks];
      M.i = currentId ? M.queue.findIndex(t => t.id === currentId) : -1;
    }
    M.favorites = new Set(data.favorites || []);
    M.playlists = Array.isArray(data.playlists) ? data.playlists : [];
    renderMusicPlaylists();
    renderLibrary();
  } catch {}
}

/* --- Web Audio Visualizer (Bars / Mirror / Wave / Orb, 8-Band Studio Meters, Beat/BPM, Reduced-Motion Safe) --- */
const mCv = $('#viz');
const mG = mCv ? mCv.getContext('2d') : null;
const mStage = $('#stage');
const METER_BANDS = [
  [20, 60, 1.45],
  [60, 160, 1.5],
  [160, 400, 1.6],
  [400, 1000, 1.7],
  [1000, 2500, 1.85],
  [2500, 5500, 2.05],
  [5500, 10000, 2.35],
  [10000, 18000, 2.75],
];
const mBandNodes = METER_BANDS.map((_, idx) => {
  const wrap = $(`.meter-band[data-band="${idx}"]`);
  return {
    wrap,
    bar: $(`#mBand${idx}`),
    val: wrap ? wrap.querySelector('.meter-val') : null,
    tag: wrap ? wrap.querySelector('.meter-eq-tag') : null,
  };
});
const mBeatDot = $('#beatDot');
const mBpmEl = $('#bpmReadout');
const mEqResetBtn = $('#eqResetBtn');
const mVizHud = $('#vizHud');

function syncEqUI() {
  let anyBoost = false;
  mBandNodes.forEach((n, i) => {
    const on = mEqBoosts[i];
    if (on) anyBoost = true;
    if (n.wrap) {
      n.wrap.classList.toggle('boosted', on);
      n.wrap.setAttribute('aria-pressed', String(on));
    }
    if (n.tag) n.tag.hidden = !on;
  });
  if (mEqResetBtn) mEqResetBtn.hidden = !anyBoost;
}
syncEqUI();

function resetAllEq(silent = false) {
  for (let i = 0; i < mEqBoosts.length; i++) mEqBoosts[i] = false;
  store.set('eqBoosts', mEqBoosts);
  applyEqGains();
  syncEqUI();
  if (!silent) toast('EQ reset to flat');
}

$('#mMeters')?.addEventListener('click', e => {
  const btn = e.target.closest('.meter-band[data-band]');
  if (!btn) return;
  const idx = Number(btn.dataset.band);
  if (!Number.isInteger(idx) || idx < 0 || idx >= mEqBoosts.length) return;
  mEqBoosts[idx] = !mEqBoosts[idx];
  store.set('eqBoosts', mEqBoosts);
  applyEqGains();
  syncEqUI();
  toast(`${EQ_NAMES[idx]} ${mEqBoosts[idx] ? '+5dB EQ boost ON' : 'EQ flat'}`);
});
mEqResetBtn?.addEventListener('click', () => resetAllEq(false));

function spawnVizRipple(x, y) {
  if (mReducedMotionMQ.matches) return;
  mRipples.push({ x, y, r: 8, alpha: 0.85 });
  if (mRipples.length > 6) mRipples.shift();
}

const mDiscEl = $('#mDisc');
const mDiscArt = $('#mDiscArt');
const mOrbArt = $('#orbArt');
const mOrbArtImg = $('#orbArtImg');

function ytThumbFromUrl(rawUrl) {
  if (!rawUrl || typeof rawUrl !== 'string') return '';
  try {
    const u = new URL(rawUrl);
    const h = u.hostname.replace(/^www\./, '').toLowerCase();
    let id = '';
    if (h === 'youtu.be') id = u.pathname.slice(1).split('/')[0];
    else if (h === 'youtube.com' || h === 'm.youtube.com' || h === 'music.youtube.com') {
      id = u.searchParams.get('v') || (u.pathname.startsWith('/shorts/') ? u.pathname.split('/')[2] : '');
    }
    if (id && /^[a-zA-Z0-9_-]{11}$/.test(id)) return `https://i.ytimg.com/vi/${id}/hqdefault.jpg`;
  } catch {}
  return '';
}

function resolveTrackThumb(t) {
  if (!t) return '';
  if (t.thumbnail) return t.thumbnail;
  if (t.thumbUrl) return t.thumbUrl;
  const fromOrig = ytThumbFromUrl(t.origUrl || t.url);
  if (fromOrig) return fromOrig;
  if (t.serverTrack && t.id) return `/api/music/thumb/${t.id}`;
  return '';
}

function syncOrbArt() {
  if (mStage && mVW && mVH) {
    const orbD = Math.max(64, Math.round(Math.min(mVW, mVH) * 0.165 * 1.88));
    mStage.style.setProperty('--orb-d', orbD + 'px');
  }
  if (mOrbArt) mOrbArt.hidden = !(mHasArt && mVizMode === 'orb');
}

function setMusicArtwork(src) {
  const clear = () => {
    mHasArt = false;
    if (mDiscEl) mDiscEl.classList.remove('has-art');
    if (mDiscArt) { mDiscArt.hidden = true; mDiscArt.removeAttribute('src'); }
    if (mOrbArtImg) mOrbArtImg.removeAttribute('src');
    syncOrbArt();
  };
  if (!src) return clear();
  const probe = new Image();
  probe.onload = () => {
    mHasArt = true;
    if (mDiscArt) { mDiscArt.src = src; mDiscArt.hidden = false; }
    if (mDiscEl) mDiscEl.classList.add('has-art');
    if (mOrbArtImg) mOrbArtImg.src = src;
    syncOrbArt();
  };
  probe.onerror = clear;
  probe.src = src;
}

function cycleVizMode() {
  const order = ['mirror', 'bars', 'wave', 'orb'];
  const next = order[(order.indexOf(mVizMode) + 1) % order.length];
  mVizMode = next;
  store.set('vizModeV2', mVizMode);
  syncVizModeButtons();
  toast('Visualizer: ' + next.charAt(0).toUpperCase() + next.slice(1));
}

if (mStage) {
  mStage.addEventListener('pointermove', e => {
    const r = mStage.getBoundingClientRect();
    mPointer.x = e.clientX - r.left;
    mPointer.y = e.clientY - r.top;
    mPointer.active = true;
    if (mVizHud) {
      const ratio = Math.max(0, Math.min(1, mPointer.x / Math.max(1, r.width)));
      const hz = Math.round(25 * Math.pow(16000 / 25, ratio));
      mVizHud.textContent = hz >= 1000 ? (hz / 1000).toFixed(1) + ' kHz' : hz + ' Hz';
      mVizHud.hidden = false;
    }
  });
  mStage.addEventListener('pointerleave', () => {
    mPointer.active = false;
    if (mVizHud) mVizHud.hidden = true;
  });
  let stageClickTimer = 0;
  mStage.addEventListener('click', e => {
    if (e.target.closest('#vizModes,#discToggle,button')) return;
    clearTimeout(stageClickTimer);
    if (e.detail > 1) return;
    const r = mStage.getBoundingClientRect();
    spawnVizRipple(e.clientX - r.left, e.clientY - r.top);
    stageClickTimer = setTimeout(() => {
      if (M.queue.length || M.libraryTracks.length) toggleMusicPlay();
    }, 260);
  });
  mStage.addEventListener('dblclick', e => {
    if (e.target.closest('#vizModes,#discToggle,button')) return;
    clearTimeout(stageClickTimer);
    const r = mStage.getBoundingClientRect();
    spawnVizRipple(e.clientX - r.left, e.clientY - r.top);
    cycleVizMode();
  });
}
$('#discToggle')?.addEventListener('click', e => {
  e.stopPropagation();
  if (mStage) spawnVizRipple(mVW / 2, mVH * 0.6);
  if (M.queue.length || M.libraryTracks.length) toggleMusicPlay();
});

function syncVizModeButtons() {
  $$('#vizModes .seg-btn').forEach(x => x.classList.toggle('active', x.dataset.viz === mVizMode));
  syncOrbArt();
}
syncVizModeButtons();

function resizeViz() {
  if (!mCv || !mG) return;
  const r = mCv.getBoundingClientRect();
  if (!r.width) return;
  const dpr = Math.min(devicePixelRatio || 1, 2);
  mVW = r.width;
  mVH = r.height;
  mCv.width = Math.round(mVW * dpr);
  mCv.height = Math.round(mVH * dpr);
  mG.setTransform(dpr, 0, 0, dpr, 0, 0);
  syncOrbArt();
}
addEventListener('resize', resizeViz);

$('#vizModes')?.addEventListener('click', e => {
  const b = e.target.closest('[data-viz]');
  if (!b || !VIZ_MODES.has(b.dataset.viz)) return;
  mVizMode = b.dataset.viz;
  store.set('vizModeV2', mVizMode);
  syncVizModeButtons();
});
if ($('#optViz')) {
  $('#optViz').checked = mVizOn;
  $('#optViz').addEventListener('change', e => {
    mVizOn = e.target.checked;
    store.set('viz', mVizOn);
    if (!mVizOn) {
      stopVizLoop();
      if (mG) {
        mG.clearRect(0, 0, mVW, mVH);
        if (mStage) mStage.style.setProperty('--beat', '0');
      }
    } else if (!$('#view-music')?.hidden && !document.hidden) {
      startVizLoop();
    }
  });
}

function mSample(t) {
  if (mAnalyser && M.playing) {
    mAnalyser.getByteFrequencyData(mFq);
    mAnalyser.getByteTimeDomainData(mWv);
    return true;
  }
  for (let i = 0; i < mFq.length; i++) {
    mFq[i] = Math.max(0, (0.09 + 0.055 * Math.sin(t * 1.6 + i * 0.042) + 0.035 * Math.sin(t * 0.85 + i * 0.11)) * 255 * Math.exp(-i / 380));
  }
  for (let i = 0; i < mWv.length; i++) mWv[i] = 128 + Math.sin(t * 2 + i * 0.02) * 6;
  return false;
}
const mBinHz = () => (mActx ? mActx.sampleRate : 48000) / 2048;
function mBand(lo, hi) {
  const b = mBinHz(), a = Math.max(1, Math.floor(lo / b)), z = Math.min(1023, Math.ceil(hi / b));
  let s = 0;
  for (let i = a; i <= z; i++) s += mFq[i];
  return s / ((z - a + 1) * 255);
}
function mSpectralFlux(lo, hi) {
  const b = mBinHz(), a = Math.max(1, Math.floor(lo / b)), z = Math.min(1023, Math.ceil(hi / b));
  let sum = 0;
  for (let i = a; i <= z; i++) {
    const diff = mFq[i] - mPrevFq[i];
    if (diff > 0) sum += diff;
  }
  return sum / ((z - a + 1) * 255);
}
function mRangeEnergy(loBin, hiBin) {
  const a = Math.max(1, loBin), z = Math.min(1023, Math.max(a, hiBin));
  let sum = 0, peak = 0;
  for (let i = a; i <= z; i++) {
    const x = mFq[i];
    sum += x;
    if (x > peak) peak = x;
  }
  const avg = sum / ((z - a + 1) * 255);
  return avg * 0.68 + (peak / 255) * 0.32;
}
function mUpdateMeters(live, reduced) {
  for (let i = 0; i < METER_BANDS.length; i++) {
    const [lo, hi, gain] = METER_BANDS[i];
    const target = live ? Math.min(1, Math.pow(mBand(lo, hi), 0.92) * gain) : 0;
    const prev = mMeterVals[i];
    const cur = target > prev ? prev + (target - prev) * 0.52 : prev + (target - prev) * 0.18;
    mMeterVals[i] = cur < 0.004 ? 0 : cur;
    if (reduced) {
      mMeterPeaks[i] = mMeterVals[i];
    } else {
      mMeterPeaks[i] = Math.max(mMeterVals[i], mMeterPeaks[i] - (live ? 0.0085 : 0.025));
      if (mMeterPeaks[i] < 0.01) mMeterPeaks[i] = 0;
    }
    const pct = Math.min(100, Math.round(mMeterVals[i] * 100));
    const pkPct = Math.min(100, Math.round(mMeterPeaks[i] * 100));
    const node = mBandNodes[i];
    if (node.bar) {
      node.bar.style.setProperty('--p', pct + '%');
      node.bar.style.setProperty('--pk', pkPct + '%');
      node.bar.style.setProperty('--pko', pkPct > 3 ? '0.85' : '0');
    }
    if (node.val) node.val.textContent = pct + '%';
    if (node.wrap) node.wrap.classList.toggle('hot', pct >= 62);
  }
}
function mRoundRect(x, y, w, h) {
  mG.beginPath();
  if (mG.roundRect) mG.roundRect(x, y, w, Math.max(h, 1), Math.min(w / 2, h / 2));
  else mG.rect(x, y, w, h);
  mG.fill();
}

function drawViz(ts) {
  if (!mG || !mVW || !mVH) return;
  const reduced = mReducedMotionMQ.matches;
  const live = mSample(ts / 1000);
  const bass = mBand(30, 150);
  const lowFlux = live ? mSpectralFlux(30, 180) : 0;
  const midFlux = live ? mSpectralFlux(180, 2400) : 0;
  const flux = lowFlux * 0.68 + midFlux * 0.32;
  mPrevFq.set(mFq);
  mBassAvg = mBassAvg * 0.95 + bass * 0.05;

  if (live) {
    mFluxHist[mFluxIdx] = flux;
    mFluxIdx = (mFluxIdx + 1) % mFluxHist.length;
    if (mFluxCount < mFluxHist.length) mFluxCount++;
  } else {
    mFluxCount = 0;
    mFluxIdx = 0;
  }

  let meanFlux = 0, stdFlux = 0;
  if (mFluxCount > 4) {
    for (let i = 0; i < mFluxCount; i++) meanFlux += mFluxHist[i];
    meanFlux /= mFluxCount;
    let sq = 0;
    for (let i = 0; i < mFluxCount; i++) {
      const d = mFluxHist[i] - meanFlux;
      sq += d * d;
    }
    stdFlux = Math.sqrt(sq / mFluxCount);
  }
  const fluxThresh = meanFlux + Math.max(0.016, stdFlux * 1.42);
  const bassThresh = mBassAvg * 1.24 + 0.045;
  const isBeat = !reduced && live && ts - mLastBeat > 195 && (
    (flux > fluxThresh && flux > 0.022) || bass > bassThresh
  );

  if (isBeat) {
    if (mLastBeat > 0) {
      const dt = ts - mLastBeat;
      if (dt >= 280 && dt <= 1250) {
        mBeatTimes.push(dt);
        if (mBeatTimes.length > 8) mBeatTimes.shift();
      }
    }
    mLastBeat = ts;
    const excess = Math.max(flux - fluxThresh, bass - bassThresh, 0);
    const strength = Math.min(1, Math.max(0.45, 0.48 + (excess / (fluxThresh + 0.04)) * 0.72));
    mPulse = Math.max(mPulse, strength);
    mGlow = Math.max(mGlow, strength * 0.96);
    if (mBeatDot) {
      mBeatDot.style.setProperty('--beat-str', strength.toFixed(2));
      mBeatDot.classList.add('hit');
      clearTimeout(mBeatHitTimer);
      mBeatHitTimer = setTimeout(() => mBeatDot.classList.remove('hit'), 115);
    }
    if (strength >= 0.72 && (mVizMode === 'orb' || mVizMode === 'mirror')) {
      spawnVizRipple(mVW / 2, mVH * (mVizMode === 'mirror' ? 0.64 : 0.6));
    }
    if (mBpmEl && mBeatTimes.length >= 3) {
      const sorted = [...mBeatTimes].sort((a, b) => a - b);
      const medDt = sorted[Math.floor(sorted.length / 2)];
      const bpm = Math.round(60000 / medDt);
      if (bpm >= 55 && bpm <= 200) mBpmEl.textContent = bpm + ' BPM';
    }
  } else if (!live && mBpmEl) {
    if (mBeatTimes.length) mBeatTimes.length = 0;
    mLastBeat = 0;
    mBpmEl.textContent = '-- BPM';
  }
  mPulse = reduced ? 0 : mPulse * 0.87;
  mGlow = reduced ? 0 : mGlow * 0.93;
  if (mPulse < 0.004) mPulse = 0;
  if (mGlow < 0.004) mGlow = 0;
  if (mStage) {
    mStage.style.setProperty('--beat', mPulse.toFixed(3));
    mStage.style.setProperty('--beat-glow', mGlow.toFixed(3));
  }
  document.documentElement.style.setProperty('--music-beat', live && !reduced ? mGlow.toFixed(3) : '0');
  mUpdateMeters(live, reduced);

  mG.clearRect(0, 0, mVW, mVH);
  const isLight = document.documentElement.dataset.theme === 'light';
  const cs = getComputedStyle(document.documentElement);
  const gold = cs.getPropertyValue('--gold').trim() || '#edb877';
  const ink = cs.getPropertyValue('--ink').trim() || '#fff';
  const cLo = isLight ? '#8f4f06' : '#b86e20';
  const cMid = isLight ? '#c2761a' : gold;
  const cHi = isLight ? '#e8a244' : '#fff0d1';
  const maxBin = Math.floor(16500 / mBinHz());
  mG.globalAlpha = 1;

  if (mVizMode === 'bars' || reduced) {
    const N = Math.max(28, Math.min(84, Math.floor(mVW / 11)));
    const bw = mVW / N;
    const floorY = mVH - 12;
    const usable = mVH * (mVW < 520 ? 0.44 : 0.56);
    const barGrad = mG.createLinearGradient(0, floorY, 0, floorY - usable);
    barGrad.addColorStop(0, cLo);
    barGrad.addColorStop(0.58, cMid);
    barGrad.addColorStop(1, cHi);

    for (let i = 0; i < N; i++) {
      const b0 = Math.floor(Math.pow(i / N, 1.55) * maxBin) + 1;
      const b1 = Math.floor(Math.pow((i + 1) / N, 1.55) * maxBin) + 1;
      const raw = Math.pow(mRangeEnergy(b0, b1), 1.15);
      const prev = mSmooth[i];
      let v = reduced ? raw : (raw > prev ? prev + (raw - prev) * 0.55 : prev + (raw - prev) * 0.22);
      mSmooth[i] = v;
      if (mPointer.active && !reduced) {
        const d = Math.abs((i + 0.5) * bw - mPointer.x);
        if (d < 95) v = Math.min(1, v + (1 - d / 95) * 0.16);
      }
      const h = Math.max(4, v * usable);
      const x = i * bw + bw * 0.16;
      const w = Math.max(2, bw * 0.68);

      mG.fillStyle = barGrad;
      mG.globalAlpha = 0.42 + v * 0.58;
      mRoundRect(x, floorY - h, w, h);

      // Subtle floor reflection
      if (!reduced) {
        mG.globalAlpha = 0.12 + v * 0.14;
        mG.fillStyle = cLo;
        mRoundRect(x, floorY + 2, w, Math.min(10, h * 0.16));

        mPeaks[i] = Math.max(v, mPeaks[i] - 0.008);
        const py = floorY - mPeaks[i] * usable - 5;
        mG.globalAlpha = 0.4 + mPeaks[i] * 0.55;
        mG.fillStyle = mPeaks[i] > 0.68 ? cHi : ink;
        mG.fillRect(x, py, w, 2);
      }
    }
  } else if (mVizMode === 'mirror') {
    const N = Math.max(28, Math.min(80, Math.floor(mVW / 12)));
    const bw = mVW / N;
    const midY = mVH * 0.64;
    const upMax = mVH * (mVW < 520 ? 0.30 : 0.36);
    const dnMax = mVH * 0.22;

    // Subtle glowing horizon
    const hz = mG.createLinearGradient(0, midY, mVW, midY);
    hz.addColorStop(0, 'transparent');
    hz.addColorStop(0.2, cMid);
    hz.addColorStop(0.5, cHi);
    hz.addColorStop(0.8, cMid);
    hz.addColorStop(1, 'transparent');
    mG.strokeStyle = hz;
    mG.lineWidth = 1.2;
    mG.globalAlpha = 0.32 + mPulse * 0.4;
    mG.beginPath();
    mG.moveTo(0, midY);
    mG.lineTo(mVW, midY);
    mG.stroke();

    const upGrad = mG.createLinearGradient(0, midY, 0, midY - upMax);
    upGrad.addColorStop(0, cLo);
    upGrad.addColorStop(0.6, cMid);
    upGrad.addColorStop(1, cHi);
    const dnGrad = mG.createLinearGradient(0, midY, 0, midY + dnMax);
    dnGrad.addColorStop(0, cMid);
    dnGrad.addColorStop(1, 'transparent');

    for (let i = 0; i < N; i++) {
      // Symmetrical center-out energy curve
      const dist = Math.abs((i + 0.5) / N - 0.5) * 2;
      const b0 = Math.floor(Math.pow(dist, 1.55) * maxBin * 0.85) + 1;
      const b1 = Math.floor(Math.pow(Math.min(1, dist + 2 / N), 1.55) * maxBin * 0.85) + 1;
      const raw = Math.pow(mRangeEnergy(b0, b1), 1.12);
      const prev = mSmooth[i];
      const v = raw > prev ? prev + (raw - prev) * 0.52 : prev + (raw - prev) * 0.2;
      mSmooth[i] = v;

      const x = i * bw + bw * 0.18;
      const w = Math.max(2, bw * 0.64);
      const uh = Math.max(3, v * upMax);
      const dh = Math.max(2, v * dnMax);

      mG.fillStyle = upGrad;
      mG.globalAlpha = 0.48 + v * 0.52;
      mRoundRect(x, midY - uh - 1, w, uh);

      mG.fillStyle = dnGrad;
      mG.globalAlpha = 0.26 + v * 0.3;
      mRoundRect(x, midY + 1, w, dh);

      mPeaks[i] = Math.max(v, mPeaks[i] - 0.0085);
      mG.fillStyle = cHi;
      mG.globalAlpha = 0.45 + mPeaks[i] * 0.5;
      mG.fillRect(x, midY - mPeaks[i] * upMax - 6, w, 2);
    }
  } else if (mVizMode === 'wave') {
    const pts = Math.max(80, Math.floor(mVW / 3));
    const midY = mVH * 0.63;
    const amp = mVH * (0.28 + mPulse * 0.06);

    // Subtle center baseline
    mG.strokeStyle = cMid;
    mG.lineWidth = 1;
    mG.globalAlpha = 0.14;
    mG.beginPath();
    mG.moveTo(0, midY);
    mG.lineTo(mVW, midY);
    mG.stroke();

    // Soft area fill under primary wave
    const fillGrad = mG.createLinearGradient(0, midY - amp, 0, mVH);
    fillGrad.addColorStop(0, cMid);
    fillGrad.addColorStop(1, 'transparent');
    mG.beginPath();
    for (let i = 0; i <= pts; i++) {
      const idx = Math.floor((i / pts) * (mWv.length - 1));
      const y = midY + ((mWv[idx] - 128) / 128) * amp;
      i ? mG.lineTo((i / pts) * mVW, y) : mG.moveTo(0, y);
    }
    mG.lineTo(mVW, mVH);
    mG.lineTo(0, mVH);
    mG.closePath();
    mG.fillStyle = fillGrad;
    mG.globalAlpha = isLight ? 0.14 : 0.18;
    mG.fill();

    // Primary + mirrored harmonic echo ribbons
    mG.lineJoin = 'round';
    mG.lineCap = 'round';
    const strokeGrad = mG.createLinearGradient(0, 0, mVW, 0);
    strokeGrad.addColorStop(0, cLo);
    strokeGrad.addColorStop(0.5, cHi);
    strokeGrad.addColorStop(1, cLo);

    for (const layer of [
      { k: -0.65, lw: 1.8, alpha: 0.28, blur: 0, shift: 14 },
      { k: 1, lw: 3, alpha: 0.96, blur: 16, shift: 0 },
    ]) {
      mG.lineWidth = layer.lw;
      mG.strokeStyle = strokeGrad;
      mG.shadowColor = cMid;
      mG.shadowBlur = layer.blur;
      mG.globalAlpha = layer.alpha;
      mG.beginPath();
      for (let i = 0; i <= pts; i++) {
        const idx = (Math.floor((i / pts) * (mWv.length - 1)) + layer.shift) % mWv.length;
        const y = midY + layer.k * ((mWv[idx] - 128) / 128) * amp;
        i ? mG.lineTo((i / pts) * mVW, y) : mG.moveTo(0, y);
      }
      mG.stroke();
    }
    mG.shadowBlur = 0;
  } else {
    const cx = mVW / 2, cy = mVH * (mVW < 560 ? 0.67 : 0.6);
    const minDim = Math.min(mVW, mVH);
    const base = minDim * 0.165 * (1 + mPulse * 0.13);
    const N = 96;
    mRot += 0.0045 + mPulse * 0.006;

    // Ambient radial core bloom
    const gr = mG.createRadialGradient(cx, cy, base * 0.15, cx, cy, base * 2.0);
    gr.addColorStop(0, cHi);
    gr.addColorStop(0.38, cMid);
    gr.addColorStop(1, 'transparent');
    mG.globalAlpha = 0.13 + mPulse * 0.34;
    mG.fillStyle = gr;
    mG.beginPath();
    mG.arc(cx, cy, base * 2.0, 0, Math.PI * 2);
    mG.fill();

    // Outer frequency rays
    mG.lineCap = 'round';
    mG.lineWidth = 2.6;
    for (let i = 0; i < N; i++) {
      const j = i < N / 2 ? i : N - i;
      const b0 = Math.floor(Math.pow(j / (N / 2), 1.48) * maxBin * 0.72) + 1;
      const b1 = Math.floor(Math.pow((j + 1) / (N / 2), 1.48) * maxBin * 0.72) + 1;
      const raw = mRangeEnergy(b0, b1);
      const prev = mSmooth[i];
      const v = raw > prev ? prev + (raw - prev) * 0.5 : prev + (raw - prev) * 0.2;
      mSmooth[i] = v;

      const len = v * minDim * 0.31 + 4;
      const a = (i / N) * Math.PI * 2 + mRot;
      const x1 = cx + Math.cos(a) * base;
      const y1 = cy + Math.sin(a) * base;
      const x2 = cx + Math.cos(a) * (base + len);
      const y2 = cy + Math.sin(a) * (base + len);

      mG.strokeStyle = v > 0.62 ? cHi : cMid;
      mG.globalAlpha = 0.32 + v * 0.68;
      mG.beginPath();
      mG.moveTo(x1, y1);
      mG.lineTo(x2, y2);
      mG.stroke();
    }

    // Counter-rotating inner dashed harmonic ring
    mG.save();
    mG.translate(cx, cy);
    mG.rotate(-mRot * 1.6);
    mG.strokeStyle = cHi;
    mG.globalAlpha = 0.45 + mPulse * 0.35;
    mG.lineWidth = 1.8;
    mG.setLineDash([6, 6]);
    mG.beginPath();
    mG.arc(0, 0, base * 0.84, 0, Math.PI * 2);
    mG.stroke();
    mG.setLineDash([]);
    mG.restore();

    // Solid core ring + 8 orbiting accent sparks
    mG.globalAlpha = 0.55;
    mG.strokeStyle = cMid;
    mG.lineWidth = 1.6;
    mG.beginPath();
    mG.arc(cx, cy, base * 0.96, 0, Math.PI * 2);
    mG.stroke();

    for (let s = 0; s < 8; s++) {
      const a = (s / 8) * Math.PI * 2 - mRot * 1.25;
      const r = base * (1.28 + mMeterVals[s] * 0.55);
      mG.fillStyle = cHi;
      mG.globalAlpha = 0.28 + mMeterVals[s] * 0.65;
      mG.beginPath();
      mG.arc(cx + Math.cos(a) * r, cy + Math.sin(a) * r, 1.8 + mMeterVals[s] * 2.2, 0, Math.PI * 2);
      mG.fill();
    }
  }

  // Interactive click shockwave ripples on canvas
  for (let i = mRipples.length - 1; i >= 0; i--) {
    const rp = mRipples[i];
    rp.r += 5.5;
    rp.alpha *= 0.91;
    if (rp.alpha < 0.03) {
      mRipples.splice(i, 1);
      continue;
    }
    mG.strokeStyle = cHi;
    mG.lineWidth = 2;
    mG.globalAlpha = rp.alpha;
    mG.beginPath();
    mG.arc(rp.x, rp.y, rp.r, 0, Math.PI * 2);
    mG.stroke();
  }
  mG.globalAlpha = 1;
}

let vizRafId = 0;
function stopVizLoop() {
  if (vizRafId) {
    cancelAnimationFrame(vizRafId);
    vizRafId = 0;
  }
  document.documentElement.style.setProperty('--music-beat', '0');
}
function vizLoop(ts) {
  vizRafId = 0;
  if (!mCv || $('#view-music')?.hidden || document.hidden || !mVizOn) return;
  if (mVW) drawViz(ts);
  vizRafId = requestAnimationFrame(vizLoop);
}
function startVizLoop() {
  if (vizRafId || !mCv || $('#view-music')?.hidden || document.hidden || !mVizOn) return;
  vizRafId = requestAnimationFrame(vizLoop);
}
document.addEventListener('visibilitychange', () => {
  if (document.hidden) stopVizLoop();
  else if (!$('#view-music')?.hidden) startVizLoop();
});

function applyRecentSnapshot(snap) {
  if (!snap || typeof snap !== 'object') return;
  if (Array.isArray(snap.video)) {
    recent.length = 0;
    snap.video.forEach(item => { if (item?.url) recent.push(item); });
    store.set('recent', recent);
    renderRecent();
  }
  if (Array.isArray(snap.audio)) {
    musicRecent = snap.audio.filter(item => item?.url);
    store.set('musicRecent', musicRecent);
    renderMusicRecent();
  }
  if (!$('#view-overview').hidden) renderOverview();
}

async function loadRecentStreams() {
  try {
    let snap = await API.recentStreams();
    const serverVideos = Array.isArray(snap?.video) ? snap.video : [];
    const serverAudios = Array.isArray(snap?.audio) ? snap.audio : [];
    const missingVideos = recent.filter(x => x?.url && !serverVideos.some(s => s.url === x.url));
    const missingAudios = musicRecent.filter(x => x?.url && !serverAudios.some(s => s.url === x.url));
    if (missingVideos.length) {
      snap = await API.syncRecentStreams('video', missingVideos).catch(() => snap);
    }
    if (missingAudios.length) {
      snap = await API.syncRecentStreams('audio', missingAudios).catch(() => snap);
    }
    applyRecentSnapshot(snap);
  } catch {}
}

let sseConn = null;
async function bootData() {
  try {
    statusCache = await API.status();
    const lanOn = Boolean(statusCache.lanAccess);
    canManageLan = statusCache.isLocalHost !== false;
    lanDevices = Array.isArray(statusCache.lanDevices) ? statusCache.lanDevices : [];
    $('#lanStatus').textContent = 'LAN: ' + (lanOn ? 'on' : 'off');
    if ($('#lanDot')) $('#lanDot').classList.toggle('off', !lanOn);
    $('#optLan').checked = lanOn;
    $('#optLan').disabled = !canManageLan;
    $('#pinBox').hidden = !lanOn || !canManageLan;
    $('#lanSub').textContent = lanOn
      ? (canManageLan ? 'On — open the URL below on your phone and enter the PIN' : 'Connected via Wi-Fi LAN')
      : 'Other devices on your Wi-Fi can open this hub';
    if (statusCache.lanPin) {
      lanPin = statusCache.lanPin;
      if ($('#pinLen').querySelector(`option[value="${lanPin.length}"]`)) {
        $('#pinLen').value = String(lanPin.length);
      }
      paintPin();
    }
    if (statusCache.lanUrls?.length) $('#lanUrlHint').textContent = 'Open on mobile: ' + statusCache.lanUrls.join('  |  ');
    if (statusCache.folders) {
      $('#libFolder').value = statusCache.folders.libraryFolder || '';
      $('#dlFolder').value = statusCache.folders.downloadFolder || '';
      if ($('#musicFolder')) $('#musicFolder').value = statusCache.folders.musicFolder || '';
      if ($('#audioDlFolder')) $('#audioDlFolder').value = statusCache.folders.audioDownloadFolder || statusCache.folders.musicFolder || '';
    }
    if (statusCache.defaults) {
      $('#setQuality').value = statusCache.defaults.defaultQuality || 'best';
      $('#setContainer').value = statusCache.defaults.defaultContainer || 'mkv';
      $('#setMax').value = String(statusCache.defaults.maxConcurrentDownloads || 2);
      syncDownloaderDefaults();
    }
    renderYoutubeCookies(statusCache.youtubeCookies || null);
    setServerOffline(false);
    renderLanDevices();
  } catch (err) {
    if (err?.needsPin) {
      setServerOffline(false);
      return false; // Server is online; waiting for PIN unlock
    }
    setServerOffline(true);
    return false;
  }

  const isPublicMode = statusCache.mode === 'public';
  if (isPublicMode) {
    await loadTools(false);
    if (sseConn) { try { sseConn.close(); } catch {} sseConn = null; }
    if (!$('#view-overview').hidden) renderOverview();
    return true;
  }

  await Promise.all([loadLibrary(), loadMusicLibrary(false), loadRecentStreams(), loadTools(false), renderAudit()]);
  if (sseConn) sseConn.close();
  sseConn = API.events(msg => {
    if (msg.type === 'snapshot') {
      jobs.clear();
      (msg.jobs || []).forEach(j => jobs.set(j.id, j));
      renderJobs();
      if (Array.isArray(msg.lanDevices)) {
        lanDevices = msg.lanDevices;
        renderLanDevices();
      }
    } else if (msg.type === 'job' && msg.job) {
      jobs.set(msg.job.id, msg.job);
      renderJobs();
    } else if (msg.type === 'job-removed') {
      jobs.delete(msg.id);
      renderJobs();
    } else if (msg.type === 'library-changed') {
      loadLibrary();
      toast('New download added to Library');
    } else if (msg.type === 'music-library-changed') {
      loadMusicLibrary(true);
      toast('New audio track added to Library');
    } else if (msg.type === 'recent-streams-changed' && msg.recent) {
      applyRecentSnapshot(msg.recent);
    } else if (msg.type === 'lan-devices' && Array.isArray(msg.devices)) {
      lanDevices = msg.devices;
      renderLanDevices();
      if (msg.pinRotated && canManageLan) {
        // Host PC securely fetches the newly rotated disposable PIN over localhost /api/status
        API.status().then(st => {
          if (st?.lanPin) {
            lanPin = st.lanPin;
            if ($('#pinLen').querySelector(`option[value="${lanPin.length}"]`)) {
              $('#pinLen').value = String(lanPin.length);
            }
            paintPin();
            renderAudit();
            toast('Device connected · New disposable PIN generated');
          }
        }).catch(() => {});
      }
    }
  });
  sseConn.onerror = () => {
    if (serverOffline) return;
    API.status().catch(err => {
      if (err?.offline) {
        try { sseConn?.close(); } catch {}
        sseConn = null;
        setServerOffline(true);
      }
    });
  };
  if (!$('#view-overview').hidden) renderOverview();
  return true;
}

/* ---------- Boot, Service Worker & Splash Intro ---------- */
function registerOfflineShell() {
  if ('serviceWorker' in navigator) {
    navigator.serviceWorker.register('./sw.js').catch(() => {});
  }
}

function runSplashIntro(bootPromise, isReplay = false) {
  const splash = $('#splashScreen');
  if (!splash) return;
  if (isReplay) {
    // Restart SVG & CSS animations cleanly
    const clone = splash.cloneNode(true);
    clone.hidden = false;
    clone.classList.remove('is-leaving');
    splash.replaceWith(clone);
  }
  const activeSplash = $('#splashScreen');
  splashActive = true;
  document.body.classList.add('splash-active');
  const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const minDuration = reduced ? 350 : 2250;
  let closed = false;

  function dismissSplash() {
    if (closed) return;
    closed = true;
    activeSplash.classList.add('is-leaving');
    document.body.classList.remove('splash-active');
    setTimeout(() => {
      activeSplash.hidden = true;
      splashActive = false;
      if (pendingPinUnlock) {
        pendingPinUnlock = false;
        showPinUnlock();
      }
    }, reduced ? 60 : 500);
  }

  $('#splashSkip')?.addEventListener('click', e => { e.stopPropagation(); dismissSplash(); });
  activeSplash.addEventListener('click', dismissSplash);
  const onKey = e => {
    if (!closed && ['Escape', 'Enter', ' '].includes(e.key)) {
      e.preventDefault();
      dismissSplash();
      removeEventListener('keydown', onKey);
    }
  };
  addEventListener('keydown', onKey);

  const minTimer = new Promise(r => setTimeout(r, minDuration));
  const maxCap = new Promise(r => setTimeout(r, minDuration + 600));
  Promise.all([minTimer, Promise.race([Promise.resolve(bootPromise).catch(() => {}), maxCap])]).then(() => {
    removeEventListener('keydown', onKey);
    dismissSplash();
  });
}

$('#retryConnBtn')?.addEventListener('click', () => probeAndReconnect(true));
$('#replayIntroBtn')?.addEventListener('click', () => runSplashIntro(Promise.resolve(), true));

/* ---------- 9) Interactive UI Suite: Command Palette, Spotlight Cards, Drag & Drop, Scroll-Top ---------- */
$('#helpBtn')?.addEventListener('click', () => {
  const dlg = $('#shortcutsDialog');
  if (dlg && !dlg.open) {
    dlg.showModal();
    $('#shortcutsClose')?.focus();
  }
});

const cmdDlg = $('#cmdDialog');
const cmdInput = $('#cmdInput');
const cmdList = $('#cmdList');
let cmdItems = [];
let cmdActiveIdx = 0;

function buildCommandCatalog(query) {
  const q = (query || '').trim().toLowerCase();
  const navTo = v => {
    const h = '#' + v;
    if (location.hash !== h) history.replaceState(null, '', h);
    go(v);
  };
  const nav = [
    { group: 'Navigate', title: 'Overview', sub: 'Dashboard & recent streams', icon: 'home', tag: 'View', run: () => navTo('overview') },
    { group: 'Navigate', title: 'Player', sub: 'Stream links & watch videos', icon: 'play', tag: 'View', run: () => navTo('player') },
    { group: 'Navigate', title: 'Music Studio', sub: '8-band EQ & live visualizer', icon: 'music', tag: 'View', run: () => navTo('music') },
    { group: 'Navigate', title: 'Downloader', sub: 'Inspect & download video or MP3', icon: 'download', tag: 'View', run: () => navTo('downloader') },
    { group: 'Navigate', title: 'Library', sub: 'Browse local videos, audios & playlists', icon: 'grid', tag: 'View', run: () => navTo('library') },
    { group: 'Navigate', title: 'System Status', sub: 'FFmpeg, FFprobe & yt-dlp tools', icon: 'pulse', tag: 'View', run: () => navTo('system') },
    { group: 'Navigate', title: 'Settings', sub: 'Appearance, folders, LAN & security', icon: 'settings', tag: 'View', run: () => navTo('preferences') },
  ];
  const actions = [
    { group: 'Actions', title: 'Toggle Dark / Light Theme', sub: 'Switch appearance immediately', icon: 'sun', tag: 'Action', run: () => $('#themeBtn')?.click() },
    { group: 'Actions', title: 'Cycle Music Visualizer Mode', sub: `Current: ${mVizMode}`, icon: 'music', tag: 'Music', run: () => { navTo('music'); cycleVizMode(); } },
    { group: 'Actions', title: 'Play / Pause Music', sub: curMusicTrack()?.title || 'Start audio playback', icon: 'play', tag: 'Music', run: () => { navTo('music'); toggleMusicPlay(); } },
    { group: 'Actions', title: 'Reset 8-Band Music EQ to Flat', sub: 'Clear all +5dB frequency boosts', icon: 'retry', tag: 'EQ', run: () => resetAllEq(false) },
    { group: 'Actions', title: 'Keyboard Shortcuts Help', sub: 'View all keyboard controls (?)', icon: 'grid', tag: '?', run: () => { const d = $('#shortcutsDialog'); if (d && !d.open) d.showModal(); } },
  ];
  const vids = (videos || []).slice(0, 60).map(v => ({
    group: 'Videos',
    title: v.title || v.name || 'Video',
    sub: [v.size, v.source].filter(Boolean).join(' · '),
    icon: 'film',
    tag: 'Play',
    run: () => playLibraryItem(v),
  }));
  const auds = (M.libraryTracks || []).slice(0, 40).map(t => ({
    group: 'Local Audios',
    title: t.title || 'Audio track',
    sub: t.artist || 'Local music',
    icon: 'music',
    tag: 'Listen',
    run: () => { playLocalAudioById(t.id); navTo('music'); },
  }));
  const all = [...nav, ...actions, ...vids, ...auds];
  if (!q) return [...nav.slice(0, 5), ...actions.slice(0, 4), ...vids.slice(0, 4), ...auds.slice(0, 3)];
  return all.filter(it => (it.title + ' ' + it.sub + ' ' + it.group + ' ' + it.tag).toLowerCase().includes(q)).slice(0, 24);
}

function renderCommandList() {
  if (!cmdList) return;
  cmdItems = buildCommandCatalog(cmdInput?.value || '');
  cmdActiveIdx = Math.min(cmdActiveIdx, Math.max(0, cmdItems.length - 1));
  if (!cmdItems.length) {
    cmdList.innerHTML = '<div class="cmd-empty">No matching views, actions, or media found.</div>';
    return;
  }
  let lastGroup = '';
  cmdList.innerHTML = cmdItems.map((it, i) => {
    const hdr = it.group !== lastGroup ? `<div class="cmd-group">${esc(it.group)}</div>` : '';
    lastGroup = it.group;
    return `${hdr}<button type="button" class="cmd-item ${i === cmdActiveIdx ? 'active' : ''}" data-cmd-idx="${i}" role="option" aria-selected="${i === cmdActiveIdx}">
      <span class="cmd-ico">${icon(it.icon)}</span>
      <span class="cmd-item-body"><span class="cmd-item-title">${esc(it.title)}</span><span class="cmd-item-sub">${esc(it.sub)}</span></span>
      <span class="cmd-item-tag">${esc(it.tag)}</span>
    </button>`;
  }).join('');
}

function openCommandPalette() {
  if (!cmdDlg) return;
  if (cmdDlg.open) { cmdDlg.close(); return; }
  if (document.querySelector('dialog[open]')) return;
  if (cmdInput) cmdInput.value = '';
  cmdActiveIdx = 0;
  renderCommandList();
  cmdDlg.showModal();
  cmdInput?.focus();
}

function runCommandAt(idx) {
  const item = cmdItems[idx];
  if (!item) return;
  cmdDlg?.close();
  item.run();
}

$('#cmdBtn')?.addEventListener('click', openCommandPalette);
cmdInput?.addEventListener('input', () => { cmdActiveIdx = 0; renderCommandList(); });
cmdInput?.addEventListener('keydown', e => {
  if (e.key === 'ArrowDown') {
    e.preventDefault();
    if (cmdItems.length) { cmdActiveIdx = (cmdActiveIdx + 1) % cmdItems.length; renderCommandList(); cmdList.querySelector('.cmd-item.active')?.scrollIntoView({ block: 'nearest' }); }
  } else if (e.key === 'ArrowUp') {
    e.preventDefault();
    if (cmdItems.length) { cmdActiveIdx = (cmdActiveIdx - 1 + cmdItems.length) % cmdItems.length; renderCommandList(); cmdList.querySelector('.cmd-item.active')?.scrollIntoView({ block: 'nearest' }); }
  } else if (e.key === 'Enter') {
    e.preventDefault();
    runCommandAt(cmdActiveIdx);
  }
});
cmdList?.addEventListener('click', e => {
  const b = e.target.closest('[data-cmd-idx]');
  if (b) runCommandAt(Number(b.dataset.cmdIdx));
});
cmdDlg?.addEventListener('click', e => {
  if (e.target === cmdDlg) cmdDlg.close();
});
addEventListener('keydown', e => {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
    e.preventDefault();
    openCommandPalette();
  }
});

/* Full-App Interactive Cursor Engine: Background Aura + Dot Grid + Orb Parallax + Sidebar + Topbar + All Surfaces */
const INTERACTIVE_SURFACES = '.setting,.card:not(.hero-banner),.poster,.recent-row,.recent-card,.url-row,.search-field,.subnav,.pin-box,.deck,.welcome,.track,.empty-state,.nav-item,.mini-now';
const sidebarEl = $('#sidebar');
const topbarEl = $('.topbar');
let ptrTargetX = window.innerWidth * 0.5, ptrTargetY = window.innerHeight * 0.35;
let ptrCurX = ptrTargetX, ptrCurY = ptrTargetY, ptrRaf = 0;

function stepAmbientCursor() {
  ptrRaf = 0;
  ptrCurX += (ptrTargetX - ptrCurX) * 0.14;
  ptrCurY += (ptrTargetY - ptrCurY) * 0.14;
  const rootStyle = document.documentElement.style;
  rootStyle.setProperty('--gx', ptrCurX.toFixed(1) + 'px');
  rootStyle.setProperty('--gy', ptrCurY.toFixed(1) + 'px');
  rootStyle.setProperty('--px', ((ptrCurX / Math.max(1, window.innerWidth)) - 0.5).toFixed(3));
  rootStyle.setProperty('--py', ((ptrCurY / Math.max(1, window.innerHeight)) - 0.5).toFixed(3));
  if (Math.abs(ptrTargetX - ptrCurX) > 0.4 || Math.abs(ptrTargetY - ptrCurY) > 0.4) {
    ptrRaf = requestAnimationFrame(stepAmbientCursor);
  }
}

document.addEventListener('pointermove', e => {
  if (mReducedMotionMQ.matches) return;
  document.body.classList.add('ptr-active');
  ptrTargetX = e.clientX;
  ptrTargetY = e.clientY;
  if (!ptrRaf) ptrRaf = requestAnimationFrame(stepAmbientCursor);

  if (sidebarEl && e.target.closest('#sidebar')) {
    const r = sidebarEl.getBoundingClientRect();
    sidebarEl.style.setProperty('--sx', (e.clientX - r.left).toFixed(1) + 'px');
    sidebarEl.style.setProperty('--sy', (e.clientY - r.top).toFixed(1) + 'px');
  }
  if (topbarEl && e.target.closest('.topbar')) {
    const r = topbarEl.getBoundingClientRect();
    topbarEl.style.setProperty('--tx', (e.clientX - r.left).toFixed(1) + 'px');
  }
  const surface = e.target.closest(INTERACTIVE_SURFACES);
  if (surface) {
    const r = surface.getBoundingClientRect();
    surface.style.setProperty('--mx', (e.clientX - r.left).toFixed(1) + 'px');
    surface.style.setProperty('--my', (e.clientY - r.top).toFixed(1) + 'px');
  }
  const hero = e.target.closest('.hero-banner');
  const hv = hero ? hero.querySelector('.hero-visual') : null;
  if (hv) {
    const r = hero.getBoundingClientRect();
    const dx = ((e.clientX - r.left) / Math.max(1, r.width) - 0.5) * 14;
    const dy = ((e.clientY - r.top) / Math.max(1, r.height) - 0.5) * 10;
    hv.style.transform = `translate3d(${dx.toFixed(1)}px, ${dy.toFixed(1)}px, 0)`;
  }
}, { passive: true });
document.addEventListener('pointerleave', () => {
  document.body.classList.remove('ptr-active');
});
$('.hero-banner')?.addEventListener('pointerleave', e => {
  const hv = e.currentTarget.querySelector('.hero-visual');
  if (hv) hv.style.transform = '';
});
$('.hero-banner .hero-mark')?.addEventListener('click', () => { location.hash = '#music'; go('music'); });

/* Global Drag & Drop Media Loader */
const dropOverlay = $('#dropOverlay');
let dragDepth = 0;
function hasDroppedFiles(e) {
  return Boolean(e.dataTransfer && Array.from(e.dataTransfer.types || []).includes('Files'));
}
addEventListener('dragenter', e => {
  if (!hasDroppedFiles(e)) return;
  e.preventDefault();
  dragDepth++;
  if (dropOverlay) dropOverlay.hidden = false;
});
addEventListener('dragover', e => {
  if (!hasDroppedFiles(e)) return;
  e.preventDefault();
  e.dataTransfer.dropEffect = 'copy';
});
addEventListener('dragleave', e => {
  if (!hasDroppedFiles(e)) return;
  dragDepth = Math.max(0, dragDepth - 1);
  if (dragDepth === 0 && dropOverlay) dropOverlay.hidden = true;
});
addEventListener('drop', e => {
  if (!hasDroppedFiles(e)) return;
  e.preventDefault();
  dragDepth = 0;
  if (dropOverlay) dropOverlay.hidden = true;
  const f = e.dataTransfer.files && e.dataTransfer.files[0];
  if (!f) return;
  const name = f.name.replace(/\.[^.]+$/, '');
  const isAudio = f.type.startsWith('audio/') || /\.(mp3|flac|m4a|aac|opus|ogg|wav)$/i.test(f.name);
  const isVideo = f.type.startsWith('video/') || /\.(mp4|mkv|webm|mov|avi)$/i.test(f.name);
  if (isAudio) {
    go('music');
    addMusicTrack({ id: 'drop-' + Date.now(), title: name, artist: 'Dropped audio file', url: URL.createObjectURL(f), serverTrack: false }, true);
    toast('Playing audio: ' + name);
  } else if (isVideo) {
    go('player');
    teardownAbr();
    activeMedia = null;
    loadVideo(URL.createObjectURL(f), name, 'Dropped video file', '');
    toast('Playing video: ' + name);
  } else {
    toast('Drop a video or audio file to play');
  }
});

/* Floating Back-to-Top Button */
const scrollTopBtn = $('#scrollTopBtn');
addEventListener('scroll', () => {
  if (scrollTopBtn) scrollTopBtn.hidden = window.scrollY < 420;
}, { passive: true });
scrollTopBtn?.addEventListener('click', () => {
  window.scrollTo({ top: 0, behavior: mReducedMotionMQ.matches ? 'auto' : 'smooth' });
});

(async function init() {
  paintIcons();
  registerOfflineShell();
  const p = store.get('prefs', null);
  if (p) {
    $('#optAmbient').checked = p.ambient;
    $('#optGlass').checked = p.glass;
    $('#optStrength').value = p.strength;
    $('#optAuto').checked = p.auto;
    $('#optResume').checked = p.resume;
  }
  applyPrefs();
  setTheme(store.get('theme', matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark'));
  renderRecent();
  renderMusicRecent();
  go(location.hash.slice(1)); // Immediate route — no flash!
  const bootPromise = bootData();
  runSplashIntro(bootPromise, false);
  await bootPromise;
})();
