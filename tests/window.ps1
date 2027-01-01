# The window with the real gate and the made-up camera, pressed through what screen readers use. Only in the throwaway Windows.
#   python Security/fast/box.py 関所/tests/window.ps1 sekisho-gate.exe sekisho.exe probe.exe fakecam.dll
if ($env:USERNAME -ne 'WDAGUtilityAccount') { 'Only in the throwaway Windows.'; exit 1 }
$ErrorActionPreference = 'Continue'; $script:bad = 0; $C = 'C:\cam'; $clock = [Diagnostics.Stopwatch]::StartNew()
function Check($what, $ok, $more = '') { if ($ok) { "ok   $what" } else { $script:bad++; "BAD  $what  $more" } }
function Until($seconds, [scriptblock]$is) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.Elapsed.TotalSeconds -lt $seconds) { if (& $is) { return $true }; Start-Sleep -Milliseconds 200 }; $false }
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing, System.Windows.Forms
Add-Type 'using System; using System.Runtime.InteropServices; public static class W { [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h); [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t); [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l); [DllImport("user32.dll")] public static extern int GetGuiResources(IntPtr p, int w); }'
md $C -Force | Out-Null; Copy-Item C:\mine\* $C; $G = "$C\sekisho-gate.exe"
$cam = Start-Process "$C\probe.exe" 'dev 300' -PassThru -NoNewWindow -RedirectStandardOutput "$C\make.txt"; $null = Until 15 { Get-PnpDevice -Class Camera -PresentOnly -EA 0 }
function Off { (Get-PnpDevice -Class Camera -PresentOnly -EA 0 | Select-Object -First 1).Problem -eq 'CM_PROB_DISABLED' }
function Win { [W]::FindWindow('SekishoWindow', 'Sekisho') }
function All { $h = Win; if ($h -eq 0) { return @() }; @([Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition)) }
function Says($s) { [bool](All | ? { $_.Current.Name -like $s }) }
function Press($s) { $e = All | ? { $_.Current.Name -eq $s -and $_.Current.IsEnabled } | Select-Object -First 1; if (-not $e) { return $false }; foreach ($p in [Windows.Automation.InvokePattern]::Pattern, [Windows.Automation.SelectionItemPattern]::Pattern, [Windows.Automation.TogglePattern]::Pattern) { $o = $null; if ($e.TryGetCurrentPattern($p, [ref]$o)) { if ($o.Invoke) { $o.Invoke() } elseif ($o.Select) { $o.Select() } else { $o.Toggle() }; return $true } }; $false }
function Shot($n) { $s = [Windows.Forms.SystemInformation]::VirtualScreen; $b = New-Object Drawing.Bitmap $s.Width, $s.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($s.X, $s.Y, 0, 0, $b.Size); $b.Save("C:\out\$n.png"); $g.Dispose(); $b.Dispose() }

"     window $((Get-FileHash "$C\sekisho.exe").Hash.Substring(0, 8)), gate $((Get-FileHash $G).Hash.Substring(0, 8))"
# Without the gate it must not look safe.
$p = Start-Process "$C\sekisho.exe" -PassThru; Check 'it opens' (Until 15 { (Win) -ne 0 }); Check 'the gate has its page' ((Until 8 { Says 'Gate' }) -and (Press 'Gate')); Check 'without the gate it says that nothing is protected' (Until 12 { Says '*not protected*' }) ((All | % { $_.Current.Name }) -join ' | ')
Check 'and nothing can be opened' ((Says 'Open, Video call') -and -not (Press 'Open, Video call'))
& $G install | Out-Null; Check 'the gate comes, and it says closed' (Until 10 { Says 'Both gates are closed' }); Check 'the camera really is off' (Off); Shot 'real closed'

# Every thing has a name and a place for screen readers.
$e = All; Check 'a screen reader finds the whole page' ($e.Count -gt 20 -and -not ($e | ? { -not $_.Current.Name })) $e.Count

