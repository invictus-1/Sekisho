# The finished setup with a made-up camera: installing, updating, failing halfway, uninstalling. Only in the throwaway Windows.
#   python Security/fast/box.py 関所/tests/setup.ps1 Sekisho-Setup.exe Sekisho-Setup-0.1.0.exe probe.exe fakecam.dll       Last line: "0 bad".
if ($env:USERNAME -ne 'WDAGUtilityAccount') { 'Only in the throwaway Windows.'; exit 1 }
$ErrorActionPreference = 'Continue'; $script:bad = 0; $C = 'C:\cam'; $clock = [Diagnostics.Stopwatch]::StartNew()
function Check($what, $ok, $more = '') { if ($ok) { "ok   $what" } else { $script:bad++; "BAD  $what  $more" } }
function Until($seconds, [scriptblock]$is) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.Elapsed.TotalSeconds -lt $seconds) { if (& $is) { return $true }; Start-Sleep -Milliseconds 150 }; $false }
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing, System.Windows.Forms
Add-Type 'using System; using System.Runtime.InteropServices; public static class W { [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h); [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t); [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l); }'
md $C -Force | Out-Null; Copy-Item C:\mine\* $C; Rename-Item "$C\Sekisho-Setup-0.1.0.exe" old-setup.exe -EA 0; $setup = (Get-Item "$C\Sekisho-Setup*.exe").FullName; $dir = 'C:\Program Files\Sekisho'; $exe = "$dir\sekisho.exe"; $G = "$dir\Sekisho-gate.exe"
$list = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Sekisho'; $lnk = "$env:ProgramData\Microsoft\Windows\Start Menu\Programs\Sekisho.lnk"; $desk = "$env:PUBLIC\Desktop\Sekisho.lnk"; $own = "$env:LOCALAPPDATA\Sekisho"; $pics = "$([Environment]::GetFolderPath('MyPictures'))\Sekisho\Locked"
$cam = Start-Process "$C\probe.exe" 'dev 300' -PassThru -NoNewWindow -RedirectStandardOutput "$C\make.txt"; $null = Until 15 { Get-PnpDevice -Class Camera -PresentOnly -EA 0 }
function Off { (Get-PnpDevice -Class Camera -PresentOnly -EA 0 | Select-Object -First 1).Problem -eq 'CM_PROB_DISABLED' }
function Win($class = 'SekishoSetup') { [W]::FindWindow($class, [NullString]::Value) }
function All { $h = Win; if ($h -eq 0) { return @() }; @([Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition)) }
function Names { (All | % { $_.Current.Name }) -join ' | ' }
function Says($s) { [bool](All | ? { $_.Current.Name -like $s }) }
function Press($s) { $e = All | ? { $_.Current.Name -eq $s -and $_.Current.IsEnabled } | Select-Object -First 1; if (-not $e) { return $false }; foreach ($p in [Windows.Automation.InvokePattern]::Pattern, [Windows.Automation.TogglePattern]::Pattern) { $o = $null; if ($e.TryGetCurrentPattern($p, [ref]$o)) { if ($o.Invoke) { $o.Invoke() } else { $o.Toggle() }; return $true } }; $false }
function Shot($n) { $s = [Windows.Forms.SystemInformation]::VirtualScreen; $b = New-Object Drawing.Bitmap $s.Width, $s.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($s.X, $s.Y, 0, 0, $b.Size); $b.Save("C:\out\$n.png"); $g.Dispose(); $b.Dispose() }
# Without Windows' shell, which would ask about a downloaded file and wait for ever.
function Go($f, $a = '') { $i = New-Object Diagnostics.ProcessStartInfo $f, $a; $i.UseShellExecute = $false; [Diagnostics.Process]::Start($i) }
function Quiet($f, $a) { $p = Go $f $a; if (-not $p.WaitForExit(45000)) { Shot "hangs $((++$script:hung))"; $p.Kill(); return 'hangs' }; $p.ExitCode }
function Svc { Get-CimInstance Win32_Service -Filter "Name='SekishoGate'" }
function Same($a, $b) { (Get-FileHash $a).Hash -eq (Get-FileHash $b).Hash }
function Names2 { (Get-ChildItem $dir -EA 0).Name -join ', ' }
function Gone { -not (Test-Path $dir) -and -not (Test-Path $list) -and -not (Svc) -and -not (Test-Path $lnk) -and -not (Test-Path 'HKLM:\SOFTWARE\Sekisho') }
function State { "folder $(Names2), list $(Test-Path $list), service $([bool](Svc)), link $(Test-Path $lnk), notes $(Test-Path 'HKLM:\SOFTWARE\Sekisho')" }
Set-Content $setup -Stream Zone.Identifier -Value "[ZoneTransfer]`r`nZoneId=3"
"     setup $((Get-FileHash $setup).Hash.Substring(0, 8)), version $((Get-Item $setup).VersionInfo.ProductVersion), $((Get-Item $setup).VersionInfo.FileDescription)"
Check 'the camera is on at first' (-not (Off))

