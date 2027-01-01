# From 0.1.0 to this version, with pictures that 0.1.0 itself locked, the gate closed and open. Only in the throwaway Windows.
#   python Security/fast/box.py */tests/update.ps1 Sekisho-Setup.exe Sekisho-Setup-0.1.0.exe sekisho-made-up.exe sekisho-made-up-0.1.0.exe probe.exe fakecam.dll       Last line: "0 bad".
if ($env:USERNAME -ne 'WDAGUtilityAccount') { 'Only in the throwaway Windows.'; exit 1 }
$ErrorActionPreference = 'Continue'; $script:bad = 0; $C = 'C:\cam'; $clock = [Diagnostics.Stopwatch]::StartNew()
function Check($what, $ok, $more = '') { if ($ok) { "ok   $what" } else { $script:bad++; "BAD  $what  $more" } }
function Until($seconds, [scriptblock]$is) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.Elapsed.TotalSeconds -lt $seconds) { if (& $is) { return $true }; Start-Sleep -Milliseconds 200 }; $false }
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing, System.Windows.Forms
Add-Type 'using System; using System.Runtime.InteropServices; public static class W { [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t); [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l); [DllImport("user32.dll")] public static extern int GetGuiResources(IntPtr p, int w); [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y); [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int t, bool r); [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, IntPtr e); [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h); }'
md $C -Force | Out-Null; Copy-Item C:\mine\* $C; $exe = "$C\sekisho-made-up.exe"; $pics = [Environment]::GetFolderPath('MyPictures') + '\Sekisho'; $locked = "$pics\Locked"; $two = "$env:LOCALAPPDATA\Sekisho\key.txt"
function Win { [W]::FindWindow('SekishoWindow', 'Sekisho') }
function All { $h = Win; if ($h -eq 0) { return @() }; @([Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition)) }
function Names { All | % { $_.Current.Name } }
function Says($s) { [bool](Names | ? { $_ -like $s }) }
function Press($s) { $e = All | ? { $_.Current.Name -like $s -and $_.Current.IsEnabled } | Select-Object -First 1; if (-not $e) { return $false }; foreach ($p in [Windows.Automation.InvokePattern]::Pattern, [Windows.Automation.SelectionItemPattern]::Pattern, [Windows.Automation.TogglePattern]::Pattern) { $o = $null; if ($e.TryGetCurrentPattern($p, [ref]$o)) { if ($o.Invoke) { $o.Invoke() } elseif ($o.Select) { $o.Select() } else { $o.Toggle() }; return $true } }; $false }
function Shot($n) { $s = [Windows.Forms.SystemInformation]::VirtualScreen; $b = New-Object Drawing.Bitmap $s.Width, $s.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($s.X, $s.Y, 0, 0, $b.Size); $b.Save("C:\out\$n.png"); $g.Dispose(); $b.Dispose() }
function Field($s) { All | ? { $_.Current.Name -like $s -and $_.Current.ControlType -eq [Windows.Automation.ControlType]::Edit } | Select-Object -First 1 }
function Fill($s, $t) { $e = Field $s; if ($e) { $e.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).SetValue($t) } }
function Typed($t) { $null = [W]::SetForegroundWindow((Win)); Start-Sleep -Milliseconds 200; [Windows.Forms.SendKeys]::SendWait($t); Start-Sleep -Milliseconds 300 }
function Sealed { @(Get-ChildItem $locked -Filter '*.sekisho' -EA 0 | ? Name -notlike 'unfinished*') }
function Plain { @(Get-ChildItem $pics -Recurse -File -EA 0 | ? { $_.Name -notin 'key.txt', 'folders.locked' -and $_.Extension -ne '.sekisho' }) }
function Count($s) { @(Names | ? { $_ -like $s }).Count }
function Spot($s) { $e = All | ? { $_.Current.Name -eq $s } | Select-Object -Last 1; if (-not $e) { return '' }; $r = $e.Current.BoundingRectangle; $b = New-Object Drawing.Bitmap ([int]$r.Width), ([int]$r.Height); $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen([int]$r.X, [int]$r.Y, 0, 0, $b.Size); $m = New-Object IO.MemoryStream; $b.Save($m, [Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $b.Dispose(); [BitConverter]::ToString([Security.Cryptography.SHA1]::Create().ComputeHash($m.ToArray())) }
function Run { runas /trustlevel:0x20000 "$exe" | Out-Null; $null = Until 20 { (Win) -ne 0 }; $script:p = Get-Process sekisho-made-up -EA 0 | Select-Object -First 1; $null = Until 15 { (Names).Count -gt 10 } }
function Close { $null = [W]::PostMessage((Win), 0x10, 1, 0); $null = Until 15 { -not (Get-Process sekisho-made-up -EA 0) } }

$new = "$C\Sekisho-Setup.exe"; $old = "$C\Sekisho-Setup-0.1.0.exe"; $dir = 'C:\Program Files\Sekisho'; $G = "$dir\Sekisho-gate.exe"; $list = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Sekisho'; $own = "$env:LOCALAPPDATA\Sekisho"
Copy-Item "$C\sekisho-made-up.exe" "$C\new.exe"; Copy-Item "$C\sekisho-made-up-0.1.0.exe" $exe -Force
$cam = Start-Process "$C\probe.exe" 'dev 300' -PassThru -NoNewWindow -RedirectStandardOutput "$C\make.txt"; $null = Until 15 { Get-PnpDevice -Class Camera -PresentOnly -EA 0 }
function Off { (Get-PnpDevice -Class Camera -PresentOnly -EA 0 | Select-Object -First 1).Problem -eq 'CM_PROB_DISABLED' }
function Svc { Get-CimInstance Win32_Service -Filter "Name='SekishoGate'" }
function Quiet($f, $a) { $i = New-Object Diagnostics.ProcessStartInfo $f, $a; $i.UseShellExecute = $false; $q = [Diagnostics.Process]::Start($i); if (-not $q.WaitForExit(60000)) { $q.Kill(); return 'hangs' }; $q.ExitCode }
function Same($a, $b) { (Get-FileHash $a).Hash -eq (Get-FileHash $b).Hash }
function Sums { (@(Get-ChildItem $locked -File) + (Get-Item $two) | Sort-Object FullName | % { $_.Name + (Get-FileHash $_.FullName).Hash }) -join ' ' }
$n = Get-Random -Maximum 999999; $word = "made up word $n"
"     from $((Get-Item $old).VersionInfo.ProductVersion) to $((Get-Item $new).VersionInfo.ProductVersion)"

$c = Quiet $old '--quiet'; Check '0.1.0 is installed, all off' ($c -eq 0 -and (Off) -and (Get-ItemProperty $list).DisplayVersion -eq '0.1.0') $c; $gate = (Get-FileHash $G).Hash
# Its icon on the desktop, as the person sees it: how many points are as dark as the tile, and how many as blue as the lens.
$link = [Environment]::GetFolderPath('CommonDesktopDirectory') + '\Sekisho.lnk'; Copy-Item ([Environment]::GetFolderPath('CommonPrograms') + '\Sekisho.lnk') $link
function Desk { $r = [Windows.Automation.AutomationElement]::RootElement.FindFirst('Children', (New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::ClassNameProperty), 'Progman')); $e = if ($r) { $r.FindAll('Descendants', (New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::NameProperty), 'Sekisho')) | Select-Object -First 1 }; if (-not $e) { return $null }
    $q = $e.Current.BoundingRectangle; $b = New-Object Drawing.Bitmap ([int]$q.Width), ([int]$q.Height); $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen([int]$q.X, [int]$q.Y, 0, 0, $b.Size); $d = 0; $l = 0; for ($y = 0; $y -lt $b.Height; $y++) { for ($x = 0; $x -lt $b.Width; $x++) { $k = $b.GetPixel($x, $y); if ($k.R -lt 50 -and $k.G -lt 30 -and $k.B -lt 35 -and $k.R -gt $k.G) { $d++ }; if ($k.B -gt 80 -and $k.B -gt $k.R + 50 -and $k.G -gt $k.R) { $l++ } } }; $b.Save("C:\out\icon $($args[0]).png"); $g.Dispose(); $b.Dispose(); @($d, $l) }
