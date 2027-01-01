# The gate in the throwaway Windows, with the made-up camera of tests/camera. Never on a real PC: it installs a service and switches cameras off.
#   python Security/fast/box.py 関所/tests/gate.ps1 sekisho-gate.exe probe.exe fakecam.dll silence.exe
if ($env:USERNAME -ne 'WDAGUtilityAccount') { 'Only in the throwaway Windows.'; exit 1 }
$ErrorActionPreference = 'Continue'; $script:bad = 0; $C = 'C:\cam'; $id = '{5b0f6a52-7d1e-4c39-9a44-0c2b8f6e1d77}'
function Check($what, $ok, $more = '') { if ($ok) { "ok   $what" } else { $script:bad++; "BAD  $what  $more" } }
function Until($seconds, [scriptblock]$is) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.Elapsed.TotalSeconds -lt $seconds) { if (& $is) { return $true }; Start-Sleep -Milliseconds 150 }; $false }
md $C -Force | Out-Null; Copy-Item C:\mine\* $C; icacls $C /grant '*S-1-1-0:(OI)(CI)RX' /T /Q | Out-Null; $G = "$C\sekisho-gate.exe"; $probe = "$C\probe.exe"
# The made-up camera, and cameras allowed in here.
foreach ($h in 'HKLM:', 'HKCU:') { $k = "$h\SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\webcam"; New-Item $k -Force -EA 0 | Out-Null; Set-ItemProperty $k Value Allow -EA 0; if ($h -eq 'HKCU:') { New-Item "$k\NonPackaged" -Force -EA 0 | Out-Null; Set-ItemProperty "$k\NonPackaged" Value Allow -EA 0 } }
Restart-Service camsvc -Force -EA 0
foreach ($v in @('/ve', "$C\fakecam.dll"), @('/v', 'ThreadingModel', 'Both')) { if ($v.Count -eq 2) { reg add "HKLM\SOFTWARE\Classes\CLSID\$id\InprocServer32" /ve /d $v[1] /f | Out-Null } else { reg add "HKLM\SOFTWARE\Classes\CLSID\$id\InprocServer32" /v $v[1] /d $v[2] /f | Out-Null } }
function Plug { $script:cam = Start-Process $probe 'dev 300' -PassThru -NoNewWindow -RedirectStandardOutput "$C\make.txt"; $null = Until 15 { Get-Content "$C\make.txt" -EA 0 }; Get-Content "$C\make.txt" }
function Unplug { Stop-Process -Id $script:cam.Id -Force -EA 0; $null = Until 10 { -not (Get-PnpDevice -Class Camera -PresentOnly -EA 0) } }
function Dev { Get-PnpDevice -Class Camera -PresentOnly -EA 0 | Select-Object -First 1 }
function Off { (Dev).Problem -eq 'CM_PROB_DISABLED' }
# The stand-in has no pictures: that it is on or off is asked of Windows. Whether a program really sees nothing is tried with a camera that works.
function Sees { $null -ne (Dev) -and -not (Off) }
function Low($line) { Remove-Item "$C\low.txt" -EA 0; icacls $C /grant '*S-1-5-32-545:(OI)(CI)M' /Q | Out-Null; Set-Content "$C\low.cmd" "@$line" -Encoding Ascii; runas /trustlevel:0x20000 "cmd /c $C\low.cmd > $C\low.txt 2>&1" | Out-Null; $null = Until 8 { (Get-Item "$C\low.txt" -EA 0).Length -gt 0 }; Start-Sleep -Milliseconds 300; (Get-Content "$C\low.txt" -EA 0) -join ' ' }
function Held { @((Get-Item 'HKLM:\SOFTWARE\Sekisho\Gate\Off' -EA 0).Property).Count }

$m = Plug; if ($m -notmatch 'stand-in made .* class 0\)') { "STOP: $m"; '1 bad'; exit 1 }; $null = Until 10 { Dev }; "the camera: $((Dev).InstanceId)"
Check 'the made-up camera works' (Sees)
$said = & $G install 2>&1; Check 'it installs' ($LASTEXITCODE -eq 0) "$said"
Check 'the camera is off at once' (Off); Check 'a program finds no camera' (-not (Sees)); Check 'it is written down' ((Held) -eq 1)
$s = (& $G status) -join ' '; Check 'status says so' ($s -match 'camera closed 0 1 0') $s