"-- what must not work"
md C:\elsewhere -Force | Out-Null; cmd /c mklink /J "$dir" C:\elsewhere | Out-Null; $c = Quiet $setup '--quiet'
Check 'a linked folder is refused and nothing changed' ($c -eq 13 -and -not (Get-ChildItem C:\elsewhere) -and -not (Test-Path $list) -and -not (Svc) -and -not (Off)) "$c, $(State)"; cmd /c rmdir "$dir"
# Another program took the gate's name: the new gate can't answer. Then nobody may be left without a camera.
$pipe = New-Object IO.Pipes.NamedPipeServerStream 'Sekisho-gate', 'InOut', 1; $c = Quiet $setup '--quiet'; $pipe.Dispose()
Check 'a gate that does not run is taken away again with everything, and the camera is on' ($c -eq 15 -and (Gone) -and (Until 5 { -not (Off) })) "$c, $(State), off $(Off)"

"-- files beside it that Windows would like to load"
md C:\down -Force | Out-Null; foreach ($f in 'mfplat', 'mfsensorgroup', 'mf', 'mfreadwrite', 'd3d11', 'dwrite', 'dwmapi', 'wtsapi32', 'version', 'cfgmgr32', 'imm32', 'bcrypt', 'oleaut32', 'uxtheme', 'cryptbase', 'windowscodecs', 'propsys', 'shcore') { Copy-Item "$env:windir\System32\$f.dll" C:\down }
function Beside($f, $a) { Copy-Item $f C:\down\s.exe -Force; $p = Go C:\down\s.exe $a; $w = [Diagnostics.Stopwatch]::StartNew(); $v = @(); while ($w.Elapsed.TotalSeconds -lt 6 -and -not $p.HasExited) { try { $p.Refresh(); $v += $p.Modules | % FileName | ? { $_ -like 'C:\down\*.dll' } } catch { }; Start-Sleep -Milliseconds 20 }; if (-not $p.HasExited) { $p.Kill(); $p.WaitForExit() }; @($v | Sort-Object -Unique) }
if (Test-Path "$C\old-setup.exe") { $v = Beside "$C\old-setup.exe" ''; Check 'the older setup took them, so this test sees it' ($v.Count -gt 0) }; $v = Beside $setup ''; Check 'the setup takes none of them' ($v.Count -eq 0) ($v -join ', '); $v = Beside $setup '--install 0 1'; Check 'nor does the part with rights' ($v.Count -eq 0) ($v -join ', '); $c = Quiet $setup '--uninstall --quiet'; Check 'gone again' (Gone) "$c, $(State)"

