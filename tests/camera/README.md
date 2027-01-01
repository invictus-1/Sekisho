A made-up camera (grey pictures), stand-in devices, and a reader for camera and microphone that counts and keeps nothing.
`pwsh -NoProfile -File build.ps1` makes `fakecam.dll` and `probe.exe` in `target/release`. They belong in the throwaway Windows (Windows Sandbox) only; `../box.py` starts the tests there.
