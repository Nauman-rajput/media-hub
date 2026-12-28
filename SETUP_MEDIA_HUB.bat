@echo off
setlocal EnableExtensions EnableDelayedExpansion
title Media Hub (Rust) - Setup ^& Tool Updater
cd /d "%~dp0"

set "AUTO_MODE=0"
set "DRY_RUN=0"
set "UPDATE_MODE=0"
for %%A in (%*) do (
  if /I "%%~A"=="--auto" set "AUTO_MODE=1"
  if /I "%%~A"=="--yes" set "AUTO_MODE=1"
  if /I "%%~A"=="-y" set "AUTO_MODE=1"
  if /I "%%~A"=="--check" set "DRY_RUN=1"
  if /I "%%~A"=="--dry-run" set "DRY_RUN=1"
  if /I "%%~A"=="--update" set "UPDATE_MODE=1"
  if /I "%%~A"=="-u" set "UPDATE_MODE=1"
)

set "TOOLS_DIR=%~dp0ffmpeg"
set "YTDLP_URL=https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe"
set "FFMPEG_URL=https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip"
set "DENO_URL=https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip"

echo.
echo ==============================================================
echo      Media Hub (Rust) - Windows Setup ^& Tool Updater
echo ==============================================================
echo Checking Media Hub binary, FFmpeg, yt-dlp, Deno, and folders...
echo Tip: Run "SETUP_MEDIA_HUB.bat --update" anytime to update all tools.
echo.

if exist "%USERPROFILE%\.cargo\bin" set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
if exist "%USERPROFILE%\.local\llvm-mingw\bin" set "PATH=%USERPROFILE%\.local\llvm-mingw\bin;%PATH%"
if exist "%LOCALAPPDATA%\Microsoft\WinGet\Links" set "PATH=%LOCALAPPDATA%\Microsoft\WinGet\Links;%PATH%"

