'use strict';

const CACHE_NAME = 'media-hub-shell-v37';
const SHELL_ASSETS = [
  './',
  './index.html',
  './css/app.css?v=37',
  './js/app.js?v=37',
  './favicon.svg',
];

self.addEventListener('install', event => {
  event.waitUntil(
    caches.open(CACHE_NAME)
      .then(cache => cache.addAll(SHELL_ASSETS))
      .then(() => self.skipWaiting())
  );
});

self.addEventListener('activate', event => {
  event.waitUntil(
    caches.keys()
      .then(keys => Promise.all(
        keys.filter(k => k.startsWith('media-hub-shell-') && k !== CACHE_NAME).map(k => caches.delete(k))
      ))
      .then(() => self.clients.claim())
  );
});

function fetchWithTimeout(request, ms) {
  const ctrl = new AbortController();
  const timer = setTimeout(() => ctrl.abort(), ms);
  return fetch(request, { signal: ctrl.signal }).finally(() => clearTimeout(timer));
}

self.addEventListener('fetch', event => {
  const req = event.request;
  if (req.method !== 'GET') return;

  const url = new URL(req.url);
  if (url.origin !== self.location.origin) return;

  // Never cache API, auth, or the service worker script itself
  if (url.pathname.startsWith('/api/') || url.pathname === '/auth' || url.pathname === '/sw.js') return;

  const isAppPage = req.mode === 'navigate' && (url.pathname === '/' || url.pathname === '/index.html');
  if (isAppPage) {
    event.respondWith(
      fetchWithTimeout(req, 2200)
        .then(res => {
          const ct = (res.headers.get('content-type') || '').toLowerCase();
          if (res && res.ok && ct.includes('text/html')) {
            const copy = res.clone();
            caches.open(CACHE_NAME).then(c => c.put('./index.html', copy)).catch(() => {});
          }
          return res;
        })
        .catch(() => caches.match('./index.html').then(r => r || caches.match('./')))
    );
    return;
  }

  // Static shell assets (CSS, JS, SVG)
  if (/\.(css|js|svg|ico)$/i.test(url.pathname)) {
    event.respondWith(
      fetchWithTimeout(req, 2000)
        .then(res => {
          if (res && res.ok) {
            const copy = res.clone();
            caches.open(CACHE_NAME).then(c => c.put(req, copy)).catch(() => {});
          }
          return res;
        })
        .catch(() => caches.match(req).then(r => r || caches.match(req, { ignoreSearch: true })))
    );
  }
});