# Whoever has no yes
$l = Low "$G open camera 60"; Check 'opening without a yes is refused' ($l -match "administrator's yes") $l; Check 'and it stays off' (Off)
$l = Low "$G status"; Check 'looking is free' ($l -match 'camera closed') $l
$l = Low "$G uninstall"; Check 'taking it away needs a yes' ($l -match "administrator's yes") $l
$l = Low 'sc stop SekishoGate'; Check 'stopping the service needs a yes' ($l -match '5:|denied') $l
$l = Low "pnputil /enable-device `"$((Dev).InstanceId)`""; Check 'switching the camera on needs a yes' ((Off) -and $l -match 'denied|administrator|fail') $l
$exe = 'C:\Program Files\Sekisho\sekisho-gate.exe'; $h = (Get-FileHash $exe).Hash; $l = Low "copy /y C:\cam\probe.exe `"$exe`""; Check 'its program cannot be swapped' ($l -match 'denied' -and $h -eq (Get-FileHash $exe).Hash) $l
$l = Low 'reg add HKLM\SOFTWARE\Sekisho\Gate\Off /v x /d camera /f'; Check 'its record cannot be changed' ($l -match 'denied') $l

# The pipe
$took = try { $p = New-Object IO.Pipes.NamedPipeServerStream('Sekisho-gate', 'InOut', 2); $p.Dispose(); $true } catch { $false }; Check 'nobody else can take its place' (-not $took)
function Raw([byte[]]$b) { $c = (New-Object IO.Pipes.NamedPipeClientStream('.', 'Sekisho-gate', [IO.Pipes.PipeAccessRights]'ReadData, WriteData, ReadAttributes, WriteAttributes, Synchronize', [IO.Pipes.PipeOptions]::None, [Security.Principal.TokenImpersonationLevel]::Identification, [IO.HandleInheritability]::None)); try { $c.Connect(5000); $c.Write($b, 0, $b.Length); $r = New-Object byte[] 512; $n = $c.Read($r, 0, 512); [Text.Encoding]::ASCII.GetString($r, 0, $n) } catch { 'cut off' } finally { $c.Dispose() } }
Check 'rubbish is no order' ((Raw ([byte[]](0..40))) -eq 'what'); Check 'nor is something too long' ((Raw ([byte[]](,65 * 400))) -in 'cut off', 'what', '')
$hold = (New-Object IO.Pipes.NamedPipeClientStream('.', 'Sekisho-gate', [IO.Pipes.PipeAccessRights]'ReadData, WriteData, ReadAttributes, WriteAttributes, Synchronize', [IO.Pipes.PipeOptions]::None, [Security.Principal.TokenImpersonationLevel]::Identification, [IO.HandleInheritability]::None)); $hold.Connect(5000); $w = [Diagnostics.Stopwatch]::StartNew(); $s = (& $G status) -join ' '; Check 'a silent asker holds nobody up' ($s -match 'camera closed' -and $w.Elapsed.TotalSeconds -lt 5) "$s $($w.Elapsed.TotalSeconds) s"; $hold.Dispose()

# Others stand in the door without a pause: closing still works, without anybody's rights.
$null = & $G open camera 5; $null = Until 8 { -not (Off) }
Set-Content "$C\crowd.ps1" '$e = (Get-Date).AddSeconds(25); while ((Get-Date) -lt $e) { $c = New-Object IO.Pipes.NamedPipeClientStream ".", "Sekisho-gate", ([IO.Pipes.PipeAccessRights]"ReadData, WriteData, ReadAttributes, WriteAttributes, Synchronize"), ([IO.Pipes.PipeOptions]::None), ([Security.Principal.TokenImpersonationLevel]::Identification), ([IO.HandleInheritability]::None); try { $c.Connect(300); Start-Sleep -Milliseconds 350 } catch { } finally { $c.Dispose() } }'
$crowd = 1..4 | % { Start-Process powershell "-NoProfile -ExecutionPolicy Bypass -File $C\crowd.ps1" -PassThru -WindowStyle Hidden }; Start-Sleep 4; $l = Low 'sc control SekishoGate 129'; Check 'closing works while others crowd the door, and needs no rights' (Until 4 { Off }) $l
$crowd | % { Stop-Process -Id $_.Id -Force -EA 0 }; Check 'and the gate answers again after that' (Until 8 { (& $G status) -match 'camera closed' })
$l = Low 'sc control SekishoGate 140'; Check 'no other number does anything' ((Off) -and (& $G status) -match 'camera closed') $l

