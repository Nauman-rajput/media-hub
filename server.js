'use strict';

const http = require('node:http');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');

const { loadConfig, saveConfig } = require('./core/config');
const { getLanAddresses } = require('./core/net');
const { createAuthManager, generatePin } = require('./core/auth');
const { applySecurityHeaders, checkCsrf, createRateLimiter, checkAccess } = require('./core/security');
const { createAuditLogger } = require('./core/audit');
const { json, readJsonBody, sendStatic } = require('./core/http');
const { createToolManager } = require('./core/tool-manager');
const { createJobLimiter } = require('./core/jobs');
const { createEventHub } = require('./core/events');
const { createAbrManager, QUALITY_PRESETS } = require('./core/abr');
const { assertSafeUrl } = require('./core/net');
const remoteStream = require('./modules/bridge/remote-stream');

const { createBridgeModule } = require('./modules/bridge');
const { createDownloaderModule } = require('./modules/downloader');
const { createLibraryModule } = require('./modules/library');
const { createMusicModule } = require('./modules/music');

function ts() {
  return new Date().toTimeString().slice(0, 8);
}

function isValidFolder(folderPath) {
  if (!folderPath || typeof folderPath !== 'string') return false;
  if (!path.isAbsolute(folderPath)) return false;
  try {
    const lst = fs.lstatSync(folderPath);
    if (lst.isSymbolicLink() || !lst.isDirectory()) return false;
    fs.accessSync(folderPath, fs.constants.R_OK);
    return true;
  } catch {
    return false;
  }
}

