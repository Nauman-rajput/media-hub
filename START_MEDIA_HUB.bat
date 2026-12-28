@echo off
setlocal EnableExtensions
title Media Hub (Rust)
cd /d "%~dp0"

if exist "%USERPROFILE%\.cargo\bin" set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
if exist "%USERPROFILE%\.local\llvm-mingw\bin" set "PATH=%USERPROFILE%\.local\llvm-mingw\bin;%PATH%"
if exist "%LOCALAPPDATA%\Microsoft\WinGet\Links" set "PATH=%LOCALAPPDATA%\Microsoft\WinGet\Links;%PATH%"

set "BIN_EXE=%~dp0media-hub.exe"
if not exist "%BIN_EXE%" (
  if exist "%~dp0target\x86_64-pc-windows-gnullvm\release\media-hub.exe" (
    copy /Y "%~dp0target\x86_64-pc-windows-gnullvm\release\media-hub.exe" "%BIN_EXE%" >nul
  ) else if exist "%~dp0target\release\media-hub.exe" (
    copy /Y "%~dp0target\release\media-hub.exe" "%BIN_EXE%" >nul
  ) else (
    where cargo >nul 2>&1
    if errorlevel 1 (
      echo [ERROR] media-hub.exe not found and Rust/Cargo is not installed.
      echo Run SETUP_MEDIA_HUB.bat first.
      pause
      exit /b 1
    )
    echo Building Media Hub Rust backend (release)...
    cargo build --release
    if errorlevel 1 (
      echo [ERROR] Cargo release build failed.
      pause
      exit /b 1
    )
    if exist "%~dp0target\x86_64-pc-windows-gnullvm\release\media-hub.exe" (
      copy /Y "%~dp0target\x86_64-pc-windows-gnullvm\release\media-hub.exe" "%BIN_EXE%" >nul
    ) else if exist "%~dp0target\release\media-hub.exe" (
      copy /Y "%~dp0target\release\media-hub.exe" "%BIN_EXE%" >nul
    )
  )
)

if not exist "%~dp0config.json" (
  echo First run detected - creating Videos, Audios, ffmpeg folders and config.json...
  "%BIN_EXE%" --setup --auto
  if errorlevel 1 (
    echo Setup failed. Try running SETUP_MEDIA_HUB.bat.
    pause
    exit /b 1
  )
)

set "PORT_VAL=%PORT%"
if "%PORT_VAL%"=="" (
  for /f "usebackq delims=" %%P in (`powershell -NoProfile -Command "try { (Get-Content '.\config.json' -Raw | ConvertFrom-Json).port } catch { 8080 }" 2^>nul`) do set "PORT_VAL=%%P"
)
if "%PORT_VAL%"=="" set "PORT_VAL=8080"

echo Starting Media Hub (Rust) on http://localhost:%PORT_VAL% ...
start "" http://localhost:%PORT_VAL%
"%BIN_EXE%"
pause
endlocal