# Open for a minute
$s = (& $G open camera 1) -join ' '; $w = [Diagnostics.Stopwatch]::StartNew(); Check 'it opens with a yes' ($s -match 'camera open' -and $s -match 'microphone closed') $s
Check 'now the camera works' (Until 8 { Sees }); Check 'nothing is written down while it is open' ((Held) -eq 0)
$early = -not (Off); $shut = Until 75 { Off }; Check 'it closes by itself after the minute' ($early -and $shut -and $w.Elapsed.TotalSeconds -gt 55) "$($w.Elapsed.TotalSeconds) s"

# Somebody with rights switches it on, or ends the service
$d = (Dev).InstanceId; pnputil /enable-device "$d" | Out-Null; Check 'switched on behind its back: off again' (Until 8 { Off }); $s = (& $G status) -join ' '; Check 'and it says so' ($s -match 'others [1-9]') $s
& $G open camera 10 | Out-Null; $null = Until 5 { -not (Off) }; $n = (Get-CimInstance Win32_Service -Filter "Name='SekishoGate'").ProcessId; taskkill /f /pid $n | Out-Null
Check 'ended by force it comes back, closed' (Until 15 { (Get-CimInstance Win32_Service -Filter "Name='SekishoGate'").State -eq 'Running' -and (Off) })
& $G open camera 10 | Out-Null; $null = Until 5 { -not (Off) }; & $G close | Out-Null; Check 'closing works at once' (Off)

# An update over the top, and the ways back
$said = & $G install 2>&1; Check 'an update goes over it, still closed' ($LASTEXITCODE -eq 0 -and (Off) -and (Held) -eq 1) "$said"
$t = cmd /c '"C:\Program Files\Sekisho\Give everything back.cmd" quiet'; Check 'the way back by hand works' (-not (Off) -and (Held) -eq 0) "$t"; Check 'the camera works again' (Until 5 { Sees }); Check 'the service is off for good' ((Get-Service SekishoGate).Status -eq 'Stopped' -and (Get-Service SekishoGate).StartType -eq 'Disabled')
& $G install | Out-Null; Check 'installed again, closed again' (Off)
$said = & $G uninstall 2>&1; Check 'it takes itself away' ($LASTEXITCODE -eq 0) "$said"; Check 'the camera is on' (-not (Off)); Check 'and works' (Until 5 { Sees })
Check 'nothing is left' (-not (Get-Service SekishoGate -EA 0) -and -not (Test-Path 'HKLM:\SOFTWARE\Sekisho') -and -not (Test-Path 'C:\Program Files\Sekisho'))

# The sound that stops for a moment while a microphone goes off. There is no microphone in here: whether that cuts a listener is tried with a real one.
function Sound { (Get-Service Audiosrv).Status -eq 'Running' }; function Note { @((Get-ItemProperty 'HKLM:\SOFTWARE\Sekisho\Gate' -EA 0).Silenced | ? { $_ }).Count }; $q = "$C\silence.exe"
Start-Service Audiosrv -EA 0; Check 'the sound runs in here' (Until 10 { Sound }); Check 'nobody listens' ((& $q listened) -match 'listened false')
$k = 'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone\NonPackaged\made-up'; New-Item $k -Force | Out-Null; New-ItemProperty $k LastUsedTimeStart -PropertyType QWord -Value 5 | Out-Null; New-ItemProperty $k LastUsedTimeStop -PropertyType QWord -Value 0 | Out-Null
Check 'somebody who listens is seen' ((& $q listened) -match 'listened true'); Set-ItemProperty $k LastUsedTimeStop 6; Check 'and that they stopped' ((& $q listened) -match 'listened false')
$s = & $q pause; Check 'the sound stops, and it is written down' ($s -match 'pause true' -and -not (Sound) -and (Note) -ge 1) $s; $s = & $q back; Check 'and comes back' ($s -match 'back true' -and (Sound) -and (Note) -eq 0) $s
Stop-Service Audiosrv -Force; $s = (& $q pause) + (& $q back); Check 'sound somebody else stopped stays stopped' (-not (Sound) -and (Note) -eq 0) $s; Start-Service Audiosrv
& $G install | Out-Null; & $q pause | Out-Null; $was = -not (Sound); taskkill /f /pid (Get-CimInstance Win32_Service -Filter "Name='SekishoGate'").ProcessId | Out-Null; Check 'after a crash in the middle the sound comes back' ($was -and (Until 15 { (Sound) -and (Note) -eq 0 }))
Stop-Service SekishoGate; & $q pause | Out-Null; $was = -not (Sound); $t = cmd /c '"C:\Program Files\Sekisho\Give everything back.cmd" quiet'; Check 'the way back by hand brings the sound too' ($was -and (Sound) -and (Note) -eq 0) "$t"
& $G install | Out-Null; Stop-Service SekishoGate; & $q pause | Out-Null; $was = -not (Sound); $said = & $G uninstall 2>&1; Check 'taking it away brings the sound too' ($was -and (Sound) -and -not (Test-Path 'HKLM:\SOFTWARE\Sekisho')) "$said"

