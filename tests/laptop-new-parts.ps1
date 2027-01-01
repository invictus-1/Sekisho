# The new parts on a REAL PC with the finished lock: sliders, burst, time-lapse, locked pictures. Only after the owner's yes.
# The owner sets a password for the trial, opens the camera, types the password once more and looks. The rest the script presses itself.
# The locked pictures end in the folder of this trial. Said here are only numbers, never what is on them, never the password or the recovery key.
# Beside it: sekisho-gate.exe, sekisho.exe, probe.exe (tests/camera). Needs administrator rights. Plain letters only.
# -Rehearse normal|crash|stuck|cut is for the throwaway Windows, as in laptop-camera-page.ps1.
param([Parameter(Mandatory)][string]$Name, [string]$Rehearse)
if($Rehearse -and $env:USERNAME -ne 'WDAGUtilityAccount'){ 'A rehearsal belongs in the throwaway Windows.'; exit 1 }
$G = "$PSScriptRoot\sekisho-gate.exe"; $P = "$PSScriptRoot\probe.exe"; $task = 'Sekisho trial - everything back on'; $script:bad = 0; $mine = "$env:LOCALAPPDATA\Sekisho"
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type 'using System; using System.Runtime.InteropServices; public static class W { [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t); [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l); [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint p); }'
function Check($what, $ok, $more = ''){ if($ok){ "ok   $what" } else { $script:bad++; "BAD  $what  $more" } }
function Until($s, [scriptblock]$is){ $w = [Diagnostics.Stopwatch]::StartNew(); while($w.Elapsed.TotalSeconds -lt $s){ if(& $is){ return $true }; Start-Sleep -Milliseconds 100 }; $false }
function Problem($id){ (Get-PnpDevice -InstanceId $id -EA 0).Problem }
function Flags($id){ [int](Get-ItemProperty "HKLM:\SYSTEM\CurrentControlSet\Enum\$id" -EA 0).ConfigFlags }
function Wants($id){ (Get-PnpDeviceProperty -InstanceId $id -KeyName DEVPKEY_Device_IsRebootRequired -EA 0).Data -eq $true }
function AllOff($list){ -not @($list | ? { (Problem $_) -ne 'CM_PROB_DISABLED' }) }
function AllOn($list){ -not @($list | ? { (Get-PnpDevice -InstanceId $_ -EA 0).Status -ne 'OK' -or ((Flags $_) -band 1) }) }
function Gate { (& $G @args 2>&1) -join ' ' }
function Ended($p, $ms, $file){ if(-not $p.WaitForExit($ms)){ Stop-Process -Id $p.Id -Force; 'it hung and was ended' }; (Get-Content "$PSScriptRoot\$file" -EA 0) -join ' ' }
function Win { [W]::FindWindow('SekishoWindow', 'Sekisho') }
function All { $h = Win; if($h -eq 0){ return @() }; @([Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition)) }
function Says($s){ [bool](All | ? { $_.Current.Name -like $s }) }
function Press($s){ $e = All | ? { $_.Current.Name -eq $s -and $_.Current.IsEnabled } | Select-Object -First 1; if($e){ foreach($p in [Windows.Automation.InvokePattern]::Pattern, [Windows.Automation.SelectionItemPattern]::Pattern){ $o = $null; if($e.TryGetCurrentPattern($p, [ref]$o)){ if($o.Invoke){ $o.Invoke() } else { $o.Select() }; return } } } }
# Never with the recovery key in it: this goes into a file.
function Names { (All | % { $_.Current.Name } | ? { $_ -cnotmatch '^[0-9A-Z]{4}(-[0-9A-Z]{4}){5}$' }) -join ' | ' }
function Slider($s){ All | ? { $_.Current.Name -eq $s -and $_.Current.ControlType -eq [Windows.Automation.ControlType]::Slider } | Select-Object -First 1 }
function Part($s){ $e = Slider $s; if($e){ [math]::Round($e.GetCurrentPattern([Windows.Automation.RangeValuePattern]::Pattern).Current.Value, 1) } else { -1 } }
function Self($s){ $e = All | ? { $_.Current.Name -eq "$s by itself" } | Select-Object -First 1; if($e){ [int]$e.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Current.ToggleState } else { -1 } }
function Fill($s, $t){ $e = All | ? { $_.Current.Name -like $s -and $_.Current.ControlType -eq [Windows.Automation.ControlType]::Edit } | Select-Object -First 1; if($e){ $e.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).SetValue($t) } }
function Sealed { @(Get-ChildItem "$place\Locked" -Filter '*.sekisho' -EA 0 | ? Name -notlike 'unfinished*' | sort CreationTime) }
function Plain { @(Get-ChildItem $place -Recurse -File -EA 0 | ? { $_.LastWriteTime -gt $began -and $_.Extension -ne '.sekisho' -and $_.Name -ne 'key.txt' }) }
function MB($f){ [math]::Round((($f | Measure-Object Length -Sum).Sum) / 1MB, 2) }
function Lit { Says 'Live picture' }
# The same place the window takes: never one that OneDrive carries away.
$pics = [Environment]::GetFolderPath('MyPictures'); $place = if($pics -match '(?i)\\onedrive'){ "$env:USERPROFILE\Sekisho" } else { "$pics\Sekisho" }; $began = Get-Date
function Run($exe, $line, $file){ Start-Process "$PSScriptRoot\$exe" $line -PassThru -NoNewWindow -RedirectStandardOutput "$PSScriptRoot\$file" }
function Hear($s, $label){ Ended (Run 'probe.exe' "mic $s `"$Name`" $label" 'now.txt') 15000 'now.txt' }
function Look($s, $label){ Ended (Run 'probe.exe' "read 1 $s $label" 'now.txt') 25000 'now.txt' }
function Note($s){ ''; ">>> $s"; '' }

# What is there, and whether now is a good moment
if((whoami /groups) -match '\bS-1-5-2\s'){ 'STOP: the lock answers nobody who signed in over the network (SSH). Start it at the PC itself. Nothing was changed.'; exit 5 }
if((Get-Service SekishoGate -EA 0) -or (Test-Path HKLM:\SOFTWARE\Sekisho)){ 'STOP: the lock is here already. Nothing was changed.'; exit 2 }
$all = @(& $G list | ? { $_ -match '^(camera|microphone) (On|Off) (.+)$' } | % { [pscustomobject]@{ Kind = $matches[1]; Stands = $matches[2]; Id = $matches[3] } })
$ids = @($all | ? { $_.Stands -eq 'On' } | % { $_.Id }); $mics = @($all | ? { $_.Stands -eq 'On' -and $_.Kind -eq 'microphone' } | % { $_.Id }); $cams = @($ids | ? { $_ -notin $mics })
if(-not $ids -or (-not $mics -and -not $Rehearse)){ 'STOP: no camera or no microphone is on. Nothing was changed.'; exit 2 }
if(-not (AllOn $ids) -or @($ids | ? { Wants $_ })){ 'STOP: one of them is not all right, or Windows wants a restart first. Nothing was changed.'; exit 4 }
if((Test-Path $mine) -or (Win) -ne 0){ 'STOP: the window was here before. Nothing was changed.'; exit 2 }
if(Test-Path "$place\Locked"){ 'STOP: there are locked pictures already. Nothing was changed.'; exit 2 }
# By the sound sessions and the camera's own reports: the list in the registry says nothing any more on newer Windows.
if(-not $Rehearse){
  $s = Ended (Run 'probe.exe' "who 1 `"$Name`"" 'now.txt') 8000 'now.txt'; if($s -notmatch 'recording now: \[\]'){ "STOP: a program uses the microphone now, or nobody knows: $s. Nothing was changed."; exit 3 }
  $s = Ended (Run 'probe.exe' 'watch 2' 'now.txt') 9000 'now.txt'; if($s -notmatch 'watching' -or $s -match 'streams=true'){ "STOP: a program uses the camera now, or nobody knows: $s. Nothing was changed."; exit 3 }
}
$sound = @('Audiosrv') + @((Get-Service Audiosrv).DependentServices | ? { $_.Status -eq 'Running' } | % { $_.Name })
function SoundRuns { -not @($sound | ? { (Get-Service $_).Status -ne 'Running' }) }
function Ends { (Get-PnpDevice -Class AudioEndpoint -PresentOnly -EA 0 | ? { $_.InstanceId -match '\{0\.0\.0\.' } | % { "$($_.FriendlyName) $($_.Status)" } | sort) -join ', ' }
$ends = Ends; "cameras $($cams.Count), microphones $($mics.Count), sound: $($sound -join ', '), speakers: $ends"

try {
  '-- 1 the password, before anything is changed'
  # Through the desktop's own Explorer, so it gets no rights from this script. Only then Windows really asks.
  explorer.exe "$PSScriptRoot\sekisho.exe"; if(-not (Until 15 { (Win) -ne 0 })){ Note 'The window did not open by itself. Double-click sekisho.exe in the folder of this trial. You have 1 minute.'; if(-not (Until 60 { (Win) -ne 0 })){ throw 'the window did not open' } }
  $null = Until 8 { Says 'Pictures' }; Press 'Pictures'; Check 'the page for the password is there' (Until 6 { Says 'Lock your pictures' }) (Names)
  Note 'In the Sekisho window choose a password just for this trial, NOT one you use anywhere. Then type the recovery key that it shows. Keep the password in mind, you need it once more. You have 5 minutes.'
  if($Rehearse){ Fill 'Password*' 'made up for the trial'; Fill 'The same again' 'made up for the trial'; Press 'Go on'; $null = Until 20 { Says 'Your recovery key' }; $k = All | % { $_.Current.Name } | ? { $_ -cmatch '^[0-9A-Z]{4}(-[0-9A-Z]{4}){5}$' } | Select-Object -First 1; Fill 'Type it here*' $k; $k = ''; Press 'Lock from now on' }
  if(-not (Until 300 { Says 'Change password' })){ throw 'no password was set' }
  Check 'the key file lies there twice' ((Test-Path "$place\Locked\key.txt") -and (Test-Path "$mine\key.txt"))
  # The way back needs neither this script, nor the connection, nor the lock: Windows does it in 18 minutes, and at a start.
  $back = "sc.exe config SekishoGate start= disabled; Stop-Service SekishoGate -Force; $(($sound | % { "Start-Service $_" }) -join '; '); " + (($ids | % { "Enable-PnpDevice -InstanceId '$_' -Confirm:`$false" }) -join '; ')
  $when = (New-ScheduledTaskTrigger -Once -At (Get-Date).AddMinutes(18)), (New-ScheduledTaskTrigger -AtStartup)
  Register-ScheduledTask -TaskName $task -Trigger $when -User 'SYSTEM' -RunLevel Highest -Force -EA Stop -Action (New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -Command `"$back`"") -Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable) | Out-Null
  '-- 2 the lock'
  $s = Gate install; if($LASTEXITCODE){ throw "it did not install: $s" }; Check 'cameras and microphone are off' (AllOff $ids)
  Check 'the window says closed' (Until 10 { Says 'Both gates are closed' })
  if($Rehearse -eq 'crash'){ throw 'made-up crash' }
  if($Rehearse -eq 'cut'){ 'cut off here'; [Environment]::Exit(9) }
  '-- 3 opened by hand'
  Press 'Camera'; $null = Until 5 { Says 'Video' }; Press 'Video'; $null = Until 5 { Says 'Open camera and microphone' }
  Note "In the Sekisho window press the red 'Open camera and microphone', and say Yes to Windows. After that the script presses the buttons by itself. You have 3 minutes."
  if($Rehearse){ Press 'Open camera and microphone' }
  if(-not (Until 180 { Start-Sleep -Milliseconds 300; (Gate status) -match 'camera open \d+ .*microphone open' })){ throw 'nobody opened both' }
  if(-not (Until 25 { Lit })){ throw "no picture: $(Names)" }; "     $((All | ? { $_.Current.Name -like 'Size, *' } | % { $_.Current.Name }) -join '')"

  '-- 4 the sliders'
  Note 'The script moves each slider down and up now. Watch whether your picture changes with it. About half a minute, nothing to press.'
  Press 'Photo'; $null = Until 4 { Says 'Take a photo' }; $there = @('Light', 'Shutter', 'Focus', 'White balance', 'Zoom' | ? { Slider $_ }); "     this camera offers: $($there -join ', ')"; Check 'there is something to move' ($there.Count -ge 1) (Names)
  $was = @{}; foreach($n in $there){ $was[$n] = @((Part $n), (Self $n)) }
  foreach($n in $there){ "     $n"; foreach($to in 15, 85){ (Slider $n).GetCurrentPattern([Windows.Automation.RangeValuePattern]::Pattern).SetValue($to); Check "$n goes to $to" (Until 4 { [math]::Abs((Part $n) - $to) -le 18 }) (Part $n); Start-Sleep -Milliseconds 1500 }; $self = "$n by itself"; if($was[$n][1] -eq 1){ $e = All | ? { $_.Current.Name -eq $self } | Select-Object -First 1; $e.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Toggle() } else { (Slider $n).GetCurrentPattern([Windows.Automation.RangeValuePattern]::Pattern).SetValue($was[$n][0]) }; Start-Sleep -Milliseconds 700 }
  # One is left moved on purpose: switching off has to give the camera back as it was.
  $n = $there[0]; (Slider $n).GetCurrentPattern([Windows.Automation.RangeValuePattern]::Pattern).SetValue(85); Start-Sleep 1; Press 'Turn off the camera'; $null = Until 8 { -not (Lit) }; Start-Sleep 1; Press 'Turn on'; Check 'off and on again' (Until 20 { Lit }) (Names); Start-Sleep 1
  foreach($n in $there){ $now = @((Part $n), (Self $n)); Check "$n is as it was found" ($now[1] -eq $was[$n][1] -and ($was[$n][1] -eq 1 -or [math]::Abs($now[0] - $was[$n][0]) -lt 3)) "was $($was[$n] -join '/'), is $($now -join '/')" }

  '-- 5 photo, burst, time-lapse, video: all locked'
  Note 'The script takes a photo, a burst, a time-lapse of 12 seconds and a video of 8 seconds now. Move a little, and when it says VIDEO, clap once and say a few words.'
  $w = [Diagnostics.Stopwatch]::StartNew(); Press 'Take a photo'; Check 'a photo' (Until 10 { (Sealed).Count -eq 1 }) (Names); "     $(MB (Sealed)) MB, $($w.ElapsedMilliseconds) ms"
  Press 'Burst'; $null = Until 4 { Says 'Take a burst' }; $w.Restart(); Press 'Take a burst'; Check 'a burst of ten' (Until 25 { (Sealed).Count -eq 11 }) "$((Sealed).Count) $(Names)"; "     $(MB (Sealed | Select-Object -Skip 1)) MB, $($w.ElapsedMilliseconds) ms"
  Press 'Time-lapse'; $null = Until 4 { Says 'One picture every, 2 seconds' }; Press 'One picture every, 2 seconds'; $null = Until 4 { Says '1 second' }; Press '1 second'; $null = Until 4 { Says 'Start the time-lapse' }; Press 'Start the time-lapse'; Check 'the time-lapse runs' (Until 10 { Says 'Recording a time-lapse' }) (Names); Start-Sleep 12; Press 'Stop the time-lapse'; Check 'the time-lapse is kept' (Until 15 { (Sealed).Count -eq 12 }) (Names)
  Press 'Video'; $null = Until 4 { Says 'Record' }; $w.Restart(); Press 'Record'; Check 'a video begins' (Until 12 { Says 'Recording*' }) (Names); "     after $($w.ElapsedMilliseconds) ms"; Note 'VIDEO: clap once, and say a few words.'; Start-Sleep 8; Press 'Stop recording'; Check 'the video is kept' (Until 15 { (Sealed).Count -eq 13 }) (Names); "     $(MB (Sealed)[-1]) MB"
  $t = [Text.Encoding]::GetEncoding(28591); $read = @(Sealed | ? { $s = $t.GetString([IO.File]::ReadAllBytes($_.FullName)); -not $s.StartsWith('SEKISHO') -or $s -match 'ftyp(mp4|iso)|JFIF\x00|burst \d|\.jpg\x00' }); Check 'nothing readable is on the drive' ($read.Count -eq 0 -and (Plain).Count -eq 0) "$($read.Count) $((Plain).Count)"

  '-- 6 the gate closes in the middle of a locked video'
  Press 'Record'; if(Until 12 { Says 'Recording*' }){ Start-Sleep 5; $w.Restart(); $null = Gate close; "     closing took $($w.ElapsedMilliseconds) ms"; Check 'all off' (Until 5 { AllOff $ids }); Check 'the cut video is kept' (Until 15 { (Sealed).Count -eq 14 }) (Names); Check 'the sound runs again' (Until 5 { SoundRuns }) } else { Check 'the second video was begun' $false (Names) }
  Check 'nothing unfinished is left' (-not (Get-ChildItem $place -Recurse -Filter 'unfinished*' -EA 0))

  '-- 7 the lock goes, then you look'
  "     $(Gate uninstall)"; Check 'cameras, microphone and sound are on again' ((Until 8 { AllOn $ids }) -and (SoundRuns))
  Press 'Pictures'; $null = Until 5 { (Says 'Lock now') -or (Says 'Password or recovery key') }; Press 'Lock now'; Check 'locked, it shows none of them' ((Until 5 { Says 'Password or recovery key' }) -and -not (Says 'Video, *')) (Names)
  Note 'Camera and microphone are as before again. Type your password in the Sekisho window and press Enter. You have 3 minutes.'
  if($Rehearse){ Fill 'Password or*' 'made up for the trial'; Press 'Open' }
  if(Until 180 { Says 'Lock now' }){
    $kinds = { @('Photo, *', 'Burst of 10, *', 'Video, *' | % { $l = $_; @(All | ? { $_.Current.Name -like $l }).Count }) -join ' ' }; Check 'all are there: one photo, one burst, three videos' (Until 10 { (& $kinds) -eq '1 1 3' }) (& $kinds)
    # The newest is the cut one, the whole video comes after it.
    foreach($one in 'the cut video', 'the whole video'){ if($one -eq 'the cut video'){ $e = All | ? { $_.Current.Name -like 'Video, *' } | Select-Object -First 1; $e.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke() } else { Press 'Next' }; $can = Until 12 { [bool](All | ? { $_.Current.Name -eq 'Play' -and $_.Current.IsEnabled }) }; Check "$one can be played" $can (Names); "     $((All | ? { $_.Current.Name -match '^\d+:\d\d of \d+:\d\d$' } | % { $_.Current.Name }) -join '')"; if($can){ Press 'Play'; $at = Part 'Where it is'; Check "$one plays" (Until 6 { (Part 'Where it is') -gt $at + 8 }) (Part 'Where it is'); $null = Until 20 { Says 'Play' } } }
    if(-not $Rehearse){ Note 'Look at them as long as you like, up to 4 minutes: photo, burst, time-lapse, both videos. Were picture and sound right? Then come back to this black window and press Enter.'; while([Console]::KeyAvailable){ $null = [Console]::ReadKey($true) }; $null = Until 240 { [Console]::KeyAvailable } }
  } else { Check 'the password was typed again' $false (Names) }
} catch { $script:bad++; "FAULT: $_" } finally {
  '-- 8 taken away'
  if($Rehearse -ne 'stuck'){ if(Get-Service SekishoGate -EA 0){ "     $(Gate uninstall)" } }
  else { 'the made-up fault: it is not taken away. The task has to do it.'; $null = Gate install; $null = Until 5 { AllOff $ids }; Start-ScheduledTask $task; $null = Until 40 { AllOn $ids } }
  # Should that not have been enough: by hand, with Windows' own tools.
  if(-not (AllOn $ids) -and $Rehearse -ne 'stuck'){ sc.exe config SekishoGate start= disabled | Out-Null; Stop-Service SekishoGate -Force -EA 0; $ids | % { Enable-PnpDevice -InstanceId $_ -Confirm:$false -EA 0 } }
  $sound | % { Start-Service $_ -EA Continue }
  $good = (Until 8 { AllOn $ids }) -and (SoundRuns); Check 'cameras, microphone and sound are on, no mark left' $good (($ids | % { "$_ $(Problem $_) $(Flags $_)" }) -join '; ')
  if($good){ if(Get-ScheduledTask -TaskName $task -EA 0){ Unregister-ScheduledTask -TaskName $task -Confirm:$false -EA 0 }; Check 'the task is gone' (-not (Get-ScheduledTask -TaskName $task -EA 0)) } else { '     NOT BACK YET: Windows does it by itself within 18 minutes, and at a restart' }
  $h = Win; if($h -ne 0){ $n = 0; $null = [W]::GetWindowThreadProcessId($h, [ref]$n); $null = [W]::PostMessage($h, 0x10, [IntPtr]1, [IntPtr]0); if(-not (Until 8 { -not (Get-Process -Id $n -EA 0) })){ Stop-Process -Id $n -Force } }
  # What the window kept goes beside the result, nothing is deleted.
  if(Test-Path $mine){ Move-Item $mine "$PSScriptRoot\kept by the window $(Get-Date -Format HHmmss)" -EA Continue }; Check 'the window is gone, its two files too' ((Win) -eq 0 -and -not (Test-Path $mine))
  # The locked pictures go there too: the real Sekisho begins with a password of its own one day, not with the one of the trial.
  if(Test-Path "$place\Locked"){ Move-Item "$place\Locked" "$PSScriptRoot\locked pictures of the trial $(Get-Date -Format HHmmss)" -EA Continue }; if((Test-Path $place) -and -not (Get-ChildItem $place -Force)){ [IO.Directory]::Delete($place) }; Check 'the locked pictures are in the folder of this trial' (-not (Test-Path "$place\Locked"))
  Check 'nothing of the lock is left' (-not (Get-Service SekishoGate -EA 0) -and -not (Test-Path HKLM:\SOFTWARE\Sekisho) -and -not (Test-Path "$env:ProgramFiles\Sekisho"))
  Check 'the speakers are as before' ((Ends) -eq $ends) (Ends); "     Windows wants a restart: $([bool]@($ids | ? { Wants $_ }))"
  if(-not $Rehearse){ Start-Sleep 2; $s = Look 3 'on-again'; Check 'the camera gives pictures' ($s -match 'OK, [1-9]') $s; $s = Hear 4 'on-again'; Check 'the microphone hears real sound' ($s -match 'OK, [1-9]' -and $s -match 'real sound: true') $s }
  "$script:bad bad"
}
