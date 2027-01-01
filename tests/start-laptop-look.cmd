@echo off
rem Starts laptop-look.ps1: looking at the locked pictures of the trial.
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "laptop-look.ps1"
echo.
echo Done. You can close this window.
pause