"-- the first time, with its window"
$p = Go $setup; Check 'the setup opens' (Until 15 { (Win) -ne 0 }); Check 'it says beforehand what happens' ((Until 8 { Says 'Camera and microphone go off' }) -and (Says 'Signing in with your face stops')) (Names); Start-Sleep -Milliseconds 500; Shot 'setup 1 asks'
Check 'a screen reader finds a name for everything' (-not (All | ? { -not $_.Current.Name })); $q = Go $setup; Check 'a second start makes no second one' ($q.WaitForExit(8000))
Check 'the desktop can be chosen' (Press 'Also put it on the desktop'); Check 'Install can be pressed' (Press 'Install') (Names); Start-Sleep -Milliseconds 400; Shot 'setup 2 works'
Check 'it gets ready, and says that all is off' ((Until 40 { Says 'Sekisho is ready' }) -and (Says 'Camera and microphone are off now*')) (Names); Shot 'setup 3 done'; Check 'the camera is off' (Off)
Check 'the program there is this file, without the mark of a download' ((Same $exe $setup) -and -not (Get-Item $exe -Stream Zone.Identifier -EA 0)); Check 'three files and no more' (@(Get-ChildItem $dir).Count -eq 3) (Names2)
$e = Get-ItemProperty $list; Check "Windows lists it: $($e.DisplayName) $($e.DisplayVersion)" ($e.DisplayName -eq 'Sekisho' -and $e.DisplayVersion -eq (Get-Item $exe).VersionInfo.ProductVersion -and $e.UninstallString -eq "`"$exe`" --uninstall")
Check 'it stands in the Start menu and on the desktop' (((New-Object -ComObject WScript.Shell).CreateShortcut($lnk).TargetPath -eq $exe) -and (Test-Path $desk)); $s = Svc; Check 'the service starts with Windows' ($s.StartMode -eq 'Auto' -and $s.State -eq 'Running' -and $s.PathName -like "*$G*") $s.PathName
Check 'Open Sekisho opens it' ((Press 'Open Sekisho') -and (Until 15 { (Win 'SekishoWindow') -ne 0 }) -and (Until 5 { $p.HasExited })); Start-Sleep 2; Shot 'setup 4 opened'

"-- somebody without rights"
$pw = (-join ((65..90) + (97..122) + (48..57) | Get-Random -Count 10 | % { [char]$_ })) + '!aA1'; net user guest2 $pw /add /y | Out-Null; $cred = New-Object Management.Automation.PSCredential 'guest2', (ConvertTo-SecureString $pw -AsPlainText -Force); md C:\g -Force | Out-Null; icacls C:\g /grant 'guest2:(OI)(CI)F' | Out-Null
@"
try { [IO.File]::WriteAllText('$dir\x.dll', 'x'); 'folder: written' } catch { 'folder: refused' }
foreach (`$f in '$exe', '$G', '$dir\Give everything back.cmd') { try { [IO.File]::OpenWrite(`$f).Close(); 'file: open' } catch { 'file: refused' } }
'stop: ' + ((sc.exe stop SekishoGate) -join ' ')
foreach (`$a in '--remove 0', '--install 0 1') { 'by hand: ' + (Start-Process '$exe' `$a -PassThru -Wait).ExitCode }
"@ | Set-Content C:\g\ask.ps1 -Encoding UTF8
Start-Process powershell -Credential $cred -WorkingDirectory C:\g -WindowStyle Hidden -Wait -ArgumentList '-NoProfile -ExecutionPolicy Bypass -Command "& C:\g\ask.ps1 *> C:\g\said.txt"'; $said = Get-Content C:\g\said.txt -EA 0
Check 'can neither write there nor stop the gate' (($said -contains 'folder: refused') -and @($said -eq 'file: refused').Count -eq 3 -and ($said -match '^stop: .*FAILED 5')) ($said -join ' | '); Check 'nor uninstall it past the question of Windows' (@($said -eq 'by hand: 11').Count -eq 2 -and (Off) -and (Test-Path $exe)) ($said -join ' | ')

"-- updates"
# An older one: the same programs with something behind their end.
function Older { Stop-Service SekishoGate -Force; $x = [IO.File]::ReadAllBytes($setup) + [byte[]](1, 2, 3); [IO.File]::WriteAllBytes($exe, $x); $x = [IO.File]::ReadAllBytes($G); [IO.File]::WriteAllBytes($G, $x + [byte[]](1, 2, 3)); Set-ItemProperty $list DisplayVersion '0.0.9'; Start-Service SekishoGate }
function Shut { $h = Win 'SekishoWindow'; if ($h -ne 0) { $null = [W]::PostMessage($h, 0x10, 1, 0); $null = Until 10 { -not (Get-Process sekisho -EA 0) } } }
$new = Get-FileHash $G; Shut; Older; md $own, $pics -Force | Out-Null; 'look=light' | Set-Content "$own\settings.txt"; 'x' | Set-Content "$own\used.txt"; 'made up' | Set-Content "$own\key.txt"; 'made up' | Set-Content "$pics\key.txt"; 'made up' | Set-Content "$pics\0123456789abcdef01234567.sekisho"
$null = Go $exe; $null = Until 15 { (Win 'SekishoWindow') -ne 0 }; $old = (Get-Process sekisho).Id; $null = & $G open camera 5; $null = Until 5 { -not (Off) }
$c = Quiet $setup '--quiet'; Check 'while the gate is open the hub does not cut anybody off' ($c -eq 10 -and -not (Off) -and (Get-Process -Id $old -EA 0)) $c; $null = & $G close; $null = Until 5 { Off }
$c = Quiet $setup '--quiet'; Check 'then it updates, with the window open' ($c -eq 0 -and (Same $exe $setup) -and (Get-FileHash $G).Hash -eq $new.Hash) "$c"; Check 'the window comes back, a new one' (Until 15 { $n = Get-Process sekisho -EA 0; $n -and $n.Id -ne $old -and (Win 'SekishoWindow') -ne 0 })
Check 'the camera stayed off, and the service runs' ((Off) -and (Svc).State -eq 'Running'); Check 'no old file is left' (@(Get-ChildItem $dir).Count -eq 3) (Names2); Check 'the desktop link and the settings stay' ((Test-Path $desk) -and (Get-Content "$own\settings.txt" -Raw) -match 'look=light'); Check 'the list has the new number' ((Get-ItemProperty $list).DisplayVersion -eq (Get-Item $setup).VersionInfo.ProductVersion)

# Somebody holds a file: a scanner, or a program that looks at it.
Shut; Older; $h = [IO.File]::Open($exe, 'Open', 'Read', 'Read'); $c = Quiet $setup '--quiet'; $h.Dispose(); Check 'the program is held: the old one stays and the gate goes on' ($c -eq 11 -and (Svc).State -eq 'Running' -and (Off) -and (& $G status) -match 'camera closed' -and -not (Same $exe $setup)) "$c, $(State)"
$h = [IO.File]::Open($G, 'Open', 'Read', 'Read'); $c = Quiet $setup '--quiet'; $h.Dispose(); Check 'the gate is held: the older gate goes on' ($c -eq 17 -and (Svc).State -eq 'Running' -and (Off) -and (& $G status) -match 'camera closed' -and (Get-FileHash $G).Hash -ne $new.Hash) "$c, $(State)"
# Another program has the gate's name during an update: everything stays closed, and it answers as soon as that one is gone.
Shut; Older; Stop-Service SekishoGate -Force; $pipe = $null; $null = Until 8 { $script:pipe = try { New-Object IO.Pipes.NamedPipeServerStream 'Sekisho-gate', 'InOut', 1 } catch { $null }; $script:pipe }; $pipe = $script:pipe; Check 'the name is taken' ([bool]$pipe); $c = Quiet $setup '--quiet'; Check 'somebody has its name during an update: it keeps running and all stays off' ($c -eq 18 -and (Svc).State -eq 'Running' -and (Off) -and (Same $exe $setup)) "$c, $(State), off $(Off)"; $pipe.Dispose(); Check 'it answers as soon as the name is free' (Until 10 { (& $G status) -match 'camera closed' }); $c = Quiet $setup '--quiet'; Check 'and the next try is fine' ($c -eq 0) $c
# Ended in the middle, at several moments.
foreach ($ms in 30, 60, 75, 90, 105, 120, 150) { $null = Shut; $p = Go $setup '--install 0 1'; Start-Sleep -Milliseconds $ms; $ran = -not $p.HasExited; if ($ran) { $p.Kill(); $p.WaitForExit() }; $s = (Svc).State
  $c = Quiet $setup '--quiet'; Check "ended after $ms ms$(if (-not $ran) { ' (it was done)' }), service $($s): the next try puts it right" ($c -eq 0 -and (Svc).State -eq 'Running' -and (Off) -and (Same $exe $setup) -and (Get-FileHash $G).Hash -eq $new.Hash -and @(Get-ChildItem $dir).Count -eq 3) "$c, $(State)" }

"-- uninstalling"
# Ended in the middle, then the way back by hand, and then again.
foreach ($ms in 20, 32, 44, 56) { $p = Go $exe '--remove 0'; Start-Sleep -Milliseconds $ms; $ran = -not $p.HasExited; if ($ran) { $p.Kill(); $p.WaitForExit() }; $s = (Svc).State; if (Test-Path "$dir\Give everything back.cmd") { cmd /c "`"$dir\Give everything back.cmd`" quiet" | Out-Null }
  Check "ended after $ms ms$(if (-not $ran) { ' (it was done)' }), service $($s): the way back by hand switches the camera on" (Until 8 { -not (Off) }) (State)
  $c = Quiet $setup '--quiet'; Check 'and installing again works after that' ($c -eq 0 -and (Until 5 { Off }) -and (Svc).StartMode -eq 'Auto') "$c, $(State), $((Svc).StartMode)" }
$null = Go $exe; $null = Until 15 { (Win 'SekishoWindow') -ne 0 }; md "$own\Problems" -Force | Out-Null; foreach ($f in 'problems.txt', 'problems.tmp', 'open.txt') { Set-Content "$own\Problems\$f" 'made up' }; $null = (Get-ItemProperty $list).QuietUninstallString -match '^"([^"]+)" (.*)$'; $c = Quiet $matches[1] $matches[2]
Check 'quietly, as the hub does, with its window open: all gone' ($c -eq 0 -and (Until 5 { Gone }) -and -not (Test-Path $desk)) "$c, $(State)"; Check 'the camera is on' (-not (Off)); Check 'the problem log goes too' (-not (Test-Path "$own\Problems")); Check 'settings, key and locked pictures stay' ((Test-Path "$own\settings.txt") -and (Test-Path "$own\key.txt") -and @(Get-ChildItem $pics).Count -eq 2)
$c = Quiet $setup '--quiet'; Check 'installed once more, not on the desktop' ($c -eq 0 -and (Off) -and -not (Test-Path $desk)) $c
md "$own\Problems" -Force | Out-Null; Set-Content "$own\Problems\problems.txt" 'made up'; Set-Content "$own\Problems\mine.txt" 'not of Sekisho'; $p = Go $exe '--uninstall'; Check 'the uninstaller opens' ((Until 15 { (Win) -ne 0 }) -and (Until 8 { Says 'Camera and microphone come back' })) (Names); Start-Sleep -Milliseconds 500; Shot 'setup 5 uninstall'
Check 'forgetting can be chosen' (Press 'Also forget my settings and the history'); Check 'Uninstall can be pressed' (Press 'Uninstall'); Check 'it says that it is gone' (Until 40 { Says 'Sekisho is gone' }) (Names); Shot 'setup 6 gone'
Check 'the camera is on again' (-not (Off)); $null = [W]::PostMessage((Win), 0x10, 0, 0); $null = $p.WaitForExit(8000); Check 'nothing of it is left' (Gone) (State); Check 'of the problem log only its own files go' (-not (Test-Path "$own\Problems\problems.txt") -and (Test-Path "$own\Problems\mine.txt")); Check 'the settings went, the key and the locked pictures stay' (-not (Test-Path "$own\settings.txt") -and -not (Test-Path "$own\used.txt") -and (Test-Path "$own\key.txt") -and @(Get-ChildItem $pics).Count -eq 2)
$x = @(Get-WinEvent -FilterHashtable @{ LogName = 'Application'; Id = 1000, 1001, 1002 } -EA 0 | ? { $_.Message -match 'sekisho' }); Check "no crash in Windows' own log" (-not $x) ($x | select -First 1 | % Message); Stop-Process -Id $cam.Id -Force -EA 0
"     $([int]$clock.Elapsed.TotalSeconds) s"; "$script:bad bad"; exit [int]($script:bad -gt 0)
