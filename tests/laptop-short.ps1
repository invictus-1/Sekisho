# A short trial on a REAL PC after laptop-new-parts.ps1: how fast a recording begins and whether it is right, selecting many, folders. Only after the owner's yes.
# No lock, no administrator rights, nothing is installed. The owner types the password of the last trial, turns the camera on, and looks. The script records two short videos.
# The locked pictures of that trial are put where Sekisho looks for them, and go back with the new ones when the window is closed. Said here are only numbers.
# -Rehearse is for the throwaway Windows. Plain letters only.
param([switch]$Rehearse)
if($Rehearse -and $env:USERNAME -ne 'WDAGUtilityAccount'){ 'A rehearsal belongs in the throwaway Windows.'; exit 1 }
$script:bad = 0; $mine = "$env:LOCALAPPDATA\Sekisho"; $pics = [Environment]::GetFolderPath('MyPictures'); $place = if($pics -match '(?i)\\onedrive'){ "$env:USERPROFILE\Sekisho" } else { "$pics\Sekisho" }
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type 'using System; using System.Runtime.InteropServices; public static class W { [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t); [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l); }'
function Check($what, $ok, $more = ''){ if($ok){ "ok   $what" } else { $script:bad++; "BAD  $what  $more" } }
function Until($s, [scriptblock]$is){ $w = [Diagnostics.Stopwatch]::StartNew(); while($w.Elapsed.TotalSeconds -lt $s -and -not ($p -and $p.HasExited)){ if(& $is){ return $true }; Start-Sleep -Milliseconds 50 }; $false }
function All { $h = [W]::FindWindow('SekishoWindow', 'Sekisho'); if($h -eq 0){ return @() }; @([Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition)) }
function Says($s){ [bool](All | ? { $_.Current.Name -like $s }) }
function Press($s){ $e = All | ? { $_.Current.Name -eq $s -and $_.Current.IsEnabled } | Select-Object -First 1; if($e){ foreach($k in [Windows.Automation.InvokePattern]::Pattern, [Windows.Automation.SelectionItemPattern]::Pattern){ $o = $null; if($e.TryGetCurrentPattern($k, [ref]$o)){ if($o.Invoke){ $o.Invoke() } else { $o.Select() }; return } } } }
function Fill($s, $t){ $e = All | ? { $_.Current.Name -like $s -and $_.Current.ControlType -eq [Windows.Automation.ControlType]::Edit } | Select-Object -First 1; if($e){ $e.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).SetValue($t) } }
function Sealed { @(Get-ChildItem "$place\Locked" -Filter '*.sekisho' -EA 0 | ? Name -notlike 'unfinished*') }
function Note($s){ ''; ">>> $s"; '' }