$null = Until 15 { Desk 'old' }; Start-Sleep 2; $was = Desk 'old'; Check 'its old icon is on the desktop' ([bool]$was); "     dark and blue points, old icon: $was"

# Pictures that the old version locks.
& $G open camera 15 | Out-Null; Run; $null = Press 'Pictures'; $null = Until 5 { Says 'Lock your pictures' }; Fill 'Password*' $word; Fill 'The same again' $word; $null = Press 'Go on'; $null = Until 20 { Says 'Your recovery key' }; $key = Names | ? { $_ -cmatch '^[0-9A-Z]{4}(-[0-9A-Z]{4}){5}$' } | Select-Object -First 1; Fill 'Type it here*' $key; $null = Press 'Lock from now on'; $null = Until 6 { Says 'Nothing yet.*' }
$null = Press 'New folder'; $null = Until 4 { Field 'Name' }; Fill 'Name' 'Trips'; $null = Press 'Make it'; $null = Until 5 { Says 'Folder Trips*' }; $null = Press 'Camera'; $null = Press 'Turn on'; $null = Until 15 { Says 'Live picture' }; $null = Press 'Take a photo'; $null = Until 8 { (Sealed).Count -eq 1 }; $null = Press 'Take a photo'; Check 'two pictures locked by 0.1.0' (Until 8 { (Sealed).Count -eq 2 }) (Sealed).Count
$null = Press 'Settings'; $null = Until 4 { Says 'Light' }; $null = Press 'Light'; Start-Sleep 1; Close; $sums = Sums; $set = Get-Content "$own\settings.txt" -Raw; Check 'its settings are there' ($set -match 'look=light') $set