# A headset: speaker and microphone on one device. Only the microphone's part may go off, and the sound always stops for it.
function Mic { Get-PnpDevice -InstanceId 'SWD\MMDEVAPI\{0.0.1.00000000}.{5B0F6A52-7D1E-4C39-9A44-0C2B8F6E1D78}' -EA 0 }; function Whole { Get-PnpDevice -InstanceId 'SWD\SEKISHO\HEADSET0' -EA 0 }; function Ran { (Get-Process -Id (Get-CimInstance Win32_Service -Filter "Name='Audiosrv'").ProcessId -EA 0).StartTime }
function Head($what) { $script:head = Start-Process $probe "$what 300" -PassThru -NoNewWindow -RedirectStandardOutput "$C\head.txt"; $null = Until 20 { (Get-Content "$C\head.txt" -EA 0) -contains 'ready' } }
& $G install | Out-Null; $t = Ran; Head headset; Check 'the microphone of a headset goes off' (Until 10 { (Mic).Problem -eq 'CM_PROB_DISABLED' }) ((Get-Content "$C\head.txt") -join ' | '); $null = Until 10 { (Sound) -and (Note) -eq 0 }
Check 'its speaker stays on' ((Whole).Status -eq 'OK' -and (Get-PnpDevice -InstanceId 'SWD\MMDEVAPI\{0.0.0.00000000}.{5B0F6A52-7D1E-4C39-9A44-0C2B8F6E1D79}' -EA 0).Problem -ne 'CM_PROB_DISABLED'); Check 'the sound stopped for it, though nobody was listed' ((Sound) -and (Ran) -ne $t) "$t, $(Ran)"
$s = (& $G open microphone 1) -join ' '; Check 'opened, it is on' ((Mic).Problem -ne 'CM_PROB_DISABLED' -and $s -match 'microphone open') $s; $t = Ran; Start-Sleep 1; $s = (& $G close) -join ' '; Check 'closed, it is off, and the sound stopped again' ((Mic).Problem -eq 'CM_PROB_DISABLED' -and (Until 5 { Sound }) -and (Ran) -ne $t -and (Note) -eq 0) $s
$t = Ran; Start-Sleep 5; Check 'then the sound is left alone' ((Ran) -eq $t); $null = & $G uninstall; Check 'the headset is on again' ((Mic).Problem -ne 'CM_PROB_DISABLED'); Stop-Process -Id $script:head.Id -Force; $null = Until 10 { -not (Whole).Present }
# A microphone alone goes off as a whole device, and nobody hears a gap. Its speaker is still known to Windows, so first that is forgotten.
pnputil /remove-device 'SWD\MMDEVAPI\{0.0.0.00000000}.{5B0F6A52-7D1E-4C39-9A44-0C2B8F6E1D79}' | Out-Null; & $G install | Out-Null; $t = Ran; Head microphone; Check 'a microphone alone goes off as a whole' (Until 10 { (Whole).Problem -eq 'CM_PROB_DISABLED' }) "$((Whole).Problem), $((Mic).Problem)"; Check 'without stopping the sound' ((Ran) -eq $t); $null = & $G uninstall; Check 'and comes back' ((Whole).Status -eq 'OK'); Stop-Process -Id $script:head.Id -Force

# Unplugged while it is switched off
& $G install | Out-Null; $was = Off; Unplug; $gone = -not (Dev); $said = & $G uninstall 2>&1; $m = Plug; $null = Until 10 { Dev }
Check 'a camera unplugged while off comes back on' ($was -and $gone -and -not (Off) -and (Until 5 { Sees })) "was off: $was, was gone: $gone, $said"
Stop-Process -Id $script:cam.Id -Force -EA 0; "$script:bad bad"
