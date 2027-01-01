# The made-up camera and its reader, for the tests in the throwaway Windows: target\release\probe.exe and fakecam.dll.   pwsh -NoProfile -File build.ps1
$ErrorActionPreference = 'Stop'; $env:RUSTFLAGS = '-C target-feature=+crt-static'; Push-Location $PSScriptRoot
try { (Get-Process -Id $PID).PriorityClass = 'BelowNormal'; cargo build --release --locked --offline --target-dir target; if ($LASTEXITCODE) { throw 'The made-up camera did not build.' } } finally { $env:RUSTFLAGS = $null; Pop-Location }