# The gate is open: nobody is cut off.
$null = Until 3 { -not (Off) }; $c = Quiet $new '--quiet'; Check 'open gate: quietly it changes nothing' ($c -eq 10 -and -not (Off) -and (Get-FileHash $G).Hash -eq $gate -and (Get-ItemProperty $list).DisplayVersion -eq '0.1.0') $c
# Closed, with the window of 0.1.0 open.
& $G close | Out-Null; $null = Until 5 { Off }; $q = Start-Process "$dir\sekisho.exe" -PassThru; $null = Until 15 { (Win) -ne 0 }; $script:lit = $false; $c = Quiet $new '--quiet'; Check 'closed gate: it updates' ($c -eq 0 -and (Same "$dir\sekisho.exe" $new)) $c
Check 'the new gate runs, all stayed off' ((Svc).State -eq 'Running' -and (Off) -and (Get-FileHash $G).Hash -ne $gate -and (& $G status) -match 'camera closed') ((& $G status) -join ' '); Check 'Windows lists the new number' ((Get-ItemProperty $list).DisplayVersion -eq (Get-Item $new).VersionInfo.ProductVersion); Check 'three files and no more' (@(Get-ChildItem $dir).Count -eq 3)
Check 'the old window went and a new one came' (Until 15 { $x = Get-Process sekisho -EA 0; $x -and $x.Id -ne $q.Id -and (Win) -ne 0 }); Shot 'updated'; $null = [W]::PostMessage((Win), 0x10, 1, 0); $null = Until 15 { -not (Get-Process sekisho -EA 0) }
$now = $null; Check 'the desktop shows the new icon' (Until 10 { $script:now = Desk 'new'; $now -and $now[0] -gt $was[0] + 300 }) "$was -> $now"; "     new icon: $now"
[Windows.Forms.SendKeys]::SendWait('^{ESC}'); Start-Sleep 3; [Windows.Forms.SendKeys]::SendWait('sekisho'); Start-Sleep 4; Shot 'start menu'; [Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep 1
Check 'keys and locked pictures are the same, byte for byte' ((Sums) -eq $sums); Check 'the settings too' ((Get-Content "$own\settings.txt" -Raw) -match 'look=light')
# The new version opens what the old one locked.
& $G open camera 5 | Out-Null; Copy-Item "$C\new.exe" $exe -Force; Run; $null = Press 'Pictures'; $null = Until 6 { Field 'Password or*' }; Fill 'Password or*' $word; $null = Press 'Open'; Check 'the password opens them' (Until 20 { Says 'Photo, *' }) ((Names) -join ' | '); Check 'both, and the folder' ((Count 'Photo, *') -eq 2 -and (Says 'Folder Trips*')); $null = Press 'Photo, *'; $null = Until 8 { Says 'Back' }; Start-Sleep 1; Check 'one can be looked at' (-not (Says '*damaged*')) ((Names) -join ' | '); Shot 'old picture'
$null = Press 'Camera'; $null = Press 'Turn on'; $null = Until 15 { Says 'Live picture' }; $null = Press 'Take a photo'; Check 'new ones are locked beside them' (Until 8 { (Sealed).Count -eq 3 }); $null = Press 'Pictures'; $null = Press 'Lock now'; $null = Until 5 { Field 'Password or*' }; Fill 'Password or*' $key; $null = Press 'Open'; Check 'the recovery key of 0.1.0 opens all three' (Until 20 { (Count 'Photo, *') -eq 3 }) ((Names) -join ' | '); Close
# Away again, from the new version: all on, the pictures stay.
$c = Quiet "$dir\sekisho.exe" '--uninstall --quiet'; Check 'uninstalled: all on, the locked pictures stay' ($c -eq 0 -and (Until 6 { -not (Off) }) -and -not (Svc) -and (Sealed).Count -eq 3) $c
$x = @(Get-WinEvent -FilterHashtable @{ LogName = 'Application'; Id = 1000, 1001, 1002 } -EA 0 | ? { $_.Message -match 'sekisho' }); Check "no crash in Windows' own log" (-not $x) ($x | select -First 1 | % Message); Stop-Process -Id $cam.Id -Force -EA 0
"     $([int]$clock.Elapsed.TotalSeconds) s"; "$script:bad bad"; exit [int]($script:bad -gt 0)
