@echo off
setlocal EnableExtensions EnableDelayedExpansion
title Media Hub (Rust) - First-Time Setup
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
echo         Media Hub (Rust) - Windows First-Time Setup
echo ==============================================================
echo Checking Rust toolchain, FFmpeg, yt-dlp, and preparing folders...
echo.

if exist "%USERPROFILE%\.cargo\bin" set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
if exist "%USERPROFILE%\.local\llvm-mingw\bin" set "PATH=%USERPROFILE%\.local\llvm-mingw\bin;%PATH%"
if exist "%LOCALAPPDATA%\Microsoft\WinGet\Links" set "PATH=%LOCALAPPDATA%\Microsoft\WinGet\Links;%PATH%"

:: 1. Build media-hub.exe if not present
set "BIN_EXE=%~dp0media-hub.exe"
if not exist "!BIN_EXE!" (
  where cargo >nul 2>&1
  if errorlevel 1 (
    echo [MISSING] Rust toolchain ^(cargo^) is required to build media-hub.exe.
    echo Install Rust from https://rustup.rs and re-run SETUP_MEDIA_HUB.bat.
    if "!AUTO_MODE!"=="0" pause
    exit /b 1
  )
  if "!DRY_RUN!"=="0" (
    echo Building Media Hub Rust binary...
    cargo build --release
    if errorlevel 1 (
      echo [ERROR] Cargo build failed.
      if "!AUTO_MODE!"=="0" pause
      exit /b 1
    )
    if exist "%~dp0target\x86_64-pc-windows-gnullvm\release\media-hub.exe" (
      copy /Y "%~dp0target\x86_64-pc-windows-gnullvm\release\media-hub.exe" "!BIN_EXE!" >nul
    ) else if exist "%~dp0target\release\media-hub.exe" (
      copy /Y "%~dp0target\release\media-hub.exe" "!BIN_EXE!" >nul
    )
  )
)

:: 2. Check FFmpeg / FFprobe / yt-dlp
set "NEED_FFMPEG=1"
if exist "%~dp0ffmpeg\ffmpeg.exe" if exist "%~dp0ffmpeg\ffprobe.exe" set "NEED_FFMPEG=0"
if exist "%~dp0..\ffmpeg\ffmpeg.exe" if exist "%~dp0..\ffmpeg\ffprobe.exe" set "NEED_FFMPEG=0"
if exist "%~dp0tools\ffmpeg.exe" if exist "%~dp0tools\ffprobe.exe" set "NEED_FFMPEG=0"
where ffmpeg >nul 2>&1 && where ffprobe >nul 2>&1 && set "NEED_FFMPEG=0"

set "NEED_YTDLP=1"
if exist "%~dp0ffmpeg\yt-dlp.exe" set "NEED_YTDLP=0"
if exist "%~dp0..\ffmpeg\yt-dlp.exe" set "NEED_YTDLP=0"
if exist "%~dp0tools\yt-dlp.exe" set "NEED_YTDLP=0"
where yt-dlp >nul 2>&1 && set "NEED_YTDLP=0"

if "!DRY_RUN!"=="0" (
  where winget >nul 2>&1
  if !ERRORLEVEL!==0 (
    if "!NEED_FFMPEG!"=="1" (
      echo [MISSING] FFmpeg / FFprobe not found in PATH or ffmpeg folder.
      set "DO_FF=Y"
      if "!AUTO_MODE!"=="0" set /p "DO_FF=Install FFmpeg automatically via winget? [Y/n]: "
      if /I not "!DO_FF!"=="N" (
        winget install -e --id Gyan.FFmpeg --accept-source-agreements --accept-package-agreements
      )
    )
    if "!NEED_YTDLP!"=="1" (
      echo [MISSING] yt-dlp not found in PATH or ffmpeg folder.
      set "DO_YT=Y"
      if "!AUTO_MODE!"=="0" set /p "DO_YT=Install yt-dlp automatically via winget? [Y/n]: "
      if /I not "!DO_YT!"=="N" (
        winget install -e --id yt-dlp.yt-dlp --accept-source-agreements --accept-package-agreements
      )
    )
  )
)

:: 3. Run built-in Rust setup
if exist "!BIN_EXE!" (
  "!BIN_EXE!" --setup %*
  if errorlevel 1 (
    echo [ERROR] Setup encountered an issue.
    if "!AUTO_MODE!"=="0" pause
    exit /b 1
  )
)

if "!DRY_RUN!"=="1" exit /b 0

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