function createApp(options = {}) {
  const baseDir = options.baseDir || __dirname;
  const publicDir = path.join(baseDir, 'public');
  let config = options.config ? { ...loadConfig(baseDir), ...options.config } : loadConfig(baseDir);
  const getConfig = () => config;
  const bootAt = Date.now();
  const quiet = Boolean(options.quiet);
  const log = (...args) => { if (!quiet && config.logRequests !== false) console.log(`[${ts()}]`, ...args); };

  const audit = createAuditLogger(baseDir);
  const auth = createAuthManager({ getConfig, audit });
  const toolManager = createToolManager({ getConfig, baseDir });
  const eventHub = createEventHub();
  const jobLimiter = createJobLimiter({
    getMax: () => ({
      streams: Number(config.maxStreams) || 4,
      downloads: Number(config.maxConcurrentDownloads) || 2,
      total: Number(config.maxTotalJobs) || 6,
    }),
  });

  const authRateLimit = createRateLimiter({ windowMs: 60_000, max: 20 });
  const apiRateLimit = createRateLimiter({ windowMs: 60_000, max: 30 });

  const abr = createAbrManager({
    tool: name => toolManager.getPaths()[name] || name,
    presets: QUALITY_PRESETS,
    buildFfmpegHeaders: remoteStream.buildFfmpegHeaders,
    selectRemoteStreams: remoteStream.selectRemoteStreams,
    assertSafeRemoteUrl: async (uStr) => (await assertSafeUrl(uStr)).parsed,
    getMaxStreams: () => Number(config.maxStreams) || 4,
    getExternalStreams: () => jobLimiter.stats().activeStreams,
    log: (tag, msg) => log(`[${tag}] ${msg}`),
  });

  const library = createLibraryModule({ baseDir, getConfig, toolManager, jobLimiter, abr });
  const music = createMusicModule({ baseDir, getConfig, toolManager, jobLimiter, eventHub, log });
  const bridge = createBridgeModule({ baseDir, toolManager, jobLimiter, rateLimit: apiRateLimit, eventHub, log, getConfig, abr });
  const downloader = createDownloaderModule({
    baseDir,
    getConfig,
    eventHub,
    jobLimiter,
    audit,
    rateLimit: apiRateLimit,
    log,
    onCompleted: (job) => {
      library.scanAll(true).catch(() => {});
      if (!job || job.mode === 'audio' || job.audioOnly) {
        music.onAudioDownloadCompleted(job?.outputPath || job?.filePath || '').catch(() => {});
      }
    },
  });

  function resolveUrduFontFile() {
    const home = os.homedir();
    const candidates = [
      path.join(publicDir, 'fonts', 'JameelNooriNastaleeq.woff2'),
      path.join(publicDir, 'fonts', 'JameelNooriNastaleeq.ttf'),
      path.join(publicDir, 'fonts', 'Jameel Noori Nastaleeq.ttf'),
    ];
    if (process.platform === 'win32') {
      const winDir = process.env.WINDIR || 'C:\\Windows';
      const localApp = process.env.LOCALAPPDATA || path.join(home, 'AppData', 'Local');
      candidates.push(
        path.join(winDir, 'Fonts', 'Jameel Noori Nastaleeq.ttf'),
        path.join(localApp, 'Microsoft', 'Windows', 'Fonts', 'Jameel Noori Nastaleeq.ttf'),
      );
    } else {
      candidates.push(
        '/usr/share/fonts/truetype/jameel-noori-nastaleeq/Jameel Noori Nastaleeq.ttf',
        '/usr/local/share/fonts/Jameel Noori Nastaleeq.ttf',
        path.join(home, '.local', 'share', 'fonts', 'Jameel Noori Nastaleeq.ttf'),
        path.join(home, 'Library', 'Fonts', 'Jameel Noori Nastaleeq.ttf'),
      );
    }
    for (const fp of candidates) {
      try {
        const st = fs.statSync(fp);
        if (st.isFile() && st.size > 0) {
          const ext = path.extname(fp).toLowerCase();
          return { filePath: fp, size: st.size, mime: ext === '.woff2' ? 'font/woff2' : 'font/ttf' };
        }
      } catch {}
    }
    return null;
  }

  const server = http.createServer(async (req, res) => {
    const startedAt = Date.now();
    applySecurityHeaders(res, req);

    const u = new URL(req.url || '/', `http://${req.headers.host || 'localhost'}`);
    const pathname = u.pathname;
    const method = (req.method || 'GET').toUpperCase();

    if ((method === 'GET' || method === 'HEAD') && pathname === '/healthz') {
      if (method === 'HEAD') { res.writeHead(200); res.end(); return; }
      return json(res, 200, { ok: true });
    }

    if ((method === 'GET' || method === 'HEAD') && pathname === '/fonts/jameel-noori-nastaleeq') {
      const font = resolveUrduFontFile();
      if (!font) {
        res.writeHead(404, { 'Cache-Control': 'public, max-age=300' });
        res.end();
        return;
      }
      res.writeHead(200, {
        'Content-Type': font.mime,
        'Content-Length': font.size,
        'Cache-Control': 'public, max-age=604800',
      });
      if (method === 'HEAD') { res.end(); return; }
      const rs = fs.createReadStream(font.filePath);
      rs.on('error', () => { if (!res.headersSent) res.writeHead(404); res.end(); });
      res.on('close', () => rs.destroy());
      rs.pipe(res);
      return;
    }

    res.on('finish', () => {
      if (pathname.startsWith('/api/lib/thumbnail/') || pathname.endsWith('/segment') || pathname.startsWith('/css/') || pathname.startsWith('/js/')) return;
      const ms = Date.now() - startedAt;
      const peer = String(req.socket?.remoteAddress || '').replace(/^::ffff:/, '');
      log(`${method} ${pathname} -> ${res.statusCode} (${ms}ms) [${peer}]`);
    });

    try {
      // 1. Peer / Mode / Auth boundary
      const access = checkAccess(req, pathname, { getConfig, auth });
      if (!access.ok) {
        return json(res, access.status, { error: access.error, needsPin: access.status === 401 });
      }

      // 2. CSRF protection on all state-changing requests
      const csrf = checkCsrf(req);
      if (!csrf.ok) {
        log(`[SECURITY] Blocked ${method} ${pathname}: ${csrf.error}`);
        return json(res, csrf.status, { error: csrf.error });
      }

      // 3. Shared routes
      const broadcastLanDevices = (extra = {}) => {
        eventHub.broadcast({ type: 'lan-devices', devices: auth.listDevices(), ...extra });
      };

      if (method === 'GET' && pathname === '/auth') {
        if (!authRateLimit(`auth:${access.peerIp}`)) {
          return json(res, 429, { error: 'Too many authentication attempts.' });
        }
        const pin = String(req.headers['x-hub-pin'] || '');
        const result = auth.unlock(pin, access.peerIp, req.headers['user-agent'] || '');
        if (!result.ok) {
          log(`[AUTH] PIN unlock FAILED from ${access.peerIp}`);
          return json(res, result.status, { error: result.error });
        }
        log(`[AUTH] PIN unlock OK from ${access.peerIp}`);

        // Disposable one-time PIN: immediately rotate PIN after any device connects
        // (existing device sessions stay connected; old PIN cannot be reused)
        const prevPin = String(config.lanPin || '');
        const pinLen = [6, 8, 10].includes(prevPin.length) ? prevPin.length : 6;
        let nextPin = generatePin(pinLen);
        while (nextPin === prevPin) nextPin = generatePin(pinLen);
        config.lanPin = nextPin;
        if (!options.noSaveConfig) saveConfig(baseDir, config);
        audit.log('disposable PIN rotated', access.peerIp);
        log(`[LAN] Disposable PIN rotated automatically (${pinLen} digits)`);

        res.setHeader('Set-Cookie', result.cookie);
        broadcastLanDevices({ pinRotated: true });
        return json(res, 200, { ok: true });
      }

      if (method === 'GET' && pathname === '/api/lan/devices') {
        return json(res, 200, { devices: auth.listDevices(), canManage: Boolean(access.local) });
      }

      const lanDevMatch = /^\/api\/lan\/devices\/([a-f0-9]+)$/.exec(pathname);
      if (method === 'DELETE' && lanDevMatch) {
        if (!access.local) return json(res, 403, { error: 'Only host PC can disconnect devices.' });
        const removed = auth.revokeDevice(lanDevMatch[1]);
        if (!removed) return json(res, 404, { error: 'Device not found.' });
        log(`[LAN] Disconnected ${removed.ip} (${removed.name})`);
        broadcastLanDevices();
        return json(res, 200, { ok: true, devices: auth.listDevices() });
      }

      if (method === 'POST' && pathname === '/api/lan/devices/clear') {
        if (!access.local) return json(res, 403, { error: 'Only host PC can disconnect devices.' });
        auth.clearAllSessions();
        audit.log('all devices disconnected', 'localhost');
        log('[LAN] Disconnected all LAN devices');
        broadcastLanDevices();
        return json(res, 200, { ok: true, devices: [] });
      }

      if (method === 'GET' && pathname === '/api/status') {
        const paths = toolManager.getPaths();
        const stats = jobLimiter.stats();
        const isPublic = config.mode === 'public';
        return json(res, 200, {
          mode: config.mode,
          isLocalHost: !isPublic && Boolean(access.local),
          lanAccess: !isPublic && Boolean(config.lanAccess),
          lanUrls: isPublic ? [] : getLanAddresses().map(ip => `http://${ip}:${config.port}`),
          lanDevices: isPublic ? [] : auth.listDevices(),
          tools: {
            ffmpeg: Boolean(paths.ffmpeg),
            ffprobe: Boolean(paths.ffprobe),
            ytdlp: Boolean(paths.ytdlp),
          },
          maxJobs: stats.maxTotal,
          activeStreams: stats.activeStreams + abr.activeCount(),
          maxStreams: stats.maxStreams,
          activeDownloads: stats.activeDownloads,
          maxDownloads: stats.maxDownloads,
          abrSegmentDuration: abr.SEG_DURATION,
          uptimeSec: Math.floor((Date.now() - bootAt) / 1000),
          folders: (!isPublic && access.local)
            ? {
              libraryFolder: config.libraryFolder,
              downloadFolder: config.downloadFolder,
              musicFolder: config.musicFolder,
              audioDownloadFolder: config.audioDownloadFolder,
            }
            : undefined,
          ...(!isPublic && access.local && config.lanAccess && config.lanPin ? { lanPin: config.lanPin } : {}),
          defaults: {
            defaultContainer: config.defaultContainer,
            defaultQuality: config.defaultQuality,
            maxConcurrentDownloads: config.maxConcurrentDownloads,
          },
        });
      }

      if (method === 'GET' && pathname === '/api/tools') {
        const force = u.searchParams.get('refresh') === '1';
        const info = await toolManager.inspect(force);
        return json(res, 200, info);
      }

      if (method === 'GET' && pathname === '/api/audit') {
        if (!access.local) return json(res, 403, { error: 'Localhost only.' });
        return json(res, 200, audit.list(30));
      }

      if ((method === 'POST' || method === 'PATCH') && pathname === '/api/settings') {
        if (!access.local) return json(res, 403, { error: 'Settings can only be changed from localhost.' });
        const body = await readJsonBody(req);
        let returnedPin;

        if (typeof body.libraryFolder === 'string') {
          if (!isValidFolder(body.libraryFolder.trim())) {
            return json(res, 400, { error: 'libraryFolder must be an absolute, readable non-symlink directory.' });
          }
          config.libraryFolder = body.libraryFolder.trim();
        }
        if (typeof body.downloadFolder === 'string') {
          if (!isValidFolder(body.downloadFolder.trim())) {
            return json(res, 400, { error: 'downloadFolder must be an absolute, readable non-symlink directory.' });
          }
          config.downloadFolder = body.downloadFolder.trim();
        }
        if (typeof body.musicFolder === 'string') {
          if (!isValidFolder(body.musicFolder.trim())) {
            return json(res, 400, { error: 'musicFolder must be an absolute, readable non-symlink directory.' });
          }
          config.musicFolder = body.musicFolder.trim();
        }
        if (typeof body.audioDownloadFolder === 'string') {
          if (!isValidFolder(body.audioDownloadFolder.trim())) {
            return json(res, 400, { error: 'audioDownloadFolder must be an absolute, readable non-symlink directory.' });
          }
          config.audioDownloadFolder = body.audioDownloadFolder.trim();
        }
        if (body.maxConcurrentDownloads !== undefined) {
          config.maxConcurrentDownloads = Math.max(1, Math.min(4, Number(body.maxConcurrentDownloads) || 2));
        }
        if (typeof body.defaultContainer === 'string') config.defaultContainer = body.defaultContainer;
        if (typeof body.defaultQuality === 'string') config.defaultQuality = body.defaultQuality;

        if (typeof body.lanAccess === 'boolean') {
          if (body.lanAccess) {
            const pinToUse = body.regeneratePin
              ? generatePin(body.pinLength || 6)
              : (typeof body.lanPin === 'string' && /^\d{4,12}$/.test(body.lanPin)
                ? body.lanPin
                : (config.lanPin && /^\d{4,12}$/.test(config.lanPin) ? config.lanPin : generatePin(body.pinLength || 6)));
            config.lanPin = pinToUse;
            config.lanAccess = true;
            returnedPin = pinToUse;
            if (body.regeneratePin) {
              auth.clearAllSessions();
              audit.log('PIN regenerated', 'localhost');
              log('[LAN] PIN regenerated (active LAN sessions cleared)');
              broadcastLanDevices();
            } else {
              log('[LAN] LAN access ENABLED (live — no restart needed)');
            }
          } else {
            config.lanAccess = false;
            auth.clearAllSessions();
            log('[LAN] LAN access DISABLED');
            broadcastLanDevices();
          }
        }

        if (!options.noSaveConfig) saveConfig(baseDir, config);
        library.invalidateScan();
        music.scanAll(true).catch(() => {});
        audit.log('settings saved', 'localhost');
        return json(res, 200, {
          ok: true,
          lanAccess: config.lanAccess,
          lanUrls: getLanAddresses().map(ip => `http://${ip}:${config.port}`),
          lanDevices: auth.listDevices(),
          folders: {
            libraryFolder: config.libraryFolder,
            downloadFolder: config.downloadFolder,
            musicFolder: config.musicFolder,
            audioDownloadFolder: config.audioDownloadFolder,
          },
          ...(returnedPin ? { lanPin: returnedPin } : {}),
        });
      }

      if (method === 'GET' && pathname === '/api/events') {
        if (!access.local) auth.trackLiveClient(req, res, broadcastLanDevices);
        eventHub.attach(req, res, { type: 'snapshot', jobs: downloader.listJobs(), lanDevices: auth.listDevices() });
        return;
      }

      // 4. Namespaced Modules
      if (pathname.startsWith('/api/bridge/')) {
        const handled = await bridge.handle(req, res, u, access);
        if (handled !== false) return;
      }
      if (pathname.startsWith('/api/dl/')) {
        const handled = await downloader.handle(req, res, u, access);
        if (handled !== false) return;
      }
      if (pathname.startsWith('/api/music/') || pathname === '/api/lib/music') {
        const handled = await music.handle(req, res, u, access);
        if (handled !== false) return;
      }
      if (pathname.startsWith('/api/lib/')) {
        const handled = await library.handle(req, res, u, access);
        if (handled !== false) return;
      }

      // 5. Static frontend assets
      if ((method === 'GET' || method === 'HEAD') && sendStatic(req, res, publicDir, pathname)) {
        return;
      }

      json(res, 404, { error: 'Not found' });
    } catch (err) {
      log(`[ERR] ${method} ${pathname}: ${err?.message || err}`);
      if (!res.headersSent) json(res, 400, { error: err?.message || 'Request failed.' });
    }
  });

  // Slowloris & header-flood hardening
  server.headersTimeout = 15_000;
  server.keepAliveTimeout = 65_000;
  server.requestTimeout = 300_000;
  server.maxHeadersCount = 64;

  return {
    server,
    getConfig,
    close: () => {
      abr.closeAll();
      downloader.closeAll();
      library.flush();
      return new Promise(resolve => server.close(() => resolve()));
    },
  };
}

if (require.main === module) {
  const app = createApp({ baseDir: __dirname });
  const cfg = app.getConfig();
  // Always bind 0.0.0.0 so LAN toggle works live without restart;
  // core/security.js checkAccess() strictly blocks non-loopback peers when lanAccess=false!
  app.server.listen(cfg.port, '0.0.0.0', () => {
    const lans = getLanAddresses();
    console.log(`\n  ================================================`);
    console.log(`  MEDIA HUB (${cfg.mode} mode) — Live Logs Active`);
    console.log(`  ================================================`);
    console.log(`  Local:     http://localhost:${cfg.port}`);
    for (const ip of lans) console.log(`  LAN URL:   http://${ip}:${cfg.port}  (LAN=${cfg.lanAccess ? 'ON' : 'OFF'})`);
    console.log(`  Library:   ${cfg.libraryFolder}`);
    console.log(`  Downloads: ${cfg.downloadFolder}`);
    console.log(`  ================================================\n`);
  });

  process.on('SIGINT', () => app.close().then(() => process.exit(0)));
  process.on('SIGTERM', () => app.close().then(() => process.exit(0)));
}

module.exports = { createApp };
