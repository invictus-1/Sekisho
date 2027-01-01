# Builds target\release\sekisho.exe without the name or the folders of whoever builds it.   pwsh -NoProfile -File build.ps1
$ErrorActionPreference = 'Stop'; $root = $PSScriptRoot; $suite = Split-Path (Split-Path $root); Push-Location $root
try {
    $env:CARGO_ENCODED_RUSTFLAGS = '-C', 'target-feature=+crt-static', "--remap-path-prefix=$env:USERPROFILE=~", "--remap-path-prefix=$suite=." -join [char]0x1f
    (Get-Process -Id $PID).PriorityClass = 'BelowNormal'; cargo build --release --locked --offline --target-dir target; if ($LASTEXITCODE) { throw 'The window did not build.' }
    $exe = "$root\target\release\sekisho.exe"; $bytes = [IO.File]::ReadAllBytes($exe)
    foreach ($text in [Text.Encoding]::UTF8.GetString($bytes), [Text.Encoding]::Unicode.GetString($bytes), [Text.Encoding]::Unicode.GetString($bytes, 1, $bytes.Length - 1)) {
        if ($text -match '(?i)vcruntime140|api-ms-win-crt') { throw 'It needs the Visual C++ runtime.' }
        if ($text -match 'SEKISHO-HAS-THE-MADE-UP-CAMERA') { throw 'The made-up camera of the tests is in it.' }
        if ($text -match '(?i)users[\\/]+' + [regex]::Escape($env:USERNAME) -or $text -match '(?i)' + [regex]::Escape($suite) + '[\\/]') { throw 'It contains a path or the name of whoever built it.' }
    }
    "$exe $((Get-FileHash $exe).Hash)"
} finally { $env:CARGO_ENCODED_RUSTFLAGS = $null; Pop-Location }
