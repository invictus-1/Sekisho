@echo off
rem Starts laptop-camera-page.ps1 at the PC itself, with a yes, and keeps what it says in result.txt beside it.
net session >nul 2>&1
if errorlevel 1 (
  powershell -NoProfile -Command "Start-Process -Verb RunAs -FilePath '%~f0'"
  exit /b
)
cd /d "%~dp0"
echo The trial takes about 5 minutes. The lines with three arrows say what to do. Please leave this window open until it says Done.
powershell -NoProfile -ExecutionPolicy Bypass -Command "& '.\laptop-camera-page.ps1' -Name 'Microphone Array on SoundWire Device (Realtek Microphone)' *>&1 | Tee-Object result.txt"
echo.
echo Done. You can close this window.
if not "%1"=="quiet" pause
