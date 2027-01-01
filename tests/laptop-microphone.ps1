# One trial with a REAL microphone: can a second program listen along, and does switching off cut one that is listening?
# Only after the owner's yes. Counts pieces of sound, keeps none, plays none. Touches one microphone, no camera, no privacy setting.
# probe.exe (tests/camera) lies beside this file. Needs administrator rights. Plain letters only: PowerShell 5.1 reads it.
# -Cut tries the stronger way: Windows refuses to switch off a microphone in use, so its sound service stops for a moment.
# The refused call is not made first there: it leaves 'restart needed' behind, and that alone could make the next one fail.
param([Parameter(Mandatory)][string]$Name, [switch]$Cut)
$P = "$PSScriptRoot\probe.exe"; $task = 'Sekisho trial - microphone back on'
function ends { Get-PnpDevice -Class AudioEndpoint -PresentOnly -EA 0 }
function parent($e) { (Get-PnpDeviceProperty -InstanceId $e.InstanceId -KeyName DEVPKEY_Device_Parent -EA 0).Data }
$mic = @(ends | ? { $_.FriendlyName -eq $Name -and $_.InstanceId -match '\{0\.0\.1\.' })
if($mic.Count -ne 1 -or $mic[0].Status -ne 'OK'){ "STOP: '$Name' is not there once and on. Nothing was changed."; exit 2 }
$id = parent $mic[0]; $dev = @(Get-PnpDevice -InstanceId $id -EA 0)
if($dev.Count -ne 1 -or $dev[0].Class -ne 'MEDIA' -or $dev[0].Status -ne 'OK'){ "STOP: its device was not found. Nothing was changed."; exit 2 }
$others = @(ends | ? { $_.InstanceId -ne $mic[0].InstanceId }); if($others | ? { (parent $_) -eq $id }){ "STOP: something else, perhaps a speaker, hangs on the same device. Nothing was changed."; exit 2 }
foreach($r in 'HKCU:','HKLM:'){ Get-ChildItem "$r\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone" -Recurse -EA 0 | % { $u = Get-ItemProperty $_.PSPath; if($u.LastUsedTimeStart -and $u.LastUsedTimeStop -eq 0){ "STOP: a program uses the microphone now. Nothing was changed."; exit 3 } } }
function start-probe($words, $file){ Start-Process $P $words -PassThru -NoNewWindow -RedirectStandardOutput "$PSScriptRoot\$file" }
function end-probe($p, $ms, $file){ if(-not $p.WaitForExit($ms)){ Stop-Process -Id $p.Id -Force; "  (it hung and was ended)" }; Get-Content "$PSScriptRoot\$file" -EA 0 | % { "  $_" } }
function listen($s, $label, $file){ start-probe "mic $s `"$Name`" $label" $file }
function now($s, $label){ end-probe (listen $s $label 'now.txt') 15000 'now.txt' }
# 'OK' is not enough: when it was in use, Windows only notes 'off' for the next start and the state stays OK.
# The lock's own call. (A rehearsal brings its own.)
if(-not (Get-Command switch-off -EA 0)){ function switch-off { & $P off $id } }
function marked { [bool]((Get-ItemProperty "HKLM:\SYSTEM\CurrentControlSet\Enum\$id" -EA 0).ConfigFlags -band 1) }
function back { (state) -eq 'OK' -and -not (marked) }
function state { (Get-PnpDevice -InstanceId $id -EA 0).Status }
function speakers { ($others | % { "$($_.FriendlyName) $((Get-PnpDevice -InstanceId $_.InstanceId -EA 0).Status)" }) -join ', ' }
if((Get-PnpDeviceProperty -InstanceId $id -KeyName DEVPKEY_Device_IsRebootRequired -EA 0).Data -eq $true){ "STOP: Windows wants a restart for this microphone first. Nothing was changed."; exit 4 }
if(marked){ "STOP: it is marked to be off at the next start already. Nothing was changed."; exit 2 }
"device: $($dev[0].FriendlyName); other sound: $(speakers)"
$off = $false
try {
  if(-not $Cut){
  "-- 1 two programs at once"
  $w = start-probe "who 7 `"$Name`"" 'who.txt'; $a = listen 5 'first' 'first.txt'; "  first is program $($a.Id)"; Start-Sleep 2
  now 1 'second'; end-probe $a 15000 'first.txt'; end-probe $w 15000 'who.txt'
  }
  "-- 2 switched off while a program is listening"
  # The way back does not depend on this script or on the connection: Windows does it by itself in 4 minutes, and at a start.
  # Only the sound services that ran are started again.
  $ran = @('Audiosrv') + @((Get-Service Audiosrv).DependentServices | ? { $_.Status -eq 'Running' } | % { $_.Name })
  $t = (New-ScheduledTaskTrigger -Once -At (Get-Date).AddMinutes(4)), (New-ScheduledTaskTrigger -AtStartup)
  Register-ScheduledTask -TaskName $task -Trigger $t -User 'SYSTEM' -RunLevel Highest -Force -EA Stop -Action (New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -Command `"Start-Service $($ran -join ','); Enable-PnpDevice -InstanceId '$id' -Confirm:`$false`"") -Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable) | Out-Null
  if($Cut){
    "   nobody listening:"; $off = $true; "  $(switch-off), state $(state)"; now 1 'off'; "  other sound: $(speakers)"
    Enable-PnpDevice -InstanceId $id -Confirm:$false -EA Stop; Start-Sleep 2; "  on again: $(back)"; if(-not (back)){ throw 'it did not come back at once' }
    "   somebody listening:"
  }
  $a = listen 8 'listening' 'first.txt'; Start-Sleep 3
  $off = $true; $c = [Diagnostics.Stopwatch]::StartNew()
  # 'finally' starts the sound services too, should anything fail here.
  if($Cut){ Stop-Service Audiosrv -Force -EA Stop; "  sound service stopped after $($c.ElapsedMilliseconds) ms" }
  "  $(switch-off), state $(state), marked $(marked)"
  if($Cut){ $ran | % { Start-Service $_ -EA Stop }; "  sound back after $($c.ElapsedMilliseconds) ms: $($ran -join ', ')" }
  end-probe $a 15000 'first.txt'
  "-- 3 while it is off"; now 1 'off'; "  other sound: $(speakers)"
} catch { "FAULT: $_" } finally {
  "-- 4 back on"
  if($Cut){ foreach($s in @('Audiosrv') + @($ran)){ if($s){ Start-Service $s -EA Continue } }; "  sound service: $((Get-Service Audiosrv).Status)" }
  if($off){ for($i = 0; $i -lt 3; $i++){ try { Enable-PnpDevice -InstanceId $id -Confirm:$false -EA Stop } catch { "  $_" }; Start-Sleep 2; if(back){ break } } }
  "  state $(state), marked off for the next start: $(marked); other sound: $(speakers)"
  if(back){ if($off){ now 1 'on-again' }; Unregister-ScheduledTask -TaskName $task -Confirm:$false -EA 0; "  way back no longer needed, task left: $([bool](Get-ScheduledTask -TaskName $task -EA 0))" }
  else { "  NOT BACK YET: Windows tries by itself within 4 minutes, and at a restart" }
}
