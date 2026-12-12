'use strict';

const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { execFileSync } = require('node:child_process');
const readline = require('node:readline/promises');
const { DEFAULTS, adaptFolderForPlatform, loadConfig, saveConfig } = require('../core/config');

const BASE_DIR = path.resolve(__dirname, '..');
const IS_WIN = process.platform === 'win32';
const VIDEO_EXTS = new Set(['.mp4', '.mkv', '.webm', '.mov', '.avi', '.m4v', '.ts', '.flv']);
const MIN_NODE_MAJOR = 22;

function isRunnableBinary(filePath) {
  try {
    if (!filePath || !fs.existsSync(filePath)) return false;
    if (!fs.statSync(filePath).isFile()) return false;
    if (!IS_WIN) fs.accessSync(filePath, fs.constants.X_OK);
    return true;
  } catch {
    return false;
  }
}

function readToolVersion(binPath, args) {
  if (!binPath) return '';
  try {
    const out = execFileSync(binPath, args, {
      encoding: 'utf8',
      timeout: 5000,
      windowsHide: true,
      stdio: ['ignore', 'pipe', 'pipe'],
    });
    const first = String(out || '').split(/\r?\n/)[0] || '';
    const m = /(\d+\.\d+[\w.-]*)/.exec(first);
    return m ? m[1] : first.slice(0, 32).trim();
  } catch {
    return '';
  }
}

function getMountedRoots() {
  const roots = [];
  if (IS_WIN) {
    for (const code of 'CDEFGHIJKLMNOPQRSTUVWXYZ') {
      const root = `${code}:\\`;
      try {
        if (fs.existsSync(root)) roots.push(root);
      } catch { /* ignore unavailable drive */ }
    }
    return roots;
  }

  const user = (() => {
    try { return os.userInfo().username; } catch { return process.env.USER || ''; }
  })();
  const mountBases = [
    user ? `/run/media/${user}` : '',
    '/run/media',
    user ? `/media/${user}` : '',
    '/media',
    '/mnt',
    '/Volumes',
  ].filter(Boolean);

  const seen = new Set();
  for (const base of mountBases) {
    try {
      if (!fs.existsSync(base) || !fs.statSync(base).isDirectory()) continue;
      for (const entry of fs.readdirSync(base, { withFileTypes: true })) {
        if (!entry.isDirectory()) continue;
        const full = path.join(base, entry.name);
        if (seen.has(full)) continue;
        seen.add(full);
        roots.push(full);
      }
    } catch { /* ignore unreadable mount base */ }
  }
  return roots;
}

function findWingetBinaryDirs() {
  if (!IS_WIN) return [];
  const dirs = [];
  const localAppData = process.env.LOCALAPPDATA || path.join(os.homedir(), 'AppData', 'Local');
  const linksDir = path.join(localAppData, 'Microsoft', 'WinGet', 'Links');
  if (fs.existsSync(linksDir)) dirs.push(linksDir);

  const pkgsDir = path.join(localAppData, 'Microsoft', 'WinGet', 'Packages');
  try {
    if (fs.existsSync(pkgsDir)) {
      for (const pkg of fs.readdirSync(pkgsDir, { withFileTypes: true })) {
        if (!pkg.isDirectory()) continue;
        if (!/ffmpeg|yt-dlp/i.test(pkg.name)) continue;
        const pkgPath = path.join(pkgsDir, pkg.name);
        dirs.push(pkgPath);
        try {
          for (const sub of fs.readdirSync(pkgPath, { withFileTypes: true })) {
            if (!sub.isDirectory()) continue;
            const subPath = path.join(pkgPath, sub.name);
            dirs.push(subPath);
            const binSub = path.join(subPath, 'bin');
            if (fs.existsSync(binSub)) dirs.push(binSub);
          }
        } catch { /* ignore */ }
      }
    }
  } catch { /* ignore */ }
  return dirs;
}

