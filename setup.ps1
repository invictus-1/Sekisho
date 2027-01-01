# Builds dist\Sekisho-Setup-<version>.exe: the gate first, then the window that carries it. The setup is the window itself.   pwsh -NoProfile -File setup.ps1
$ErrorActionPreference = 'Stop'; $root = $PSScriptRoot
pwsh -NoProfile -File "$root\build.ps1"; if ($LASTEXITCODE) { throw 'The gate did not build.' }
pwsh -NoProfile -File "$root\window\build.ps1"; if ($LASTEXITCODE) { throw 'The window did not build.' }
$version = { param($f) (Select-String $f -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value }; $v = & $version "$root\window\Cargo.toml"; if ($v -ne (& $version "$root\Cargo.toml")) { throw 'The gate and the window have different versions.' }
# The gate inside it is the one just built, byte for byte.
$exe = [IO.File]::ReadAllBytes("$root\window\target\release\sekisho.exe"); $gate = [IO.File]::ReadAllBytes("$root\target\release-build\release\sekisho-gate.exe"); $l = [Text.Encoding]::Latin1
if ($l.GetString($exe).IndexOf($l.GetString($gate), [StringComparison]::Ordinal) -lt 0) { throw 'The gate just built is not in the setup.' }
New-Item -ItemType Directory -Force "$root\dist" | Out-Null; $to = "$root\dist\Sekisho-Setup-$v.exe"; [IO.File]::WriteAllBytes($to, $exe)
"$to  $([math]::Round($exe.Length / 1MB, 1)) MB, $((Get-FileHash $to).Hash)"
"Before a release it is signed with the suite's key. Without that, Seikatsu refuses it."
