# The camera page with the finished lock on a REAL PC: the owner opens it, records a short video, takes a photo, and the gate closes in the middle of a second video.
# Only after the owner's yes. The two videos and the photo stay in the owner's own pictures folder. Of them only numbers are said here (size, length), never what is on them.
# Beside it: sekisho-gate.exe, sekisho.exe, probe.exe (tests/camera). Needs administrator rights. Plain letters only.
# -Rehearse normal|crash|stuck|cut is for the throwaway Windows (there sekisho.exe is the version with the made-up camera, and there is no microphone); the script presses the buttons itself.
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
function Lit { Says 'Live picture' }
# The same place the window takes: never one that OneDrive carries away.
$pics = [Environment]::GetFolderPath('MyPictures'); $place = if($pics -match '(?i)\\onedrive'){ "$env:USERPROFILE\Sekisho" } else { "$pics\Sekisho" }; $began = Get-Date
function New-Files($like){ @(Get-ChildItem $place -File -EA 0 | ? { $_.LastWriteTime -gt $began -and $_.Name -notlike 'unfinished*' -and $_.Name -match $like } | sort CreationTime) }
# Numbers only, from Windows' own properties of the file.
function Numbers($f){ $x = (New-Object -ComObject Shell.Application).Namespace($place).ParseName($f.Name); $g = { param($n) $x.ExtendedProperty($n) }; [pscustomobject]@{ W = [int](& $g 'System.Video.FrameWidth') + [int](& $g 'System.Image.HorizontalSize'); H = [int](& $g 'System.Video.FrameHeight') + [int](& $g 'System.Image.VerticalSize'); Seconds = [math]::Round([double](& $g 'System.Media.Duration') / 1e7, 1); Fps = [math]::Round([double](& $g 'System.Video.FrameRate') / 1000, 1); Sound = [int](& $g 'System.Audio.SampleRate'); MB = [math]::Round(([IO.FileInfo]$f.FullName).Length / 1MB, 2); More = "$(& $g 'System.Photo.CameraModel')$(& $g 'System.Photo.CameraManufacturer')$(& $g 'System.GPS.LatitudeDecimal')$(& $g 'System.ApplicationName')" } }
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
if(Test-Path $mine){ 'STOP: the window was here before. Nothing was changed.'; exit 2 }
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
  # The way back needs neither this script, nor the connection, nor the lock: Windows does it in 18 minutes, and at a start.
  $back = "sc.exe config SekishoGate start= disabled; Stop-Service SekishoGate -Force; $(($sound | % { "Start-Service $_" }) -join '; '); " + (($ids | % { "Enable-PnpDevice -InstanceId '$_' -Confirm:`$false" }) -join '; ')
  $when = (New-ScheduledTaskTrigger -Once -At (Get-Date).AddMinutes(18)), (New-ScheduledTaskTrigger -AtStartup)
  Register-ScheduledTask -TaskName $task -Trigger $when -User 'SYSTEM' -RunLevel Highest -Force -EA Stop -Action (New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -Command `"$back`"") -Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable) | Out-Null
  '-- 1 the lock and the window'
  $s = Gate install; if($LASTEXITCODE){ throw "it did not install: $s" }; Check 'cameras and microphone are off' (AllOff $ids)
  # Through the desktop's own Explorer, so it gets no rights from this script. Only then Windows really asks.
  explorer.exe "$PSScriptRoot\sekisho.exe"; if(-not (Until 15 { (Win) -ne 0 })){ Note 'The window did not open by itself. Double-click sekisho.exe in the folder of this trial. You have 1 minute.'; if(-not (Until 60 { (Win) -ne 0 })){ throw 'the window did not open' } }
  Check 'the window says closed' (Until 10 { Says 'Both gates are closed' })
  if($Rehearse -eq 'crash'){ throw 'made-up crash' }
  if($Rehearse -eq 'cut'){ 'cut off here'; [Environment]::Exit(9) }
  '-- 2 opened by hand, on the camera page'
  Check 'the camera page is dark' ((Until 6 { Says 'The camera is off' }) -and -not (Lit))
  Note "In the Sekisho window press 'Video' beside the round button, then the red 'Open camera and microphone', and say Yes to Windows. You have 3 minutes."
  if($Rehearse){ Press 'Video'; $null = Until 5 { Says 'Open camera and microphone' }; Press 'Open camera and microphone' }
  if(-not (Until 180 { Start-Sleep -Milliseconds 300; (Gate status) -match 'camera open \d+ .*microphone open' })){ throw 'nobody opened both' }
  $w = [Diagnostics.Stopwatch]::StartNew(); $lit = Until 25 { Lit }; Check 'the picture comes' $lit ((All | % { $_.Current.Name }) -join ' | '); "     $($w.ElapsedMilliseconds) ms after the opening"; if(-not $lit){ throw 'no picture' }
  Check 'nobody else is said to use it' (Until 3 { (Says '*Nobody else uses it*') -or (Says 'Only you use the camera*') }) ((All | % { $_.Current.Name }) -join ' | ')
  "     $((All | ? { $_.Current.Name -like 'Size, *' } | % { $_.Current.Name }) -join '')"
  $n = 0; $null = [W]::GetWindowThreadProcessId((Win), [ref]$n); $q = Get-Process -Id $n; $x = $q.TotalProcessorTime.TotalMilliseconds; Start-Sleep 6; $q.Refresh(); "     $([int](($q.TotalProcessorTime.TotalMilliseconds - $x) / 6)) ms of processor a second with the picture on, $([int]($q.PrivateMemorySize64 / 1MB)) MB"

  '-- 3 a video and a photo'
  Note "Your picture should be there now. Press the round red button, clap your hands once where the camera sees it, say a few words, and press the button again after about 10 seconds. You have 2 minutes."
  if($Rehearse){ Press 'Record'; $null = Until 8 { Says 'Recording*' }; Start-Sleep 5; Press 'Stop recording' }
  if(Until 120 { (New-Files 'mp4$').Count -ge 1 }){ $v = Numbers (New-Files 'mp4$')[0]; "     video: $($v.W) x $($v.H), $($v.Seconds) s, $($v.Fps) pictures a second, sound $($v.Sound), $($v.MB) MB"; Check 'the video is whole' ($v.W -gt 0 -and $v.Seconds -gt 1); if(-not $Rehearse){ Check 'with sound' ($v.Sound -eq 48000) } } else { Check 'a video was made' $false ((All | % { $_.Current.Name }) -join ' | ') }
  Note "Now press 'Photo' beside the round button, and then the round button, once. You have 1 minute."
  if($Rehearse){ Press 'Photo'; $null = Until 4 { Says 'Take a photo' }; Press 'Take a photo' }
  if(Until 60 { (New-Files '(jpg|png)$').Count -ge 1 }){ $v = Numbers (New-Files '(jpg|png)$')[0]; "     photo: $($v.W) x $($v.H), $($v.MB) MB"; Check 'the photo is whole' ($v.W -gt 0); Check 'it says nothing about camera, place or program' (-not $v.More) $v.More } else { Check 'a photo was taken' $false ((All | % { $_.Current.Name }) -join ' | ') }

  '-- 4 the gate closes in the middle of a video'
  Note "Last one: press 'Video', then the round button, and leave it running. The script closes the gate about 8 seconds later. You have 1 minute."
  if($Rehearse){ Press 'Video'; $null = Until 4 { Says 'Record' }; Press 'Record' }
  if(Until 60 { Says 'Recording*' }){
    $had = (New-Files 'mp4$').Count
    # A second program beside it, which only counts pictures: the window has to name it, and it is cut off as well.
    if(-not $Rehearse){ Copy-Item $P "$PSScriptRoot\Camera test.exe" -Force; $c = Run 'Camera test.exe' 'read 1 60 camera' 'camera.txt'; Check 'the window names a second program' (Until 7 { Says '*Camera test.exe uses it too' }) ((All | % { $_.Current.Name }) -join ' | '); Start-Sleep 3 } else { Start-Sleep 5 }
    $w = [Diagnostics.Stopwatch]::StartNew(); $null = Gate close; "     closing took $($w.ElapsedMilliseconds) ms"; Check 'all off' (Until 5 { AllOff $ids }); Check 'the window is dark and says closed' (Until 8 { -not (Lit) -and (Says 'The camera is off') }) ((All | % { $_.Current.Name }) -join ' | ')
    if(Until 15 { (New-Files 'mp4$').Count -gt $had }){ $v = Numbers (New-Files 'mp4$')[-1]; "     cut video: $($v.W) x $($v.H), $($v.Seconds) s, sound $($v.Sound), $($v.MB) MB"; Check 'what there was of it is kept and whole' ($v.W -gt 0 -and $v.Seconds -gt 1) } else { Check 'the cut video is kept' $false ((Get-ChildItem $place -EA 0 | % { $_.Name }) -join ', ') }
    if(-not $Rehearse){ $s = Ended $c 20000 'camera.txt'; "     $s"; Check 'the second program saw pictures and was cut off' ($s -match 'REFUSED after [1-9]') $s; $null = Until 4 { (Get-Content "$mine\used.txt" -Raw -EA 0) -match '\tCamera test' }; Check 'it is written down as gone at once' ((Get-Content "$mine\used.txt" -Raw -EA 0) -match '\tc\tCamera test') }
    Check 'the sound runs again' (SoundRuns)
  } else { Check 'the second video was begun' $false ((All | % { $_.Current.Name }) -join ' | ') }
  Check 'nothing unfinished is left' (-not (Get-ChildItem $place -Filter 'unfinished*' -EA 0))
  Note "That was all. Your two videos and the photo are in $($place.Replace($env:USERPROFILE, 'your user folder')). They are yours: look at them, keep them or throw them away."
} catch { $script:bad++; "FAULT: $_" } finally {
  '-- 5 taken away'
  foreach($x in @($c)){ if($x -and -not $x.HasExited){ Stop-Process -Id $x.Id -Force -EA 0 } }
  if($Rehearse -ne 'stuck'){ if(Get-Service SekishoGate -EA 0){ "     $(Gate uninstall)" } }
  else { 'the made-up fault: it is not taken away. The task has to do it.'; Start-ScheduledTask $task; $null = Until 40 { AllOn $ids } }
  # Should that not have been enough: by hand, with Windows' own tools.
  if(-not (AllOn $ids) -and $Rehearse -ne 'stuck'){ sc.exe config SekishoGate start= disabled | Out-Null; Stop-Service SekishoGate -Force -EA 0; $ids | % { Enable-PnpDevice -InstanceId $_ -Confirm:$false -EA 0 } }
  $sound | % { Start-Service $_ -EA Continue }
  $good = (Until 8 { AllOn $ids }) -and (SoundRuns); Check 'cameras, microphone and sound are on, no mark left' $good (($ids | % { "$_ $(Problem $_) $(Flags $_)" }) -join '; ')
  if($good){ Unregister-ScheduledTask -TaskName $task -Confirm:$false -EA 0; Check 'the task is gone' (-not (Get-ScheduledTask -TaskName $task -EA 0)) } else { '     NOT BACK YET: Windows does it by itself within 18 minutes, and at a restart' }
  $h = Win; if($h -ne 0){ $n = 0; $null = [W]::GetWindowThreadProcessId($h, [ref]$n); $null = [W]::PostMessage($h, 0x10, [IntPtr]1, [IntPtr]0); if(-not (Until 8 { -not (Get-Process -Id $n -EA 0) })){ Stop-Process -Id $n -Force } }
  # What the window kept goes beside the result, nothing is deleted.
  if(Test-Path $mine){ Move-Item $mine "$PSScriptRoot\kept by the window $(Get-Date -Format HHmmss)" -EA Continue }; Check 'the window is gone, its two files too' ((Win) -eq 0 -and -not (Test-Path $mine))
  Check 'nothing of the lock is left' (-not (Get-Service SekishoGate -EA 0) -and -not (Test-Path HKLM:\SOFTWARE\Sekisho) -and -not (Test-Path "$env:ProgramFiles\Sekisho"))
  Check 'the speakers are as before' ((Ends) -eq $ends) (Ends); "     Windows wants a restart: $([bool]@($ids | ? { Wants $_ }))"
  if(-not $Rehearse){ Start-Sleep 2; $s = Look 3 'on-again'; Check 'the camera gives pictures' ($s -match 'OK, [1-9]') $s; $s = Hear 4 'on-again'; Check 'the microphone hears real sound' ($s -match 'OK, [1-9]' -and $s -match 'real sound: true') $s }
  "$script:bad bad"
}
