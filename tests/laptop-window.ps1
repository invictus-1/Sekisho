# The window with the finished lock on a REAL PC: the owner opens it, two small test programs use camera and microphone, the window has to name them, the owner closes it.
# Only after the owner's yes. Counts pictures and pieces of sound, keeps none, shows none, plays none. Everything is as before afterwards.
# Beside it: sekisho-gate.exe, sekisho.exe, probe.exe (tests/camera). Needs administrator rights. Plain letters only.
# -Rehearse normal|crash|stuck|cut is for the throwaway Windows, which has no microphone and no camera with pictures; there the script presses the buttons itself.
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
function Press($s){ $e = All | ? { $_.Current.Name -eq $s -and $_.Current.IsEnabled } | Select-Object -First 1; if($e){ $e.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke() } }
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
  # The way back needs neither this script, nor the connection, nor the lock: Windows does it in 12 minutes, and at a start.
  $back = "sc.exe config SekishoGate start= disabled; Stop-Service SekishoGate -Force; $(($sound | % { "Start-Service $_" }) -join '; '); " + (($ids | % { "Enable-PnpDevice -InstanceId '$_' -Confirm:`$false" }) -join '; ')
  $when = (New-ScheduledTaskTrigger -Once -At (Get-Date).AddMinutes(12)), (New-ScheduledTaskTrigger -AtStartup)
  Register-ScheduledTask -TaskName $task -Trigger $when -User 'SYSTEM' -RunLevel Highest -Force -EA Stop -Action (New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -Command `"$back`"") -Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable) | Out-Null
  '-- 1 the lock and the window'
  $s = Gate install; if($LASTEXITCODE){ throw "it did not install: $s" }; Check 'cameras and microphone are off' (AllOff $ids)
  # Through the desktop's own Explorer, so it gets no rights from this script. Only then Windows really asks.
  explorer.exe "$PSScriptRoot\sekisho.exe"; if(-not (Until 15 { (Win) -ne 0 })){ Note 'The window did not open by itself. Double-click sekisho.exe in the folder of this trial. You have 1 minute.'; if(-not (Until 60 { (Win) -ne 0 })){ throw 'the window did not open' } }
  Check 'the window says closed' (Until 10 { Says 'Both gates are closed' })
  if($Rehearse -eq 'crash'){ throw 'made-up crash' }
  if($Rehearse -eq 'cut'){ 'cut off here'; [Environment]::Exit(9) }
  '-- 2 opened by hand'
  Note "In the Sekisho window press the red Open beside 'Video call', and say Yes to Windows. You have 3 minutes."
  if($Rehearse){ Press 'Open, Video call' }
  if(-not (Until 180 { Start-Sleep 1; (Gate status) -match 'camera open \d+ .*microphone open' })){ throw 'nobody opened it' }
  Check 'both are on' (Until 6 { AllOn $ids }); Check 'the window says open' (Until 6 { Says 'Camera and microphone are open, *' })
  '-- 3 two test programs use them'
  Start-Sleep 2; Copy-Item $P "$PSScriptRoot\Camera test.exe" -Force; Copy-Item $P "$PSScriptRoot\Microphone test.exe" -Force
  $c = Run 'Camera test.exe' 'read 1 90 camera' 'camera.txt'; $m = Run 'Microphone test.exe' "mic 90 `"$Name`" microphone" 'microphone.txt'; $w = [Diagnostics.Stopwatch]::StartNew(); $at = @{}
  $null = Until 15 { foreach($n in 'Camera test', 'Microphone test'){ if(-not $at[$n] -and (Says "$n.exe, not on your list")){ $at[$n] = $w.ElapsedMilliseconds } }; $at.Count -eq 2 }
  if(-not $Rehearse){ foreach($n in 'Camera test', 'Microphone test'){ Check "the window names $n" ([bool]$at[$n]) ((All | % { $_.Current.Name }) -join ' | ') }; "     after $($at['Camera test']) and $($at['Microphone test']) ms" }
  Note "Both test programs should be in red in the window now. Press 'Close now' there. You have 1 minute."
  if($Rehearse){ Press 'Close now' }
  $by = Until 60 { Start-Sleep 1; (Gate status) -match 'camera closed .*microphone closed' }; if(-not $by){ '     nobody pressed it, so the script closes it'; $null = Gate close }
  Check 'all off' (Until 5 { AllOff $ids }); Check 'the sound runs again' (SoundRuns); Check 'the window says closed' (Until 6 { Says 'Both gates are closed' })
  $s = Ended $c 20000 'camera.txt'; "     $s"; $t = Ended $m 15000 'microphone.txt'; "     $t"
  if(-not $Rehearse){ Check 'the camera program saw pictures and was cut off' ($s -match 'REFUSED after [1-9]') $s; Check 'the microphone program heard real sound and was cut off' ($t -match 'REFUSED after [1-9]' -and $t -match 'real sound: true') $t; $s = Look 2 'after'; Check 'a new program finds no camera' ($s -match 'REFUSED after 0') $s; $s = Hear 1 'after'; Check 'and no microphone' ($s -match 'REFUSED after 0') $s }
  if(-not $Rehearse){ $null = Until 4 { (Get-Content "$mine\used.txt" -Raw -EA 0) -match '\tCamera test' }; $u = Get-Content "$mine\used.txt" -Raw -EA 0; Check 'both are written down as gone, before the window closes' ($u -match '\tc\tCamera test' -and $u -match '\tm\tMicrophone test') $u }
  '-- 4 a look around'
  Note 'Look around in the window if you like, for example at History. It is taken away in 90 seconds, or as soon as you close it.'
  $null = Until $(if($Rehearse){ 3 } else { 90 }) { (Win) -eq 0 }
} catch { $script:bad++; "FAULT: $_" } finally {
  '-- 5 taken away'
  foreach($x in $c, $m){ if($x -and -not $x.HasExited){ Stop-Process -Id $x.Id -Force -EA 0 } }
  if($Rehearse -ne 'stuck'){ if(Get-Service SekishoGate -EA 0){ "     $(Gate uninstall)" } }
  else { 'the made-up fault: it is not taken away. The task has to do it.'; Start-ScheduledTask $task; $null = Until 40 { AllOn $ids } }
  # Should that not have been enough: by hand, with Windows' own tools.
  if(-not (AllOn $ids) -and $Rehearse -ne 'stuck'){ sc.exe config SekishoGate start= disabled | Out-Null; Stop-Service SekishoGate -Force -EA 0; $ids | % { Enable-PnpDevice -InstanceId $_ -Confirm:$false -EA 0 } }
  $sound | % { Start-Service $_ -EA Continue }
  $good = (Until 8 { AllOn $ids }) -and (SoundRuns); Check 'cameras, microphone and sound are on, no mark left' $good (($ids | % { "$_ $(Problem $_) $(Flags $_)" }) -join '; ')
  if($good){ Unregister-ScheduledTask -TaskName $task -Confirm:$false -EA 0; Check 'the task is gone' (-not (Get-ScheduledTask -TaskName $task -EA 0)) } else { '     NOT BACK YET: Windows does it by itself within 10 minutes, and at a restart' }
  $h = Win; if($h -ne 0){ $n = 0; $null = [W]::GetWindowThreadProcessId($h, [ref]$n); $null = [W]::PostMessage($h, 0x10, [IntPtr]1, [IntPtr]0); if(-not (Until 8 { -not (Get-Process -Id $n -EA 0) })){ Stop-Process -Id $n -Force } }
  # What the window kept goes beside the result, nothing is deleted.
  if(Test-Path $mine){ Move-Item $mine "$PSScriptRoot\kept by the window $(Get-Date -Format HHmmss)" -EA Continue }; Check 'the window is gone, its two files too' ((Win) -eq 0 -and -not (Test-Path $mine))
  Check 'nothing of the lock is left' (-not (Get-Service SekishoGate -EA 0) -and -not (Test-Path HKLM:\SOFTWARE\Sekisho) -and -not (Test-Path "$env:ProgramFiles\Sekisho"))
  Check 'the speakers are as before' ((Ends) -eq $ends) (Ends); "     Windows wants a restart: $([bool]@($ids | ? { Wants $_ }))"
  if(-not $Rehearse){ Start-Sleep 2; $s = Look 3 'on-again'; Check 'the camera gives pictures' ($s -match 'OK, [1-9]') $s; $s = Hear 4 'on-again'; Check 'the microphone hears real sound' ($s -match 'OK, [1-9]' -and $s -match 'real sound: true') $s }
  "$script:bad bad"
}