:: 1. Build media-hub.exe if not present
set "BIN_EXE=%~dp0media-hub.exe"
if not exist "!BIN_EXE!" (
  where cargo >nul 2>&1
  if errorlevel 1 (
    echo [MISSING] media-hub.exe not found and Rust ^(cargo^) is not installed.
    echo Download the Windows release ZIP from GitHub Releases or install Rust from https://rustup.rs.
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
) else (
  echo [OK] media-hub.exe ready
)

:: 2. Detect existing FFmpeg / FFprobe / yt-dlp / Deno
set "HAS_FFMPEG=0"
set "FFMPEG_SRC="
if exist "!TOOLS_DIR!\ffmpeg.exe" if exist "!TOOLS_DIR!\ffprobe.exe" (
  set "HAS_FFMPEG=1"
  set "FFMPEG_SRC=local .\ffmpeg\"
)
if "!HAS_FFMPEG!"=="0" if exist "%~dp0..\ffmpeg\ffmpeg.exe" if exist "%~dp0..\ffmpeg\ffprobe.exe" (
  set "HAS_FFMPEG=1"
  set "FFMPEG_SRC=..\ffmpeg\"
)
if "!HAS_FFMPEG!"=="0" if exist "%~dp0tools\ffmpeg.exe" if exist "%~dp0tools\ffprobe.exe" (
  set "HAS_FFMPEG=1"
  set "FFMPEG_SRC=.\tools\"
)
if "!HAS_FFMPEG!"=="0" (
  where ffmpeg >nul 2>&1
  if !ERRORLEVEL!==0 (
    where ffprobe >nul 2>&1
    if !ERRORLEVEL!==0 (
      set "HAS_FFMPEG=1"
      set "FFMPEG_SRC=system PATH"
    )
  )
)

set "HAS_YTDLP=0"
set "YTDLP_SRC="
if exist "!TOOLS_DIR!\yt-dlp.exe" (
  set "HAS_YTDLP=1"
  set "YTDLP_SRC=local .\ffmpeg\"
)
if "!HAS_YTDLP!"=="0" if exist "%~dp0..\ffmpeg\yt-dlp.exe" (
  set "HAS_YTDLP=1"
  set "YTDLP_SRC=..\ffmpeg\"
)
if "!HAS_YTDLP!"=="0" if exist "%~dp0tools\yt-dlp.exe" (
  set "HAS_YTDLP=1"
  set "YTDLP_SRC=.\tools\"
)
if "!HAS_YTDLP!"=="0" (
  where yt-dlp >nul 2>&1
  if !ERRORLEVEL!==0 (
    set "HAS_YTDLP=1"
    set "YTDLP_SRC=system PATH"
  )
)

set "HAS_JS=0"
set "JS_SRC="
if exist "!TOOLS_DIR!\deno.exe" (
  set "HAS_JS=1"
  set "JS_SRC=local .\ffmpeg\deno.exe"
)
if "!HAS_JS!"=="0" (
  where deno >nul 2>&1
  if !ERRORLEVEL!==0 (
    set "HAS_JS=1"
    set "JS_SRC=system deno"
  )
)
if "!HAS_JS!"=="0" (
  where node >nul 2>&1
  if !ERRORLEVEL!==0 (
    set "HAS_JS=1"
    set "JS_SRC=system node"
  )
)

if "!HAS_FFMPEG!"=="1" (
  echo [OK]      FFmpeg ^& FFprobe found ^(!FFMPEG_SRC!^)
) else (
  echo [MISSING] FFmpeg ^& FFprobe not found
)

if "!HAS_YTDLP!"=="1" (
  echo [OK]      yt-dlp found ^(!YTDLP_SRC!^)
) else (
  echo [MISSING] yt-dlp not found
)

if "!HAS_JS!"=="1" (
  echo [OK]      JS runtime found ^(!JS_SRC!^)
) else (
  echo [MISSING] Deno / Node.js JS runtime not found ^(recommended for YouTube^)
)
echo.

:: 3. Download / Update latest portable tools directly into .\ffmpeg\
if "!DRY_RUN!"=="1" goto :run_rust_setup

if not exist "!TOOLS_DIR!" mkdir "!TOOLS_DIR!"

:: 3a. yt-dlp (always default Y on first-time or interactive update since YouTube changes frequently)
set "DO_YTDLP=0"
if "!UPDATE_MODE!"=="1" set "DO_YTDLP=1"
if "!HAS_YTDLP!"=="0" (
  if "!AUTO_MODE!"=="1" (
    set "DO_YTDLP=1"
  ) else if "!UPDATE_MODE!"=="0" (
    set "ANS=Y"
    set /p "ANS=Download latest yt-dlp.exe into .\ffmpeg\? [Y/n]: "
    if /I not "!ANS!"=="N" set "DO_YTDLP=1"
  )
) else if "!AUTO_MODE!"=="0" if "!UPDATE_MODE!"=="0" (
  set "ANS=Y"
  set /p "ANS=Download / update latest yt-dlp.exe into .\ffmpeg\? [Y/n]: "
  if /I not "!ANS!"=="N" set "DO_YTDLP=1"
)
if "!DO_YTDLP!"=="1" call :install_ytdlp

:: 3b. FFmpeg + FFprobe (default Y when missing; default N when already installed unless --update)
set "DO_FFMPEG=0"
if "!UPDATE_MODE!"=="1" set "DO_FFMPEG=1"
if "!HAS_FFMPEG!"=="0" (
  if "!AUTO_MODE!"=="1" (
    set "DO_FFMPEG=1"
  ) else if "!UPDATE_MODE!"=="0" (
    set "ANS=Y"
    set /p "ANS=Download latest FFmpeg & FFprobe into .\ffmpeg\? [Y/n]: "
    if /I not "!ANS!"=="N" set "DO_FFMPEG=1"
  )
) else if "!AUTO_MODE!"=="0" if "!UPDATE_MODE!"=="0" (
  set "ANS=N"
  set /p "ANS=Update / download latest FFmpeg & FFprobe into .\ffmpeg\? [y/N]: "
  if /I "!ANS!"=="Y" set "DO_FFMPEG=1"
)
if "!DO_FFMPEG!"=="1" call :install_ffmpeg

:: 3c. Deno JS runtime (recommended for YouTube extraction with yt-dlp)
set "DO_DENO=0"
if "!UPDATE_MODE!"=="1" set "DO_DENO=1"
if "!HAS_JS!"=="0" (
  if "!AUTO_MODE!"=="1" (
    set "DO_DENO=1"
  ) else if "!UPDATE_MODE!"=="0" (
    set "ANS=Y"
    set /p "ANS=Download latest Deno JS runtime into .\ffmpeg\ (recommended for YouTube)? [Y/n]: "
    if /I not "!ANS!"=="N" set "DO_DENO=1"
  )
)
if "!DO_DENO!"=="1" call :install_deno

:run_rust_setup
:: 4. Run built-in Rust setup (creates Videos, Audios, thumbnails, ffmpeg, config.json)
if exist "!BIN_EXE!" (
  "!BIN_EXE!" --setup %*
  if errorlevel 1 (
    echo [ERROR] Setup encountered an issue.
    if "!AUTO_MODE!"=="0" pause
    exit /b 1
  )
)

if "!DRY_RUN!"=="1" exit /b 0

:: 5. Show installed tool versions from .\ffmpeg\
echo.
if exist "!TOOLS_DIR!\yt-dlp.exe" (
  for /f "delims=" %%V in ('"!TOOLS_DIR!\yt-dlp.exe" --version 2^>nul') do echo [READY] yt-dlp: %%V ^(.\ffmpeg\yt-dlp.exe^)
)
if exist "!TOOLS_DIR!\ffmpeg.exe" (
  for /f "tokens=1-3" %%A in ('"!TOOLS_DIR!\ffmpeg.exe" -version 2^>nul ^| findstr /B /C:"ffmpeg version"') do echo [READY] %%A %%B %%C ^(.\ffmpeg\ffmpeg.exe^)
)
if exist "!TOOLS_DIR!\deno.exe" (
  for /f "tokens=1-2" %%A in ('"!TOOLS_DIR!\deno.exe" --version 2^>nul ^| findstr /B /C:"deno "') do echo [READY] %%A %%B ^(.\ffmpeg\deno.exe^)
)

if "!AUTO_MODE!"=="0" (
  echo.
  set "START_NOW=N"
  set /p "START_NOW=Start Media Hub now? [y/N]: "
  if /I "!START_NOW!"=="Y" (
    call "%~dp0START_MEDIA_HUB.bat"
    exit /b 0
  )
  echo.
  echo Setup complete. Run START_MEDIA_HUB.bat anytime to launch Media Hub.
  echo To update FFmpeg, yt-dlp, and Deno later, run: SETUP_MEDIA_HUB.bat --update
  pause
)

endlocal
exit /b 0

:: ============================================================================
:: Subroutines: Portable Tool Downloads (Official Releases -> .\ffmpeg\)
:: ============================================================================

:download_file
set "DL_URL=%~1"
set "DL_OUT=%~2"
where curl.exe >nul 2>&1
if !ERRORLEVEL!==0 (
  curl.exe -fL --retry 2 --progress-bar -o "!DL_OUT!" "!DL_URL!"
  exit /b !ERRORLEVEL!
)
powershell -NoProfile -ExecutionPolicy Bypass -Command "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; Invoke-WebRequest -UseBasicParsing -Uri $env:DL_URL -OutFile $env:DL_OUT"
exit /b !ERRORLEVEL!

:install_ytdlp
echo.
echo [DOWNLOAD] Fetching latest yt-dlp.exe...
set "TMP_YT=!TOOLS_DIR!\yt-dlp.exe.tmp"
if exist "!TMP_YT!" del /f /q "!TMP_YT!" >nul 2>&1
call :download_file "!YTDLP_URL!" "!TMP_YT!"
if errorlevel 1 (
  echo [WARN] Failed to download yt-dlp.exe. Check your internet connection.
  if exist "!TMP_YT!" del /f /q "!TMP_YT!" >nul 2>&1
  exit /b 1
)
move /Y "!TMP_YT!" "!TOOLS_DIR!\yt-dlp.exe" >nul
echo [OK] Installed latest yt-dlp.exe in .\ffmpeg\
exit /b 0

:install_ffmpeg
echo.
echo [DOWNLOAD] Fetching latest FFmpeg ^& FFprobe release build ^(essentials ~90 MB^)...
set "TMP_FF_ZIP=%TEMP%\media-hub-ffmpeg.zip"
set "TMP_FF_DIR=%TEMP%\media-hub-ffmpeg-extract"
if exist "!TMP_FF_ZIP!" del /f /q "!TMP_FF_ZIP!" >nul 2>&1
if exist "!TMP_FF_DIR!" rmdir /s /q "!TMP_FF_DIR!" >nul 2>&1
call :download_file "!FFMPEG_URL!" "!TMP_FF_ZIP!"
if errorlevel 1 (
  echo [WARN] Failed to download FFmpeg archive. Check your internet connection.
  if exist "!TMP_FF_ZIP!" del /f /q "!TMP_FF_ZIP!" >nul 2>&1
  exit /b 1
)
echo [EXTRACT] Extracting ffmpeg.exe and ffprobe.exe into .\ffmpeg\...
powershell -NoProfile -ExecutionPolicy Bypass -Command "Expand-Archive -Path $env:TMP_FF_ZIP -DestinationPath $env:TMP_FF_DIR -Force; Get-ChildItem -Path $env:TMP_FF_DIR -Recurse -File -Include ffmpeg.exe,ffprobe.exe | ForEach-Object { Copy-Item $_.FullName -Destination (Join-Path $env:TOOLS_DIR $_.Name) -Force }"
if errorlevel 1 (
  echo [WARN] Failed to extract FFmpeg binaries.
) else (
  echo [OK] Installed latest ffmpeg.exe ^& ffprobe.exe in .\ffmpeg\
)
if exist "!TMP_FF_ZIP!" del /f /q "!TMP_FF_ZIP!" >nul 2>&1
if exist "!TMP_FF_DIR!" rmdir /s /q "!TMP_FF_DIR!" >nul 2>&1
exit /b 0

:install_deno
echo.
echo [DOWNLOAD] Fetching latest Deno JS runtime...
set "TMP_DENO_ZIP=%TEMP%\media-hub-deno.zip"
set "TMP_DENO_DIR=%TEMP%\media-hub-deno-extract"
if exist "!TMP_DENO_ZIP!" del /f /q "!TMP_DENO_ZIP!" >nul 2>&1
if exist "!TMP_DENO_DIR!" rmdir /s /q "!TMP_DENO_DIR!" >nul 2>&1
call :download_file "!DENO_URL!" "!TMP_DENO_ZIP!"
if errorlevel 1 (
  echo [WARN] Failed to download Deno. YouTube extraction will still use Node.js if installed.
  if exist "!TMP_DENO_ZIP!" del /f /q "!TMP_DENO_ZIP!" >nul 2>&1
  exit /b 1
)
echo [EXTRACT] Extracting deno.exe into .\ffmpeg\...
powershell -NoProfile -ExecutionPolicy Bypass -Command "Expand-Archive -Path $env:TMP_DENO_ZIP -DestinationPath $env:TMP_DENO_DIR -Force; Get-ChildItem -Path $env:TMP_DENO_DIR -Recurse -File -Filter deno.exe | ForEach-Object { Copy-Item $_.FullName -Destination (Join-Path $env:TOOLS_DIR $_.Name) -Force }"
if errorlevel 1 (
  echo [WARN] Failed to extract deno.exe.
) else (
  echo [OK] Installed latest deno.exe in .\ffmpeg\
)
if exist "!TMP_DENO_ZIP!" del /f /q "!TMP_DENO_ZIP!" >nul 2>&1
if exist "!TMP_DENO_DIR!" rmdir /s /q "!TMP_DENO_DIR!" >nul 2>&1
exit /b 0
