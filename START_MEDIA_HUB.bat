@echo off
setlocal EnableExtensions
title Media Hub
cd /d "%~dp0"

if exist "%ProgramFiles%\nodejs" set "PATH=%ProgramFiles%\nodejs;%PATH%"
if exist "%LOCALAPPDATA%\Microsoft\WinGet\Links" set "PATH=%LOCALAPPDATA%\Microsoft\WinGet\Links;%PATH%"

where node >nul 2>&1
if errorlevel 1 (
  echo [ERROR] Node.js v22+ is not installed or not in PATH.
  echo Run SETUP_MEDIA_HUB.bat first to install requirements and create folders.
  pause
  exit /b 1
)

if not exist "%~dp0config.json" (
  echo First run detected - creating Videos, Audios, ffmpeg folders and config.json...
  node "%~dp0scripts\setup.js" --auto
  if errorlevel 1 (
    echo Setup failed. Try running SETUP_MEDIA_HUB.bat to install missing requirements.
    pause
    exit /b 1
  )
)

set "PORT_VAL=%PORT%"
if "%PORT_VAL%"=="" (
  for /f "usebackq delims=" %%P in (`node -p "try{JSON.parse(require('fs').readFileSync('./config.json','utf8')).port||8080}catch{8080}" 2^>nul`) do set "PORT_VAL=%%P"
)
if "%PORT_VAL%"=="" set "PORT_VAL=8080"

echo Starting Media Hub on http://localhost:%PORT_VAL% ...
start "" http://localhost:%PORT_VAL%
node server.js
pause
endlocal