function collectToolSearchDirs(baseDir, existingCfg, mountedRoots) {
  const dirs = [];
  const add = d => {
    if (!d) return;
    const resolved = path.resolve(baseDir, d);
    if (!dirs.includes(resolved)) dirs.push(resolved);
  };

  if (existingCfg && existingCfg.toolsFolder) add(existingCfg.toolsFolder);
  add(path.join(baseDir, 'tools'));
  add(path.resolve(baseDir, '..', 'ffmpeg'));
  add(path.resolve(baseDir, '..', 'tools'));

  for (const envDir of (process.env.PATH || '').split(path.delimiter).filter(Boolean)) {
    add(envDir);
  }

  if (IS_WIN) {
    for (const d of findWingetBinaryDirs()) add(d);
    const home = os.homedir();
    add(path.join(home, 'scoop', 'shims'));
    add('C:\\ProgramData\\chocolatey\\bin');
    add('C:\\ffmpeg\\bin');
    add('C:\\Program Files\\ffmpeg\\bin');
    for (const root of mountedRoots) {
      add(path.join(root, 'ffmpeg'));
      add(path.join(root, 'ffmpeg', 'bin'));
      add(path.join(root, 'You Tube downladed Videos', 'ffmpeg'));
    }
  } else {
    const home = os.homedir();
    add('/usr/bin');
    add('/usr/local/bin');
    add(path.join(home, '.local', 'bin'));
    add('/snap/bin');
    add('/opt/homebrew/bin');
    for (const root of mountedRoots) {
      add(path.join(root, 'ffmpeg'));
      add(path.join(root, 'You Tube downladed Videos', 'ffmpeg'));
    }
  }

  return dirs;
}

function isSystemPathDir(dir) {
  const norm = path.resolve(dir);
  const pathEntries = (process.env.PATH || '')
    .split(path.delimiter)
    .filter(Boolean)
    .map(p => (IS_WIN ? path.resolve(p).toLowerCase() : path.resolve(p)));
  const key = IS_WIN ? norm.toLowerCase() : norm;
  if (pathEntries.includes(key)) return true;
  if (!IS_WIN && ['/usr/bin', '/usr/local/bin', '/bin', '/snap/bin', '/opt/homebrew/bin'].includes(norm)) {
    return true;
  }
  return false;
}

function detectTools(baseDir = BASE_DIR, existingCfg = {}, mountedRoots = getMountedRoots()) {
  const suffix = IS_WIN ? '.exe' : '';
  const searchDirs = collectToolSearchDirs(baseDir, existingCfg, mountedRoots);

  const findBin = (name, versionArgs) => {
    for (const dir of searchDirs) {
      const candidate = path.join(dir, name + suffix);
      if (isRunnableBinary(candidate)) {
        return {
          available: true,
          path: candidate,
          dir,
          version: readToolVersion(candidate, versionArgs),
          inSystemPath: isSystemPathDir(dir),
        };
      }
    }
    return { available: false, path: '', dir: '', version: '', inSystemPath: false };
  };

  const ffmpeg = findBin('ffmpeg', ['-version']);
  const ffprobe = findBin('ffprobe', ['-version']);
  const ytdlp = findBin('yt-dlp', ['--version']);

  // Prefer portable/local folder where ffmpeg or yt-dlp actually sits, otherwise ./tools
  let recommendedToolsFolder = path.join(baseDir, 'tools');
  const portableHit = [ffmpeg, ffprobe, ytdlp].find(t => t.available && !t.inSystemPath);
  if (portableHit) {
    recommendedToolsFolder = portableHit.dir;
  } else if (existingCfg && existingCfg.toolsFolder) {
    const adapted = adaptFolderForPlatform(existingCfg.toolsFolder, baseDir, '../ffmpeg');
    if (adapted && fs.existsSync(adapted)) recommendedToolsFolder = adapted;
  }

  return { ffmpeg, ffprobe, ytdlp, recommendedToolsFolder };
}

function countVideosInDir(dir, maxDepth = 2, maxCount = 500) {
  let count = 0;
  function walk(current, depth) {
    if (count >= maxCount) return;
    let entries;
    try {
      entries = fs.readdirSync(current, { withFileTypes: true });
    } catch {
      return;
    }
    for (const entry of entries) {
      if (count >= maxCount) return;
      if (entry.name.startsWith('.') || entry.name === 'node_modules' || entry.name === 'thumbnails') continue;
      const full = path.join(current, entry.name);
      if (entry.isFile()) {
        if (VIDEO_EXTS.has(path.extname(entry.name).toLowerCase())) count++;
      } else if (entry.isDirectory() && depth < maxDepth) {
        walk(full, depth + 1);
      }
    }
  }
  walk(dir, 0);
  return count;
}

