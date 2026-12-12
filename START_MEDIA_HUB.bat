@echo off
title Media Hub
cd /d "%~dp0"
echo Starting Media Hub on http://localhost:8080 ...
start "" http://localhost:8080
node server.js
pause
