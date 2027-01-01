# The camera page with a camera that exists only inside the program (cargo build --features made-up), and the real gate. Only in the throwaway Windows.
#   python Security/fast/box.py 関所/tests/camera.ps1 sekisho-gate.exe sekisho-made-up.exe probe.exe fakecam.dll
if ($env:USERNAME -ne 'WDAGUtilityAccount') { 'Only in the throwaway Windows.'; exit 1 }
$ErrorActionPreference = 'Continue'; $script:bad = 0; $C = 'C:\cam'; $clock = [Diagnostics.Stopwatch]::StartNew()
function Check($what, $ok, $more = '') { if ($ok) { "ok   $what" } else { $script:bad++; "BAD  $what  $more" } }
function Until($seconds, [scriptblock]$is) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.Elapsed.TotalSeconds -lt $seconds) { if (& $is) { return $true }; Start-Sleep -Milliseconds 200 }; $false }
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing, System.Windows.Forms
Add-Type 'using System; using System.Runtime.InteropServices; public static class W { [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h); [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t); [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l); [DllImport("user32.dll")] public static extern int GetGuiResources(IntPtr p, int w); [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y); [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, IntPtr e); [DllImport("user32.dll")] public static extern bool SetProcessDPIAware(); }'
md $C -Force | Out-Null; Copy-Item C:\mine\* $C; $G = "$C\sekisho-gate.exe"; $exe = "$C\sekisho-made-up.exe"; $x = [char]0xD7; $pics = [Environment]::GetFolderPath('MyPictures') + '\Sekisho'
$cam = Start-Process "$C\probe.exe" 'dev 300' -PassThru -NoNewWindow -RedirectStandardOutput "$C\make.txt"; $null = Until 15 { Get-PnpDevice -Class Camera -PresentOnly -EA 0 }
function Off { (Get-PnpDevice -Class Camera -PresentOnly -EA 0 | Select-Object -First 1).Problem -eq 'CM_PROB_DISABLED' }
function Win { [W]::FindWindow('SekishoWindow', 'Sekisho') }
function All { $h = Win; if ($h -eq 0) { return @() }; @([Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition)) }
function Says($s) { [bool](All | ? { $_.Current.Name -like $s }) }
function Press($s) { $e = All | ? { $_.Current.Name -eq $s -and $_.Current.IsEnabled } | Select-Object -First 1; if (-not $e) { return $false }; foreach ($p in [Windows.Automation.InvokePattern]::Pattern, [Windows.Automation.SelectionItemPattern]::Pattern, [Windows.Automation.TogglePattern]::Pattern) { $o = $null; if ($e.TryGetCurrentPattern($p, [ref]$o)) { if ($o.Invoke) { $o.Invoke() } elseif ($o.Select) { $o.Select() } else { $o.Toggle() }; return $true } }; $false }
function Shot($n) { $s = [Windows.Forms.SystemInformation]::VirtualScreen; $b = New-Object Drawing.Bitmap $s.Width, $s.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($s.X, $s.Y, 0, 0, $b.Size); $b.Save("C:\out\$n.png"); $g.Dispose(); $b.Dispose() }