function detectVideoFolders(baseDir = BASE_DIR, existingCfg = {}, mountedRoots = getMountedRoots()) {
  const candidates = [];
  const seen = new Set();

  const addCandidate = (rawPath, source, priority) => {
    if (!rawPath) return;
    const resolved = path.resolve(baseDir, rawPath);
    const key = IS_WIN ? resolved.toLowerCase() : resolved;
    if (seen.has(key)) return;
    seen.add(key);

    let exists = false;
    try {
      exists = fs.existsSync(resolved) && fs.statSync(resolved).isDirectory();
    } catch {
      exists = false;
    }
    const videoCount = exists ? countVideosInDir(resolved, 2, 500) : 0;
    candidates.push({ path: resolved, source, priority, exists, videoCount });
  };

  // 1. Existing config paths (translated for current OS)
  if (existingCfg && existingCfg.libraryFolder) {
    addCandidate(adaptFolderForPlatform(existingCfg.libraryFolder, baseDir, '../Videos'), 'existing config', 100);
  }
  if (existingCfg && existingCfg.downloadFolder) {
    addCandidate(adaptFolderForPlatform(existingCfg.downloadFolder, baseDir, '../Videos'), 'existing downloads', 90);
  }

  // 2. Sibling folders relative to media-hub repo
  const parentDir = path.resolve(baseDir, '..');
  addCandidate(path.join(parentDir, 'Videos'), 'sibling Videos', 85);
  addCandidate(path.join(baseDir, 'Videos'), 'local Videos', 80);
  addCandidate(path.join(parentDir, 'Downloads'), 'sibling Downloads', 70);

  // 3. Mounted volumes (dual-boot Windows drives & Linux /run/media, /media, /mnt)
  for (const root of mountedRoots) {
    addCandidate(path.join(root, 'You Tube downladed Videos', 'Videos'), 'mounted media drive', 82);
    addCandidate(path.join(root, 'Videos'), 'mounted drive Videos', 60);
    addCandidate(path.join(root, 'Media', 'Videos'), 'mounted drive Media', 55);
    addCandidate(path.join(root, 'Downloads'), 'mounted drive Downloads', 45);
  }

  // 4. Standard user home folders
  const home = os.homedir();
  addCandidate(path.join(home, 'Videos'), 'home Videos', 65);
  addCandidate(path.join(home, 'Movies'), 'home Movies', 58);
  addCandidate(path.join(home, 'Downloads'), 'home Downloads', 50);

  // Score: existing folders with actual videos always win; otherwise highest priority existing folder
  candidates.sort((a, b) => {
    const aHas = a.exists && a.videoCount > 0 ? 1 : 0;
    const bHas = b.exists && b.videoCount > 0 ? 1 : 0;
    if (aHas !== bHas) return bHas - aHas;
    if (aHas && bHas) {
      // Strongly prefer sibling/existing config folders that actually have videos
      const aScore = a.priority + Math.min(a.videoCount, 50);
      const bScore = b.priority + Math.min(b.videoCount, 50);
      if (aScore !== bScore) return bScore - aScore;
    }
    if (a.exists !== b.exists) return a.exists ? -1 : 1;
    return b.priority - a.priority;
  });

  const bestLibrary = candidates[0]
    ? candidates[0].path
    : path.join(os.homedir(), 'Videos');

  let bestDownloads = bestLibrary;
  if (existingCfg && existingCfg.downloadFolder) {
    const adaptedDl = adaptFolderForPlatform(existingCfg.downloadFolder, baseDir, '../Videos');
    if (adaptedDl && fs.existsSync(adaptedDl)) bestDownloads = adaptedDl;
  }

  let bestMusic = path.join(parentDir, 'Audios');
  if (existingCfg && existingCfg.musicFolder) {
    const adaptedMusic = adaptFolderForPlatform(existingCfg.musicFolder, baseDir, '../Audios');
    if (adaptedMusic) bestMusic = path.resolve(baseDir, adaptedMusic);
  } else {
    const musicCandidates = [
      path.join(parentDir, 'Audios'),
      path.join(parentDir, 'Music'),
      ...mountedRoots.map(r => path.join(r, 'You Tube downladed Videos', 'Audios')),
      path.join(os.homedir(), 'Music'),
    ];
    const hitMusic = musicCandidates.find(p => {
      try { return fs.existsSync(p) && fs.statSync(p).isDirectory(); } catch { return false; }
    });
    if (hitMusic) bestMusic = hitMusic;
  }

  let bestThumbnails = path.join(baseDir, 'thumbnails');
  if (existingCfg && existingCfg.thumbnailFolder) {
    const adaptedThumb = adaptFolderForPlatform(existingCfg.thumbnailFolder, baseDir, './thumbnails');
    if (adaptedThumb) bestThumbnails = path.resolve(baseDir, adaptedThumb);
  }

  return {
    candidates: candidates.filter(c => c.exists),
    recommendedLibraryFolder: bestLibrary,
    recommendedDownloadFolder: bestDownloads,
    recommendedMusicFolder: bestMusic,
    recommendedThumbnailFolder: bestThumbnails,
  };
}

