@echo off
rem Starts laptop-short.ps1. What it says is also written to result-short.txt.
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -Command "& .\laptop-short.ps1 | Tee-Object result-short.txt"
echo.
echo Done. You can close this window.
pause