function Files($ext) { @(Get-ChildItem $pics -Filter "*.$ext" -EA 0 | ? Name -notlike 'unfinished*') }
function Dead($s) { $e = All | ? { $_.Current.Name -eq $s } | Select-Object -First 1; $e -and -not $e.Current.IsEnabled }
# What stands on the screen where the picture is, as one number.
function Seen { $e = All | ? { $_.Current.Name -eq 'Live picture' } | Select-Object -First 1; if (-not $e) { return '' }; $r = $e.Current.BoundingRectangle; $b = New-Object Drawing.Bitmap ([int]$r.Width), ([int]$r.Height); $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen([int]$r.X, [int]$r.Y, 0, 0, $b.Size); $m = New-Object IO.MemoryStream; $b.Save($m, [Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $b.Dispose(); [BitConverter]::ToString([Security.Cryptography.SHA1]::Create().ComputeHash($m.ToArray())) }
# Whole means: its table of contents is there. Without it nobody could play it.
function Whole($f) { $b = [IO.File]::ReadAllBytes($f.FullName); $s = [Text.Encoding]::GetEncoding(28591).GetString($b); $s.Substring(4, 4) -eq 'ftyp' -and $s.Contains('moov') -and $s.Contains('avc1') }
function Lit { Says 'Live picture' }

& $G install | Out-Null; $p = Start-Process $exe -PassThru; Check 'it opens on the camera page' (Until 15 { Says 'The camera is off' }) ((All | % { $_.Current.Name }) -join ' | '); Check 'dark, and nothing to press' (-not (Lit) -and (Dead 'Take a photo'))
Check 'it can be opened here' (Press 'Open the camera'); Check 'the picture comes by itself' (Until 20 { Lit }); Check 'through the gate, really' (-not (Off) -and ((& $G status) -join ' ') -match 'camera open'); Check 'it says for whom' (Says 'The camera is on for you. Nobody else uses it')
$a = Seen; Start-Sleep -Milliseconds 700; Check 'the picture moves' ($a -and $a -ne (Seen)); Shot 'live'

Check 'a photo' (Press 'Take a photo'); Check 'it is there, and the page says its name' ((Until 8 { (Files jpg).Count -eq 1 }) -and (Until 4 { Says (Files jpg)[0].Name }))
if (Files jpg) { $i = [Drawing.Image]::FromFile((Files jpg)[0].FullName); Check 'as large as the camera gives' ($i.Width -eq 1280 -and $i.Height -eq 720) "$($i.Width) $($i.Height)"; Check 'and it tells nothing else' (-not ($i.PropertyIdList | ? { $_ -notin 0x5090, 0x5091, 0x5110, 0x5111, 0x5112, 0x5010, 0x301, 0x303 })) ($i.PropertyIdList -join ' '); $i.Dispose() }
Check 'PNG' ((Press 'Saved as, JPEG') -and (Until 4 { Says 'PNG, exact' }) -and (Press 'PNG, exact') -and (Until 4 { Says 'Saved as, PNG' })); $null = Press 'Take a photo'; $null = Press 'Take a photo'; Check 'two at once are two files' (Until 10 { (Files png).Count -eq 2 }) (Files png).Count
Check 'the timer' ((Press 'Timer, Off') -and (Until 4 { Says '3 seconds' }) -and (Press '3 seconds') -and (Until 4 { Says 'Timer, 3 seconds' })); $w = [Diagnostics.Stopwatch]::StartNew(); $null = Press 'Take a photo'; $null = Until 8 { (Files png).Count -eq 3 }; Check 'waits three seconds' ($w.Elapsed.TotalSeconds -gt 2.8 -and $w.Elapsed.TotalSeconds -lt 6) $w.Elapsed.TotalSeconds
$null = Press 'Take a photo'; Start-Sleep -Milliseconds 900; Shot 'timer'; $null = Press 'Stop the timer'; Start-Sleep 4; Check 'and can be stopped' ((Files png).Count -eq 3); $null = Press 'Timer, 3 seconds'; $null = Until 4 { Says 'Off' }; $null = Press 'Off'

Check 'another size' ((Press "Size, 1280 $x 720, 30 a second") -and (Until 4 { Says "640 $x 360, 30 a second" })); Shot 'sizes'; $null = Press "1280 $x 720, 30 a second"
Check 'video' (Press 'Video'); Check 'it says when there will be no sound' (Until 4 { Says '*will have no sound*' }); Check 'it records' ((Press 'Record') -and (Until 8 { Says 'Recording without sound' })); Start-Sleep 2; Shot 'recording'
Check 'on another page it goes on' ((Press 'History') -and (Until 4 { Says 'Camera opened*' }) -and (Says 'Recording without sound')); $null = Press 'Camera'; Check 'it stops' ((Until 4 { Says 'Stop recording' }) -and (Press 'Stop recording')); Check 'the video is whole' ((Until 12 { (Files mp4).Count -eq 1 }) -and (Whole (Files mp4)[0]))

# By hand: for a screen reader, with the mouse and with the keys.
function Slider($n) { All | ? { $_.Current.Name -eq $n -and $_.Current.ControlType -eq [Windows.Automation.ControlType]::Slider } | Select-Object -First 1 }
function Part($n) { $e = Slider $n; if ($e) { $e.GetCurrentPattern([Windows.Automation.RangeValuePattern]::Pattern).Current.Value } else { -1 } }
function Near($n, $v) { [math]::Abs((Part $n) - $v) -lt 3 }
function Owed { $f = Get-ChildItem $env:LOCALAPPDATA, $env:APPDATA -Recurse -File -Filter '*.txt' -EA 0 | ? FullName -match 'Sekisho' | Select-String '^owed=' ; [bool]$f }
$null = Press 'Photo'; Check 'five things by hand' (@('Light', 'Shutter', 'Focus', 'White balance', 'Zoom' | ? { Slider $_ }).Count -eq 5); Check 'nothing is owed yet' (-not (Owed))
(Slider 'Light').GetCurrentPattern([Windows.Automation.RangeValuePattern]::Pattern).SetValue(90); Check 'set by a screen reader' (Until 4 { Near 'Light' 90 }) (Part 'Light'); Check 'what it was is written down' (Until 4 { Owed })
$r = (Slider 'Zoom').Current.BoundingRectangle; $y = [int]($r.Y + $r.Height / 2); $null = [W]::SetCursorPos([int]($r.X + 15), $y); Start-Sleep -Milliseconds 200; [W]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); foreach ($k in 1..10) { $null = [W]::SetCursorPos([int]($r.X + $r.Width * $k / 20), $y + 60); Start-Sleep -Milliseconds 40 }; [W]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero)
Check 'dragged with the mouse, also beside it' (Until 4 { Near 'Zoom' 50 }) (Part 'Zoom'); $null = [W]::SetCursorPos([int]($r.X + 20), $y); Start-Sleep -Milliseconds 400; Check 'let go is let go' (Near 'Zoom' 50) (Part 'Zoom'); Shot 'by hand'
[Windows.Forms.SendKeys]::SendWait('{RIGHT}{RIGHT}{RIGHT}{RIGHT}{RIGHT}'); Check 'with the arrow keys' (Until 4 { (Part 'Zoom') -gt 55 }) (Part 'Zoom'); Check 'by itself no more' ((Press 'Shutter by itself') -and (Until 4 { -not (All | ? { $_.Current.Name -eq 'Shutter by itself' }).GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Current.ToggleState.value__ }))
Check 'back to where it was' ((Press 'Reset zoom') -and (Until 4 { (Part 'Zoom') -eq 0 }))

