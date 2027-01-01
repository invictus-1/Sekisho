# The finished lock for a few minutes on a REAL PC: install, open, listen, close, take away. Only after the owner's yes.
# Counts pieces of sound, keeps none, plays none, takes no picture. Everything is as before afterwards.
# Beside it: sekisho-gate.exe, silence.exe (examples), probe.exe (tests/camera). Needs administrator rights. Plain letters only.
# -Rehearse normal|crash|stuck|cut is for the throwaway Windows, which has no microphone.
param([Parameter(Mandatory)][string]$Name, [string]$Rehearse)
if($Rehearse -and $env:USERNAME -ne 'WDAGUtilityAccount'){ 'A rehearsal belongs in the throwaway Windows.'; exit 1 }
$G = "$PSScriptRoot\sekisho-gate.exe"; $P = "$PSScriptRoot\probe.exe"; $task = 'Sekisho trial - everything back on'; $script:bad = 0
function Check($what, $ok, $more = ''){ if($ok){ "ok   $what" } else { $script:bad++; "BAD  $what  $more" } }
function Until($s, [scriptblock]$is){ $w = [Diagnostics.Stopwatch]::StartNew(); while($w.Elapsed.TotalSeconds -lt $s){ if(& $is){ return $true }; Start-Sleep -Milliseconds 100 }; $false }
function Problem($id){ (Get-PnpDevice -InstanceId $id -EA 0).Problem }
function Flags($id){ [int](Get-ItemProperty "HKLM:\SYSTEM\CurrentControlSet\Enum\$id" -EA 0).ConfigFlags }
function Wants($id){ (Get-PnpDeviceProperty -InstanceId $id -KeyName DEVPKEY_Device_IsRebootRequired -EA 0).Data -eq $true }
function AllOff($list){ -not @($list | ? { (Problem $_) -ne 'CM_PROB_DISABLED' }) }
function AllOn($list){ -not @($list | ? { (Get-PnpDevice -InstanceId $_ -EA 0).Status -ne 'OK' -or ((Flags $_) -band 1) }) }
function Gate { (& $G @args 2>&1) -join ' ' }
function Listen($s, $label, $file){ Start-Process $P "mic $s `"$Name`" $label" -PassThru -NoNewWindow -RedirectStandardOutput "$PSScriptRoot\$file" }
function Ended($p, $ms, $file){ if(-not $p.WaitForExit($ms)){ Stop-Process -Id $p.Id -Force; 'it hung and was ended' }; (Get-Content "$PSScriptRoot\$file" -EA 0) -join ' ' }
function Hear($s, $label){ Ended (Listen $s $label 'now.txt') 15000 'now.txt' }

# What is there, and whether now is a good moment
if((whoami /groups) -match '\bS-1-5-2\s'){ 'STOP: the lock answers nobody who signed in over the network (SSH). Start it at the PC itself. Nothing was changed.'; exit 5 }
if((Get-Service SekishoGate -EA 0) -or (Test-Path HKLM:\SOFTWARE\Sekisho)){ 'STOP: the lock is here already. Nothing was changed.'; exit 2 }
$all = @(& $G list | ? { $_ -match '^(camera|microphone) (On|Off) (.+)$' } | % { [pscustomobject]@{ Kind = $matches[1]; Stands = $matches[2]; Id = $matches[3] } })
$ids = @($all | ? { $_.Stands -eq 'On' } | % { $_.Id }); $mics = @($all | ? { $_.Stands -eq 'On' -and $_.Kind -eq 'microphone' } | % { $_.Id }); $cams = @($ids | ? { $_ -notin $mics })
if(-not $ids -or (-not $mics -and -not $Rehearse)){ 'STOP: no camera or no microphone is on. Nothing was changed.'; exit 2 }
if(-not (AllOn $ids) -or @($ids | ? { Wants $_ })){ 'STOP: one of them is not all right, or Windows wants a restart first. Nothing was changed.'; exit 4 }
foreach($r in 'HKCU:','HKLM:'){ foreach($w in 'microphone','webcam'){ Get-ChildItem "$r\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\$w" -Recurse -EA 0 | % { $u = Get-ItemProperty $_.PSPath; if($u.LastUsedTimeStart -and $u.LastUsedTimeStop -eq 0){ "STOP: a program uses the $w now. Nothing was changed."; exit 3 } } } }
$sound = @('Audiosrv') + @((Get-Service Audiosrv).DependentServices | ? { $_.Status -eq 'Running' } | % { $_.Name })
function SoundRuns { -not @($sound | ? { (Get-Service $_).Status -ne 'Running' }) }
function Ends { (Get-PnpDevice -Class AudioEndpoint -PresentOnly -EA 0 | ? { $_.InstanceId -match '\{0\.0\.0\.' } | % { "$($_.FriendlyName) $($_.Status)" } | sort) -join ', ' }
$ends = Ends; "cameras $($cams.Count), microphones $($mics.Count), sound: $($sound -join ', '), speakers: $ends"

try {
  # The way back needs neither this script, nor the connection, nor the lock: Windows does it in 10 minutes, and at a start.
  $back = "sc.exe config SekishoGate start= disabled; Stop-Service SekishoGate -Force; $(($sound | % { "Start-Service $_" }) -join '; '); " + (($ids | % { "Enable-PnpDevice -InstanceId '$_' -Confirm:`$false" }) -join '; ')
  $when = (New-ScheduledTaskTrigger -Once -At (Get-Date).AddMinutes(10)), (New-ScheduledTaskTrigger -AtStartup)
  Register-ScheduledTask -TaskName $task -Trigger $when -User 'SYSTEM' -RunLevel Highest -Force -EA Stop -Action (New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -Command `"$back`"") -Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable) | Out-Null
  '-- 1 installed'
  $w = [Diagnostics.Stopwatch]::StartNew(); $s = Gate install; if($LASTEXITCODE){ throw "it did not install: $s" }
  Check "installed after $($w.ElapsedMilliseconds) ms, cameras and microphone off" (AllOff $ids)
  if($mics){ $s = Hear 1 'closed'; Check 'a program finds no microphone' ($s -match 'REFUSED after 0 pieces') $s }
  $s = Gate status; Check 'status says closed, none on' ($s -match "camera closed 0 $($cams.Count) 0 microphone closed 0 $($mics.Count) 0") $s
  '-- 2 microphone opened, cameras not'
  $s = Gate open microphone 5; Check 'it opens' ($s -match 'microphone open' -and (Until 5 { AllOn $mics })) $s; Check 'the cameras stay off' (AllOff $cams); Start-Sleep 3
  if($Rehearse -eq 'crash'){ throw 'made-up crash' }
  if($Rehearse -eq 'cut'){ 'cut off here'; [Environment]::Exit(9) }
  '-- 3 closed while a program listens'
  $a = Listen 12 'listening' 'first.txt'; Start-Sleep 5; $seen = & "$PSScriptRoot\silence.exe" listened; $running = -not $a.HasExited
  $w.Restart(); $s = Gate close; $took = $w.ElapsedMilliseconds; $off = AllOff $ids
  Check "closed after $took ms, all off" $off $s; "     it knew beforehand that somebody listened: $seen"
  Check 'status says closed, none on' ($s -match "camera closed 0 $($cams.Count) 0 microphone closed 0 $($mics.Count) 0") $s
  Check 'the sound runs again' (SoundRuns); $r = Ended $a 15000 'first.txt'; "     $r"
  if($mics){ Check 'the listener heard real sound and was cut off' ($running -and $r -match 'REFUSED after [1-9]\d* pieces' -and $r -match 'real sound: true') $r; $s = Hear 1 'after'; Check 'a new program finds no microphone' ($s -match 'REFUSED after 0 pieces') $s }
  Check 'the speakers are as before' ((Ends) -eq $ends) (Ends)
  "     Windows wants a restart: $([bool]@($ids | ? { Wants $_ }))"
} catch { $script:bad++; "FAULT: $_" } finally {
  '-- 4 taken away'
  if($Rehearse -ne 'stuck'){ if(Get-Service SekishoGate -EA 0){ "     $(Gate uninstall)" } }
  else { 'the made-up fault: it is not taken away. The task has to do it.'; Start-ScheduledTask $task; $null = Until 40 { AllOn $ids } }
  # Should that not have been enough: by hand, with Windows' own tools.
  if(-not (AllOn $ids) -and $Rehearse -ne 'stuck'){ sc.exe config SekishoGate start= disabled | Out-Null; Stop-Service SekishoGate -Force -EA 0; $ids | % { Enable-PnpDevice -InstanceId $_ -Confirm:$false -EA 0 } }
  $sound | % { Start-Service $_ -EA Continue }
  $good = (Until 8 { AllOn $ids }) -and (SoundRuns); Check 'cameras, microphone and sound are on, no mark left' $good (($ids | % { "$_ $(Problem $_) $(Flags $_)" }) -join '; ')
  if($good){ Unregister-ScheduledTask -TaskName $task -Confirm:$false -EA 0; Check 'the task is gone' (-not (Get-ScheduledTask -TaskName $task -EA 0)) } else { '     NOT BACK YET: Windows does it by itself within 10 minutes, and at a restart' }
  Check 'nothing of the lock is left' (-not (Get-Service SekishoGate -EA 0) -and -not (Test-Path HKLM:\SOFTWARE\Sekisho) -and -not (Test-Path "$env:ProgramFiles\Sekisho"))
  Check 'the speakers are as before' ((Ends) -eq $ends) (Ends); "     Windows wants a restart: $([bool]@($ids | ? { Wants $_ }))"
  if($mics){ Start-Sleep 2; $s = Hear 4 'on-again'; Check 'the microphone hears real sound' ($s -match 'OK, [1-9]' -and $s -match 'real sound: true') $s }
  "$script:bad bad"
}
