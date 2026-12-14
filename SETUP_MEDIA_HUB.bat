@echo off
setlocal EnableExtensions EnableDelayedExpansion
title Media Hub - First-Time Setup
cd /d "%~dp0"

set "AUTO_MODE=0"
set "DRY_RUN=0"
for %%A in (%*) do (
  if /I "%%~A"=="--auto" set "AUTO_MODE=1"
  if /I "%%~A"=="--yes" set "AUTO_MODE=1"
  if /I "%%~A"=="-y" set "AUTO_MODE=1"
  if /I "%%~A"=="--check" set "DRY_RUN=1"
  if /I "%%~A"=="--dry-run" set "DRY_RUN=1"
)

echo.
echo ==============================================================
echo            Media Hub - Windows First-Time Setup
echo ==============================================================
echo Checking Media Hub folder location and preparing Videos, Audios ^& ffmpeg...
echo.

:: Ensure standard Node / WinGet paths are visible in this session
if exist "%ProgramFiles%\nodejs" set "PATH=%ProgramFiles%\nodejs;%PATH%"
if exist "%LOCALAPPDATA%\Microsoft\WinGet\Links" set "PATH=%LOCALAPPDATA%\Microsoft\WinGet\Links;%PATH%"

:: 1. Check Node.js >= 22
set "NODE_OK=0"
where node >nul 2>&1
if %ERRORLEVEL%==0 (
  for /f "tokens=1 delims=." %%V in ('node -p "process.versions.node" 2^>nul') do (
    if %%V GEQ 22 set "NODE_OK=1"
  )
)

if "!NODE_OK!"=="0" (
  echo [MISSING] Node.js v22+ is required.
  where winget >nul 2>&1
  if !ERRORLEVEL!==0 (
    if "!DRY_RUN!"=="0" (
      set "INSTALL_NODE=Y"
      if "!AUTO_MODE!"=="0" (
        set /p "INSTALL_NODE=Install Node.js LTS automatically with winget? [Y/n]: "
      )
      if /I not "!INSTALL_NODE!"=="N" (
        echo Installing Node.js LTS via winget...
        winget install -e --id OpenJS.NodeJS.LTS --accept-source-agreements --accept-package-agreements
        set "PATH=%ProgramFiles%\nodejs;%PATH%"
      )
    )
  ) else (
    echo Please install Node.js 22+ from https://nodejs.org and re-run this script.
  )
)

where node >nul 2>&1
if errorlevel 1 (
  echo.
  echo [ERROR] Node.js is still not available in PATH.
  echo Please restart this window after installing Node.js 22+ and run SETUP_MEDIA_HUB.bat again.
  if "!AUTO_MODE!"=="0" pause
  exit /b 1
)

:: 2. Check FFmpeg / FFprobe / yt-dlp inside <media-hub>\ffmpeg or PATH, offer winget install if missing
set "NEED_FFMPEG=1"
if exist "%~dp0ffmpeg\ffmpeg.exe" if exist "%~dp0ffmpeg\ffprobe.exe" set "NEED_FFMPEG=0"
if exist "%~dp0tools\ffmpeg.exe" if exist "%~dp0tools\ffprobe.exe" set "NEED_FFMPEG=0"
where ffmpeg >nul 2>&1 && where ffprobe >nul 2>&1 && set "NEED_FFMPEG=0"

set "NEED_YTDLP=1"
if exist "%~dp0ffmpeg\yt-dlp.exe" set "NEED_YTDLP=0"
if exist "%~dp0tools\yt-dlp.exe" set "NEED_YTDLP=0"
where yt-dlp >nul 2>&1 && set "NEED_YTDLP=0"

if "!DRY_RUN!"=="0" (
  where winget >nul 2>&1
  if !ERRORLEVEL!==0 (
    if "!NEED_FFMPEG!"=="1" (
      echo [MISSING] FFmpeg / FFprobe not found in PATH or %~dp0ffmpeg.
      set "DO_FF=Y"
      if "!AUTO_MODE!"=="0" set /p "DO_FF=Install FFmpeg automatically via winget? [Y/n]: "
      if /I not "!DO_FF!"=="N" (
        winget install -e --id Gyan.FFmpeg --accept-source-agreements --accept-package-agreements
      )
    )
    if "!NEED_YTDLP!"=="1" (
      echo [MISSING] yt-dlp not found in PATH or %~dp0ffmpeg.
      set "DO_YT=Y"
      if "!AUTO_MODE!"=="0" set /p "DO_YT=Install yt-dlp automatically via winget? [Y/n]: "
      if /I not "!DO_YT!"=="N" (
        winget install -e --id yt-dlp.yt-dlp --accept-source-agreements --accept-package-agreements
      )
    )
    if exist "%LOCALAPPDATA%\Microsoft\WinGet\Links" set "PATH=%LOCALAPPDATA%\Microsoft\WinGet\Links;%PATH%"
  )
)

:: 3. Run cross-platform analyzer & config generator
node "%~dp0scripts\setup.js" %*
if errorlevel 1 (
  echo.
  echo [ERROR] Setup encountered an issue.
  if "!AUTO_MODE!"=="0" pause
  exit /b 1
)

if "!DRY_RUN!"=="1" exit /b 0

:: 4. Offer to launch Media Hub immediately in interactive mode
if "!AUTO_MODE!"=="0" (
  echo.
  set "START_NOW=N"
  set /p "START_NOW=Start Media Hub now? [y/N]: "
  if /I "!START_NOW!"=="Y" (
    call "%~dp0START_MEDIA_HUB.bat"
    exit /b 0
  )
  echo.
  echo Setup complete! Run START_MEDIA_HUB.bat anytime to launch Media Hub.
  pause
)

endlocal
exit /b 0