Check 'a burst' ((Press 'Burst') -and (Until 4 { Says 'At once, 10 pictures' }) -and (Press 'Take a burst')); Check 'ten pictures in a folder of their own' (Until 15 { $d = @(Get-ChildItem $pics -Directory -EA 0); $d.Count -eq 1 -and @(Get-ChildItem $d[0].FullName -Filter '*.png').Count -eq 10 -and (Says $d[0].Name) })
Check 'a time-lapse' ((Press 'Time-lapse') -and (Until 4 { Says 'One picture every, 2 seconds' }) -and (Press 'One picture every, 2 seconds') -and (Until 4 { Says '1 second' }) -and (Press '1 second') -and (Until 4 { Says 'The gate closes in*' })); Shot 'before the time-lapse'; $n = (Files mp4).Count
Check 'it runs and says so' ((Press 'Start the time-lapse') -and (Until 8 { Says 'Recording a time-lapse' })); Start-Sleep 5; Shot 'time-lapse'; Check 'it stops and is whole' ((Press 'Stop the time-lapse') -and (Until 12 { (Files mp4).Count -eq $n + 1 }) -and (Whole (Files mp4)[-1]))
if ((Files mp4).Count -gt $n) { Move-Item (Files mp4)[-1].FullName "$C\lapse.mp4" }; Check 'off, and everything is put back' ((Press 'Turn off the camera') -and (Until 6 { -not (Lit) }) -and (Until 4 { -not (Owed) })); $null = Press 'Turn on'; $null = Until 15 { Lit }; Check 'as it was found' (Near 'Light' 50) (Part 'Light'); $null = Press 'Video'

# What it costs while it shows a picture, and whether anything grows.
Start-Sleep 1; $p.Refresh(); $a = $p.TotalProcessorTime.TotalMilliseconds; $gd = [W]::GetGuiResources($p.Handle, 0); $hd = $p.HandleCount; $mb = $p.PrivateMemorySize64; Start-Sleep 15; $p.Refresh(); $u = ($p.TotalProcessorTime.TotalMilliseconds - $a) / 15; Check 'nothing grows while it runs' ([W]::GetGuiResources($p.Handle, 0) -le $gd + 2 -and $p.HandleCount -le $hd + 15 -and $p.PrivateMemorySize64 -le $mb + 40MB) "$gd, $hd to $($p.HandleCount), $([int]($mb / 1MB)) to $([int]($p.PrivateMemorySize64 / 1MB)) MB"; "     $([int]$u) ms a second with the picture on, $([int]($p.PrivateMemorySize64 / 1MB)) MB"

# The gate closes in the middle of a recording.
$null = Press 'Record'; $null = Until 8 { Says 'Recording without sound' }; Start-Sleep 2; & $G close | Out-Null; Check 'the gate closes: dark at once' (Until 6 { -not (Lit) -and (Says 'The camera is off') }); Check 'and the video so far is whole' ((Until 12 { (Files mp4).Count -eq 2 }) -and (Whole (Files mp4)[1]))
& $G open camera 5 | Out-Null; Check 'opened by somebody else it stays dark' ((Until 10 { Says 'The camera is open' }) -and -not (Lit) -and (Dead 'Record')); Shot 'dark'; Check 'until it is turned on' ((Press 'Turn on') -and (Until 15 { Lit })); Check 'and off again' ((Press 'Turn off the camera') -and (Until 6 { -not (Lit) }))
$null = Press 'Turn on'; $null = Until 15 { Lit }; $null = [W]::PostMessage((Win), 0x10, 0, 0); $null = Until 5 { -not [W]::IsWindowVisible((Win)) }; Start-Sleep 1; $q = Start-Process $exe -PassThru; Check 'closed by its cross it is dark when it comes back' ((Until 8 { [W]::IsWindowVisible((Win)) }) -and (Until 4 { Says 'The camera is open' }) -and -not (Lit))