Check 'the list of times opens' (Press 'For 15 minutes, Camera only'); Check 'five minutes can be chosen' ((Until 5 { Says '5 minutes' }) -and (Press '5 minutes')); Check 'it is kept' ((Until 5 { Says 'For 5 minutes, Camera only' }) -and (Get-Content "$env:LOCALAPPDATA\Sekisho\settings.txt" -Raw) -match 'times=60,60,5')
Check 'Open can be pressed' (Press 'Open, Camera only'); Check 'the camera is open' (Until 15 { Says 'Camera is open' }); Check 'really' (Until 5 { -not (Off) }); Check 'the microphone stays closed' ((& $G status) -join ' ' -match 'microphone closed'); Shot 'real open'
Check 'the time left is said' (Says 'Camera is open, * minutes left')
# The stand-in gives no pictures: the page has to say so and not wait for ever.
Check 'the camera page waits for a hand' ((Press 'Camera') -and (Until 4 { Says 'The camera is open' }) -and (Press 'Turn on')); Check 'no picture: it says why' (Until 15 { (Says 'No picture') -and (Says 'Try again') }) ((All | % { $_.Current.Name }) -join ' | '); Shot 'real no picture'; $null = Press 'Gate'

# Closed by its cross while open: it stays in the corner, and a second start brings it back.
$null = [W]::PostMessage((Win), 0x10, 0, 0); Check 'with the gate open only the window goes' ((Win) -ne 0 -and (Until 5 { -not [W]::IsWindowVisible((Win)) }) -and -not $p.HasExited)
$q = Start-Process "$C\sekisho.exe" -PassThru; Check 'a second start brings back the first' ((Until 8 { [W]::IsWindowVisible((Win)) }) -and (Until 5 { $q.HasExited }) -and -not $p.HasExited)
Check 'Close now can be pressed' (Press 'Close now'); Check 'it is closed' ((Until 10 { Says 'Both gates are closed' }) -and (Off))

# Hidden, and then closed by the lock: it goes by itself.
$null = & $G open camera 1; $null = Until 8 { Says 'Camera is open' }; $null = [W]::PostMessage((Win), 0x10, 0, 0); $null = Until 5 { -not [W]::IsWindowVisible((Win)) }; & $G close | Out-Null; Check 'hidden and closed again it ends itself' (Until 10 { $p.HasExited })

$p = Start-Process "$C\sekisho.exe" -PassThru; $null = Until 15 { Says 'Both gates are closed' }; Check 'the history opens' (Press 'History'); Check 'it shows what was' ((Until 8 { Says 'Camera opened for 5 minutes' }) -and (Says 'Camera closed before the time was over') -and (Says 'Camera opened for 1 minute')) ((All | % { $_.Current.Name }) -join ' | '); Shot 'real history'
# As somebody with rights that isn't the gate.
pnputil /enable-device "$((Get-PnpDevice -Class Camera -PresentOnly | Select-Object -First 1).InstanceId)" | Out-Null; Check 'switched on behind its back: the history says so' (Until 12 { Says 'Camera was switched on by something else*' })
Check 'the settings open' (Press 'Settings'); Check 'light can be chosen' ((Until 5 { Says 'Light' }) -and (Press 'Light')); Start-Sleep -Milliseconds 600; Shot 'real settings light'
Check 'the switch can be pressed' ((Press "Close at once when a program joins that I don't know") -and (Until 5 { (Get-Content "$env:LOCALAPPDATA\Sekisho\settings.txt" -Raw) -match 'strict=1' }))

# Left alone it does next to nothing, and keeps nothing it doesn't need.
$null = Press 'Gate'; Start-Sleep 2; $p.Refresh(); $a = $p.TotalProcessorTime.TotalMilliseconds; $gd = [W]::GetGuiResources($p.Handle, 0); $hd = $p.HandleCount; Start-Sleep 15; $p.Refresh(); $u = ($p.TotalProcessorTime.TotalMilliseconds - $a) / 15
Check 'at rest it needs under 1 % of a processor' (-not $p.HasExited -and $u -lt 10) "$u ms a second"; Check 'and no more and more handles' ($hd -gt 0 -and [W]::GetGuiResources($p.Handle, 0) -le $gd + 2 -and $p.HandleCount -le $hd + 15) "$gd to $([W]::GetGuiResources($p.Handle, 0)), $hd to $($p.HandleCount)"; "     $([math]::Round($u, 1)) ms a second, $([math]::Round($p.PrivateMemorySize64 / 1MB)) MB"
$w = Win; $null = [W]::PostMessage($w, 0x10, 0, 0); Check 'closed, it ends' ($w -ne 0 -and (Until 8 { $p.HasExited }) -and $p.ExitCode -eq 0) "$($p.ExitCode)"
& $G uninstall | Out-Null; Check 'all given back, the history gone' (-not (Off) -and -not (Test-Path 'HKLM:\SOFTWARE\Sekisho')); Stop-Process -Id $cam.Id -Force -EA 0
"$script:bad bad, $([int]$clock.Elapsed.TotalSeconds) s"; exit [int]($script:bad -gt 0)
