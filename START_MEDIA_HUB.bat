@echo off
title Media Hub
cd /d "%~dp0"

if not exist "%~dp0config.json" (
  echo First run detected - analyzing paths and requirements...
  node "%~dp0scripts\setup.js" --auto
  if errorlevel 1 (
    echo Setup failed. Try running SETUP_MEDIA_HUB.bat to install missing requirements.
    pause
    exit /b 1
  )
)

echo Starting Media Hub on http://localhost:8080 ...
start "" http://localhost:8080
node server.js
pause