function analyzeEnvironment(baseDir = BASE_DIR) {
  const configPath = path.join(baseDir, 'config.json');
  const hasExistingConfig = fs.existsSync(configPath);
  const existingCfg = hasExistingConfig ? loadConfig(baseDir) : {};
  const mountedRoots = getMountedRoots();

  const nodeMajor = Number((process.versions.node || '0').split('.')[0]) || 0;
  const nodeOk = nodeMajor >= MIN_NODE_MAJOR;
  const tools = detectTools(baseDir, existingCfg, mountedRoots);
  const folders = detectVideoFolders(baseDir, existingCfg, mountedRoots);

  return {
    platform: process.platform,
    arch: process.arch,
    baseDir,
    hasExistingConfig,
    node: { version: process.version, major: nodeMajor, ok: nodeOk, required: `>=${MIN_NODE_MAJOR}.0.0` },
    mountedRoots,
    tools,
    folders,
    port: Number(existingCfg.port || DEFAULTS.port) || 8080,
    existingCfg,
  };
}

function formatStatus(ok) {
  return ok ? '[OK]     ' : '[MISSING]';
}

function printReport(report) {
  console.log('');
  console.log('==============================================================');
  console.log('                 Media Hub - First-Time Setup                 ');
  console.log('==============================================================');
  console.log(`OS / Platform : ${report.platform} (${report.arch})`);
  console.log(`Project Root  : ${report.baseDir}`);
  console.log(`Config Status : ${report.hasExistingConfig ? 'Existing config.json found (will preserve custom settings)' : 'Fresh install (no config.json yet)'}`);
  console.log('');
  console.log('--- 1. Runtime & Tool Requirements ---');
  console.log(`  ${formatStatus(report.node.ok)} Node.js  ${report.node.version} (required ${report.node.required})`);
  for (const [label, key] of [['FFmpeg ', 'ffmpeg'], ['FFprobe', 'ffprobe'], ['yt-dlp ', 'ytdlp']]) {
    const t = report.tools[key];
    const detail = t.available
      ? `${t.version || 'detected'} -> ${t.path}`
      : 'Not found (install for streaming/downloading)';
    console.log(`  ${formatStatus(t.available)} ${label}  ${detail}`);
  }

  console.log('');
  console.log('--- 2. Detected Media Folders on This Machine ---');
  if (report.folders.candidates.length === 0) {
    console.log('  (No existing video folders found — default folders will be created)');
  } else {
    for (const [idx, c] of report.folders.candidates.slice(0, 6).entries()) {
      const marker = c.path === report.folders.recommendedLibraryFolder ? ' <-- recommended' : '';
      console.log(`  ${idx + 1}. ${c.path} (${c.videoCount} video${c.videoCount === 1 ? '' : 's'}, ${c.source})${marker}`);
    }
  }

  console.log('');
  console.log('--- 3. Recommended Configuration ---');
  console.log(`  Library Folder   : ${report.folders.recommendedLibraryFolder}`);
  console.log(`  Download Folder  : ${report.folders.recommendedDownloadFolder}`);
  console.log(`  Audio/Music Dir  : ${report.folders.recommendedMusicFolder}`);
  console.log(`  Thumbnail Folder : ${report.folders.recommendedThumbnailFolder}`);
  console.log(`  Tools Folder     : ${report.tools.recommendedToolsFolder}`);
  console.log(`  Server Port      : ${report.port}`);
  console.log('==============================================================');
}

