'use strict';

const fs = require('node:fs');
const path = require('node:path');

const WIN_DRIVE_ROOT = 'D:\\';
const LINUX_MOUNT_ROOT = '/run/media/nauman-rajput/New Volume';
const IS_WIN = process.platform === 'win32';

const DEFAULTS = {
  mode: 'local', // 'local' | 'public'
  port: 8080,
  libraryFolder: IS_WIN
    ? 'D:\\You Tube downladed Videos\\Videos'
    : `${LINUX_MOUNT_ROOT}/You Tube downladed Videos/Videos`,
  downloadFolder: IS_WIN
    ? 'D:\\You Tube downladed Videos\\Videos'
    : `${LINUX_MOUNT_ROOT}/You Tube downladed Videos/Videos`,
  musicFolder: IS_WIN
    ? 'D:\\You Tube downladed Videos\\Audios'
    : `${LINUX_MOUNT_ROOT}/You Tube downladed Videos/Audios`,
  audioDownloadFolder: IS_WIN
    ? 'D:\\You Tube downladed Videos\\Audios'
    : `${LINUX_MOUNT_ROOT}/You Tube downladed Videos/Audios`,
  thumbnailFolder: IS_WIN
    ? 'D:\\You Tube downladed Videos\\media-hub\\thumbnails'
    : `${LINUX_MOUNT_ROOT}/You Tube downladed Videos/media-hub/thumbnails`,
  toolsFolder: IS_WIN
    ? 'D:\\You Tube downladed Videos\\ffmpeg'
    : `${LINUX_MOUNT_ROOT}/You Tube downladed Videos/ffmpeg`,
  includeSubfolders: true,
  lanAccess: false,
  lanPin: '',
  publicToken: '',
  maxConcurrentDownloads: 2,
  maxStreams: 4,
  maxTotalJobs: 6,
  maxPlaylistItems: 50,
  bufferAheadSec: 8,
  defaultContainer: 'mkv',
  defaultQuality: 'best',
  logRequests: true,
};

function adaptFolderForPlatform(rawPath, baseDir, fallbackRel = '', platform = process.platform) {
  const value = String(rawPath || '').trim();
  if (!value) return fallbackRel ? path.resolve(baseDir, fallbackRel) : '';

  if (platform !== 'win32') {
    // Translate Windows drive path (e.g. D:\You Tube downladed Videos\Videos) -> Linux mount path
    if (/^[a-zA-Z]:[\\/]/.test(value)) {
      const relFromDrive = value.slice(2).replace(/\\/g, '/').replace(/^\/+/, '');
      const mapped = `${LINUX_MOUNT_ROOT}/${relFromDrive}`;
      if (fs.existsSync(mapped)) return mapped;
      if (fallbackRel) {
        const sibling = path.resolve(baseDir, fallbackRel);
        if (fs.existsSync(sibling)) return sibling;
      }
      return mapped;
    }
    return value;
  }

  // On Windows, translate Linux mount path back to D:\... so dual-booting never breaks config.json
  const linuxPrefix = LINUX_MOUNT_ROOT.replace(/\/+$/, '') + '/';
  if (value.startsWith(linuxPrefix) || value === LINUX_MOUNT_ROOT) {
    const relFromMount = value.slice(LINUX_MOUNT_ROOT.length).replace(/^\/+/, '').replace(/\//g, '\\');
    const mapped = `${WIN_DRIVE_ROOT}${relFromMount}`;
    if (fs.existsSync(mapped)) return mapped;
    if (fallbackRel) {
      const sibling = path.resolve(baseDir, fallbackRel);
      if (fs.existsSync(sibling)) return sibling;
    }
    return mapped;
  }
  return value;
}

function loadConfig(baseDir) {
  const configPath = path.join(baseDir, 'config.json');
  let fileCfg = {};
  try {
    if (fs.existsSync(configPath)) {
      fileCfg = JSON.parse(fs.readFileSync(configPath, 'utf8'));
    }
  } catch {
    fileCfg = {};
  }

  const cfg = { ...DEFAULTS, ...fileCfg };
  if (process.env.MODE) cfg.mode = process.env.MODE === 'public' ? 'public' : 'local';
  if (process.env.PORT) cfg.port = Number(process.env.PORT) || cfg.port;
  if (process.env.PUBLIC_TOKEN) cfg.publicToken = String(process.env.PUBLIC_TOKEN);
  if (process.env.LIBRARY_FOLDER) cfg.libraryFolder = process.env.LIBRARY_FOLDER;
  if (process.env.DOWNLOAD_FOLDER) cfg.downloadFolder = process.env.DOWNLOAD_FOLDER;
  if (process.env.MUSIC_FOLDER) cfg.musicFolder = process.env.MUSIC_FOLDER;
  if (process.env.AUDIO_DOWNLOAD_FOLDER) cfg.audioDownloadFolder = process.env.AUDIO_DOWNLOAD_FOLDER;
  if (process.env.THUMBNAIL_FOLDER) cfg.thumbnailFolder = process.env.THUMBNAIL_FOLDER;
  if (process.env.TOOLS_FOLDER) cfg.toolsFolder = process.env.TOOLS_FOLDER;

  cfg.libraryFolder = adaptFolderForPlatform(cfg.libraryFolder, baseDir, '../Videos');
  cfg.downloadFolder = adaptFolderForPlatform(cfg.downloadFolder, baseDir, '../Videos');
  cfg.musicFolder = adaptFolderForPlatform(cfg.musicFolder, baseDir, '../Audios');
  cfg.audioDownloadFolder = adaptFolderForPlatform(cfg.audioDownloadFolder || cfg.musicFolder, baseDir, '../Audios');
  cfg.thumbnailFolder = adaptFolderForPlatform(cfg.thumbnailFolder, baseDir, './thumbnails');
  cfg.toolsFolder = adaptFolderForPlatform(cfg.toolsFolder, baseDir, '../ffmpeg');

  // Validate LAN PIN requirement
  if (cfg.lanAccess && !/^\d{4,12}$/.test(String(cfg.lanPin || ''))) {
    cfg.lanAccess = false;
  }

  return cfg;
}

function saveConfig(baseDir, cfg) {
  const configPath = path.join(baseDir, 'config.json');
  const tmp = `${configPath}.${process.pid}.${Date.now()}.tmp`;
  fs.writeFileSync(tmp, JSON.stringify(cfg, null, 2), { encoding: 'utf8', mode: 0o600 });
  fs.renameSync(tmp, configPath);
}

module.exports = { DEFAULTS, LINUX_MOUNT_ROOT, adaptFolderForPlatform, loadConfig, saveConfig };
