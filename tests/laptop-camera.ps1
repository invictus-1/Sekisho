# One trial with a REAL camera: can a second program read along, and does switching off cut a program that is watching?
# Only after the owner's yes. Counts pictures, keeps none. Touches one camera, no microphone, no privacy setting.
# probe.exe (tests/camera) lies beside this file. Needs administrator rights. Plain letters only: PowerShell 5.1 reads it.
param([Parameter(Mandatory)][string]$Name)
$P = "$PSScriptRoot\probe.exe"; $task = 'Sekisho trial - camera back on'
$cam = @(Get-PnpDevice -Class Camera -EA 0 | ? { $_.FriendlyName -eq $Name })
if($cam.Count -ne 1 -or $cam[0].Status -ne 'OK'){ "STOP: '$Name' is not there once and on. Nothing was changed."; exit 2 }
$id = $cam[0].InstanceId
foreach($r in 'HKCU:','HKLM:'){ Get-ChildItem "$r\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\webcam" -Recurse -EA 0 | % { $u = Get-ItemProperty $_.PSPath; if($u.LastUsedTimeStart -and $u.LastUsedTimeStop -eq 0){ "STOP: a program uses the camera now. Nothing was changed."; exit 3 } } }
function start-probe($words, $file){ Start-Process $P $words -PassThru -NoNewWindow -RedirectStandardOutput "$PSScriptRoot\$file" }
function end-probe($p, $ms, $file){ if(-not $p.WaitForExit($ms)){ Stop-Process -Id $p.Id -Force; "  (it hung and was ended)" }; Get-Content "$PSScriptRoot\$file" -EA 0 | % { "  $_" } }
function read-now($words, $file = 'now.txt'){ end-probe (start-probe $words $file) 15000 $file }
function back { (state) -eq 'OK' -and -not ((Get-ItemProperty "HKLM:\SYSTEM\CurrentControlSet\Enum\$id" -EA 0).ConfigFlags -band 1) }   # Windows may only note 'off' for the next start
function state { (Get-PnpDevice -InstanceId $id -EA 0).Status }
$off = $false
try {
  "-- 1 alone"; read-now 'read 0 2 alone'
  "-- 2 a second program while the first holds the camera for itself"
  $w = start-probe 'watch 9' 'watch.txt'; $a = start-probe 'read 0 6 first' 'first.txt'; "  first is program $($a.Id)"; Start-Sleep 3
  read-now 'read 1 1 second-sharing'; read-now 'read 0 1 second-alone'; end-probe $a 15000 'first.txt'; end-probe $w 15000 'watch.txt'
  "-- 3 both sharing"; $a = start-probe 'read 1 4 first' 'first.txt'; Start-Sleep 2; read-now 'read 1 1 second'; end-probe $a 15000 'first.txt'
  "-- 4 switched off while a program is watching"
  # The way back does not depend on this script or on the connection: Windows does it by itself in 4 minutes, and at a start.
  $t = (New-ScheduledTaskTrigger -Once -At (Get-Date).AddMinutes(4)), (New-ScheduledTaskTrigger -AtStartup)
  Register-ScheduledTask -TaskName $task -Trigger $t -User 'SYSTEM' -RunLevel Highest -Force -EA Stop -Action (New-ScheduledTaskAction -Execute 'pnputil.exe' -Argument "/enable-device `"$id`"") -Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable) | Out-Null
  $a = start-probe 'read 1 7 watching' 'first.txt'; Start-Sleep 3
  $off = $true; $c = [Diagnostics.Stopwatch]::StartNew(); pnputil /disable-device "$id" | Select-Object -Last 1; "  took $($c.ElapsedMilliseconds) ms, answer $LASTEXITCODE, state $(state)"
  end-probe $a 15000 'first.txt'
  "-- 5 opened while it is off"; read-now 'read 1 1 off'
} catch { "FAULT: $_" } finally {
  "-- 6 back on"
  if($off){ for($i = 0; $i -lt 3; $i++){ try { Enable-PnpDevice -InstanceId $id -Confirm:$false -EA Stop } catch { "  $_" }; Start-Sleep 2; if(back){ break } } }
  "  state $(state)"
  if(back){ if($off){ read-now 'read 1 1 on-again' }; Unregister-ScheduledTask -TaskName $task -Confirm:$false -EA 0; "  way back no longer needed, task left: $([bool](Get-ScheduledTask -TaskName $task -EA 0))" }
  else { "  NOT BACK YET: Windows switches it on by itself within 4 minutes, and at a restart" }
}