# A sheet of paper and a code.
Add-Type -AssemblyName PresentationCore
function Size($f) { $i = [Drawing.Image]::FromFile($f.FullName); "$($i.Width)x$($i.Height)"; $i.Dispose() }
function New($scene) { $null = [W]::PostMessage((Win), 0x10, 1, 0); $null = $script:now.WaitForExit(15000); $env:SEKISHO_SCENE = $scene; $script:now = Start-Process $exe -PassThru; $env:SEKISHO_SCENE = $null; $null = Until 15 { Says 'The camera is open' }; $null = Press 'Turn on'; Until 15 { Lit } }
$script:now = $p; $null = Press 'Turn on'; $null = Until 15 { Lit }; $null = Press 'Document'; Check 'no sheet: it says so' (Until 4 { Says 'No sheet so far*' }); $n = (Files png).Count; $null = Press 'Save the sheet'
Check 'then the whole picture is saved, with a word' ((Until 8 { (Files png).Count -eq $n + 1 }) -and (Until 4 { Says 'There was no sheet*' })); $f = Files png | Sort-Object LastWriteTime | Select-Object -Last 1; Check 'whole, in its size' ((Size $f) -eq '1280x720') (Size $f)
Check 'a sheet on the table' (New 'sheet'); $null = Press 'Document'; Check 'it is found' (Until 6 { Says 'What lies inside the frame*' }); Shot 'sheet'; Start-Sleep 1; $null = Press 'Save the sheet'; Check 'it is saved' (Until 8 { (Files png).Count -eq $n + 2 }); $f = Files png | Sort-Object LastWriteTime | Select-Object -Last 1; $i = [Drawing.Image]::FromFile($f.FullName); $q = $i.Height / $i.Width; $i.Save('C:\out\sheet saved.png'); $i.Dispose(); Check 'upright and in the shape of a letter' ([math]::Abs($q - 1.414) -lt 0.02) $q
Check 'a code on the table' (New 'code'); $null = Press 'Code'; $say = 'https://example.org/gate?open=no&until=15'; Check 'its words are shown' (Until 6 { [bool](All | ? { $_.Current.Name -eq $say }) }) ((All | % { $_.Current.Name }) -join ' | '); Shot 'code'; Check 'nothing can be taken there' (Dead 'Nothing to take here')
[Windows.Forms.Clipboard]::Clear(); $null = Press 'Copy'; Check 'copied only when asked' ((Until 4 { Says 'Copied.' }) -and [Windows.Forms.Clipboard]::GetText() -eq $say); Check 'no browser was opened' (-not (Get-Process msedge, iexplore -EA 0 | ? { $_.MainWindowHandle -ne 0 })); $own = "$env:LOCALAPPDATA\Sekisho"
Check 'nothing of it is on the drive' (-not (Get-ChildItem $own -Recurse -File -EA 0 | ? { [IO.File]::ReadAllText($_.FullName) -match 'example' })); $a = $script:now; $t = $a.TotalProcessorTime.TotalMilliseconds; Start-Sleep 8; $a.Refresh(); "     looking for codes: $([int](($a.TotalProcessorTime.TotalMilliseconds - $t) / 80)) % of one processor"; Check 'the photo mode says no code' ((Press 'Photo') -and (Until 3 { -not (All | ? { $_.Current.Name -eq $say }) }))
$null = New ''; $p = $script:now; $null = Press 'Video'; $null = Press 'Turn off the camera'; $null = Until 6 { -not (Lit) }

# Without the gate, and ended in the middle of a recording with sound.
& $G uninstall | Out-Null; Check 'without the gate it says so' (Until 15 { Says "The camera isn't protected" }); $null = Press 'Turn on'; Check 'and still shows a picture' (Until 15 { Lit }); Check 'with sound' ((Press 'Record') -and (Until 8 { Says 'Recording with sound*' })); Start-Sleep 2
$null = [W]::PostMessage((Win), 0x10, 0, 0); Check 'ended while it records' (Until 15 { $p.HasExited }); $f = Files mp4; Check 'the video is whole all the same, with sound' ($f.Count -eq 3 -and (Whole $f[2]) -and [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($f[2].FullName)).Contains('mp4a')) $f.Count
Check 'nothing unfinished is left' (-not (Get-ChildItem $pics -Filter 'unfinished*' -EA 0)); Stop-Process -Id $cam.Id -Force -EA 0
"$script:bad bad, $([int]$clock.Elapsed.TotalSeconds) s"; exit [int]($script:bad -gt 0)