# The black window was closed last time before it could put them back: that comes first.
$out = "$PSScriptRoot\they are out.txt"
if((Test-Path $out) -and -not (Get-Process sekisho -EA 0)){ $to = (Get-Content $out -TotalCount 1); if((Test-Path "$place\Locked") -and -not (Test-Path $to)){ Move-Item "$place\Locked" $to -EA Stop; if(Test-Path $mine){ Move-Item $mine "$PSScriptRoot\kept by the window $(Get-Date -Format HHmmss)" }; 'The pictures of the time before are back in this folder.' }; Move-Item $out "$PSScriptRoot\they were out $(Get-Date -Format HHmmss).txt" }
$from = Get-ChildItem $PSScriptRoot -Directory -Filter 'locked pictures of the trial*' | sort LastWriteTime | Select-Object -Last 1
if(-not $from){ 'STOP: there are no pictures of the last trial here. Nothing was changed.'; exit 2 }
if((Test-Path "$place\Locked") -or (Test-Path $mine) -or (Get-Process sekisho -EA 0)){ 'STOP: Sekisho is open or has pictures already. Nothing was changed.'; exit 2 }
$home_ = $from.FullName; $had = Test-Path $place; "program $((Get-FileHash "$PSScriptRoot\sekisho.exe").Hash.Substring(0, 8)), graphics: $((Get-CimInstance Win32_VideoController | % Name) -join ', ')"
$null = New-Item -ItemType Directory -Force $place; Set-Content $out $home_; Move-Item $home_ "$place\Locked" -EA Stop
try {
  $p = Start-Process "$PSScriptRoot\sekisho.exe" -PassThru; $null = Until 15 { Says 'Pictures' }; Press 'Pictures'
  Note 'Please leave this black window open until it says Done: it puts the pictures back at the end.'
  '-- 1 the password'
  Note 'Type the password of the last trial in the Sekisho window and press Enter. You have 5 minutes. If you have forgotten it, just close the window.'
  if($Rehearse){ $null = Until 5 { Says 'Password or recovery key' }; Fill 'Password or*' 'made up for the trial'; Press 'Open' }
  if(-not (Until 300 { Says 'Lock now' })){ throw 'the pictures were not opened' }; $n = (Sealed).Count; "     $n locked ones"
  '-- 2 the camera'
  Press 'Camera'; Note 'Press Turn on in the Sekisho window. Then the script records two videos of 6 seconds: move a little, clap once, say a few words. You have 3 minutes.'
  if($Rehearse){ $null = Until 5 { Says 'Turn on' }; Press 'Turn on' }
  if(-not (Until 180 { Says 'Live picture' })){ throw 'the camera was not turned on' }; "     $((All | ? { $_.Current.Name -like 'Size, *' } | % { $_.Current.Name }) -join '')"
  Press 'Video'; $null = Until 5 { Says 'Record' }; Start-Sleep 3
  foreach($k in 1, 2){ $w = [Diagnostics.Stopwatch]::StartNew(); Press 'Record'; $on = Until 12 { Says 'Recording*' }; $ms = $w.ElapsedMilliseconds; Check "video $k begins" $on; "     after $ms ms"; ''; '>>> RECORDING: move, clap once, say something'; ''; Start-Sleep 6; Press 'Stop recording'; Check "video $k is kept" (Until 15 { (Sealed).Count -eq $n + $k }) (Sealed).Count; "     $([math]::Round((Sealed | sort LastWriteTime | Select-Object -Last 1).Length / 1MB, 2)) MB"; Start-Sleep 1 }
  Press 'Turn off the camera'; Check 'the camera is off again' (Until 8 { -not (Says 'Live picture') })
  '-- 3 now you'
  Press 'Pictures'; Note 'The two new videos are the first ones. Play them: are picture, colours and sound right? Then try Select, the frame with the mouse, New folder, carrying pictures into it, and the bin. Take your time, up to 30 minutes. Close the Sekisho window when you are done.'
  if($Rehearse){ Start-Sleep 2; $null = [W]::PostMessage([W]::FindWindow('SekishoWindow', 'Sekisho'), 0x10, [IntPtr]0, [IntPtr]0) }
  Check 'the window was closed' ($p.WaitForExit(1800000))
} catch { $script:bad++; "FAULT: $_" } finally {
  '-- 4 put back'
  if($p -and -not $p.HasExited){ $null = [W]::PostMessage([W]::FindWindow('SekishoWindow', 'Sekisho'), 0x10, [IntPtr]1, [IntPtr]0); if(-not $p.WaitForExit(10000)){ Stop-Process -Id $p.Id -Force; $null = $p.WaitForExit(5000) } }
  "     $((Sealed).Count) locked ones, folders: $(Test-Path "$place\Locked\folders.locked")"; Check 'nothing unfinished is left' (-not (Get-ChildItem "$place\Locked" -Filter 'unfinished*' -EA 0))
  Move-Item "$place\Locked" $home_; if(-not $had -and -not (Get-ChildItem $place -Force)){ [IO.Directory]::Delete($place) }; if(Test-Path $mine){ Move-Item $mine "$PSScriptRoot\kept by the window $(Get-Date -Format HHmmss)" }
  if(Test-Path $home_){ Move-Item $out "$PSScriptRoot\they were out $(Get-Date -Format HHmmss).txt" }
  Check 'everything is back in the folder of the trial' ((Test-Path $home_) -and -not (Test-Path "$place\Locked") -and -not (Test-Path $mine))
  "$script:bad bad"
}