function ensureDir(dirPath) {
  if (!dirPath) return;
  try {
    fs.mkdirSync(dirPath, { recursive: true });
  } catch (err) {
    console.warn(`  Warning: could not create folder "${dirPath}": ${err.message}`);
  }
}

async function runCli(argv = process.argv.slice(2)) {
  const autoMode = argv.includes('--auto') || argv.includes('--yes') || argv.includes('-y');
  const dryRun = argv.includes('--check') || argv.includes('--dry-run');
  const jsonMode = argv.includes('--json');

  const report = analyzeEnvironment(BASE_DIR);

  if (jsonMode) {
    console.log(JSON.stringify(report, null, 2));
    return;
  }

  printReport(report);

  if (!report.node.ok) {
    console.error(`\nError: Node.js ${report.node.required} is required (found ${report.node.version}).`);
    process.exitCode = 1;
    return;
  }

  if (dryRun) {
    console.log('\n[Dry run] No files were modified.');
    return;
  }

  let libraryFolder = report.folders.recommendedLibraryFolder;
  let downloadFolder = report.folders.recommendedDownloadFolder;
  let musicFolder = report.folders.recommendedMusicFolder;
  let thumbnailFolder = report.folders.recommendedThumbnailFolder;
  let toolsFolder = report.tools.recommendedToolsFolder;
  let port = report.port;

  if (!autoMode && process.stdin.isTTY) {
    const rl = readline.createInterface({ input: process.stdin, output: process.stdout });
    try {
      console.log('\nPress Enter to accept each detected value, or type a custom path/number:');
      const ask = async (label, defVal) => {
        const ans = (await rl.question(`  ${label} [${defVal}]: `)).trim();
        return ans || String(defVal);
      };

      const libInput = await ask('Library folder (or # from list above)', libraryFolder);
      if (/^\d+$/.test(libInput)) {
        const picked = report.folders.candidates[Number(libInput) - 1];
        if (picked) libraryFolder = picked.path;
      } else {
        libraryFolder = path.resolve(BASE_DIR, libInput);
      }

      const dlDefault = downloadFolder === report.folders.recommendedLibraryFolder ? libraryFolder : downloadFolder;
      downloadFolder = path.resolve(BASE_DIR, await ask('Download folder', dlDefault));
      musicFolder = path.resolve(BASE_DIR, await ask('Audio downloads & Music folder', musicFolder));
      thumbnailFolder = path.resolve(BASE_DIR, await ask('Thumbnail cache folder', thumbnailFolder));
      toolsFolder = path.resolve(BASE_DIR, await ask('Tools folder (ffmpeg/yt-dlp)', toolsFolder));

      const portAns = Number(await ask('Server port', port));
      if (Number.isInteger(portAns) && portAns >= 1024 && portAns <= 65535) {
        port = portAns;
      }
    } finally {
      rl.close();
    }
  } else {
    console.log('\nAuto-accepting detected paths and writing config.json ...');
  }

  ensureDir(libraryFolder);
  ensureDir(downloadFolder);
  ensureDir(musicFolder);
  ensureDir(thumbnailFolder);

  const merged = {
    ...DEFAULTS,
    ...report.existingCfg,
    port,
    libraryFolder,
    downloadFolder,
    musicFolder,
    audioDownloadFolder: musicFolder,
    thumbnailFolder,
    toolsFolder,
  };

  saveConfig(BASE_DIR, merged);

  console.log('\n[OK] Saved configuration to:', path.join(BASE_DIR, 'config.json'));
  const missingTools = ['ffmpeg', 'ffprobe', 'ytdlp'].filter(k => !report.tools[k].available);
  if (missingTools.length) {
    console.log(`[!] Note: Missing optional/streaming tools: ${missingTools.join(', ')}`);
    console.log('    Install them and re-run setup anytime to update paths.');
  } else {
    console.log('[OK] All requirements verified! Ready to launch Media Hub.');
  }
}

if (require.main === module) {
  runCli().catch(err => {
    console.error('Setup failed:', err.message);
    process.exit(1);
  });
}

module.exports = {
  analyzeEnvironment,
  detectTools,
  detectVideoFolders,
  countVideosInDir,
  getMountedRoots,
};
