# Trial, no test: what Windows' own camera rules stop, with the made-up camera. Throwaway Windows only, it changes rules.
#   python Security/fast/box.py 関所/tests/rules-trial.ps1 probe.exe fakecam.dll
if ($env:USERNAME -ne 'WDAGUtilityAccount') { 'Only in the throwaway Windows.'; exit 1 }
$ErrorActionPreference='Continue'; $P='C:\mine\probe.exe'; $id='{5b0f6a52-7d1e-4c39-9a44-0c2b8f6e1d77}'
"who: $(whoami); administrator: $(([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole('Administrators')); Windows $([Environment]::OSVersion.Version)"
Get-Service FrameServer,FrameServerMonitor,camsvc -EA SilentlyContinue | % { "$($_.Name) $($_.Status) $($_.StartType)" }
md C:\cam -Force | Out-Null; copy C:\mine\* C:\cam; icacls C:\cam /grant '*S-1-1-0:(OI)(CI)RX' /T /Q | Out-Null; $P='C:\cam\probe.exe'
reg add "HKLM\SOFTWARE\Classes\CLSID\$id\InprocServer32" /ve /d C:\cam\fakecam.dll /f | Out-Null; reg add "HKLM\SOFTWARE\Classes\CLSID\$id\InprocServer32" /v ThreadingModel /d Both /f | Out-Null
$cs='SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\webcam'
foreach($h in "HKLM:\$cs","HKCU:\$cs","HKCU:\$cs\NonPackaged"){ "before $h : [" + (Get-ItemProperty $h -EA SilentlyContinue).Value + "]" }
"policies: " + ((Get-ItemProperty 'HKLM:\SOFTWARE\Policies\Microsoft\Camera' -EA SilentlyContinue | Out-String).Trim()) + " | " + ((Get-Item 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\AppPrivacy' -EA SilentlyContinue).Property -join ',')
foreach($h in "HKLM:\$cs","HKCU:\$cs","HKCU:\$cs\NonPackaged"){ New-Item $h -Force -EA SilentlyContinue | Out-Null; try { Set-ItemProperty $h Value Allow -EA Stop } catch { "could not set $h : $_" } }
Restart-Service camsvc -Force -EA SilentlyContinue; Start-Sleep 1
foreach($h in "HKLM:\$cs","HKCU:\$cs","HKCU:\$cs\NonPackaged"){ "now $h : [" + (Get-ItemProperty $h -EA SilentlyContinue).Value + "]" }
$mk = Start-Process $P 'make 170' -PassThru -NoNewWindow -RedirectStandardOutput C:\cam\make.txt
for($i=0;$i -lt 40 -and (Get-Content C:\cam\make.txt -Raw -EA SilentlyContinue) -notmatch 'camera (NOT )?made';$i++){ Start-Sleep -Milliseconds 250 }; Get-Content C:\cam\make.txt
if((Get-Content C:\cam\make.txt -Raw -EA 0) -notmatch "camera made"){ foreach($l in 'Microsoft-Windows-MF-FrameServer/Camera_FrameServer','System','Application','Microsoft-Windows-Kernel-PnP/Configuration'){ "log $l"; Get-WinEvent -LogName $l -MaxEvents 60 -EA SilentlyContinue | ? { $_.TimeCreated -gt (Get-Date).AddMinutes(-1) -and ($l -notin 'System','Application' -or $_.LevelDisplayName -in 'Error','Warning') } | Select-Object -First 12 | % { "  $($_.Id) $(($_.Message -replace '\s+',' '))" } }
Get-Service FrameServer,FrameServerMonitor | % { "$($_.Name) $($_.Status)" }; foreach($s in 'FrameServer','FrameServerMonitor'){ try { Start-Service $s -EA Stop; "$s starts" } catch { "$s : $($_.Exception.Message) $($_.Exception.InnerException.InnerException.Message)" } }
"as SYSTEM:"; schtasks /create /tn mk /ru SYSTEM /sc once /st 23:59 /f /tr 'cmd /c C:\cam\probe.exe make 1 > C:\cam\mk.txt 2>&1' | Out-Null; schtasks /run /tn mk | Out-Null; Start-Sleep 6; Get-Content C:\cam\mk.txt -EA 0
"STOP: no made-up camera. ended=$($mk.HasExited) code=$($mk.ExitCode)"; if(-not $mk.HasExited){ Stop-Process -Id $mk.Id }; exit }
Get-PnpDevice -Class Camera -EA SilentlyContinue | % { "device: $($_.Status) $($_.FriendlyName) $($_.InstanceId)" }
"-- 1 alone"; & $P read 0 2 'exclusive, alone'
"-- 2 both at once"; $w = Start-Process $P 'watch 9' -PassThru -NoNewWindow -RedirectStandardOutput C:\cam\watch.txt
$a = Start-Process $P 'read 0 5 exclusive-holder' -PassThru -NoNewWindow -RedirectStandardOutput C:\cam\a.txt; "holder is program $($a.Id)"; Start-Sleep -Milliseconds 1500
& $P read 1 1 'second program, sharing'; & $P read 0 1 'second program, exclusive'; $a.WaitForExit(); Get-Content C:\cam\a.txt; $w.WaitForExit(12000) | Out-Null; Get-Content C:\cam\watch.txt | Select-Object -First 14
"-- logs"; Get-WinEvent -ListLog '*Privacy-Audit*' -Force -EA SilentlyContinue | % { "$($_.LogName) on=$($_.IsEnabled) n=$($_.RecordCount)" }
$k='HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\webcam'; Get-ChildItem $k -Recurse -EA SilentlyContinue | % { "$($_.PSChildName): " + (($_.Property | % { "$_=" + (Get-ItemProperty $_.PSPath -EA 0 ) }) -join ';').Substring(0,0) + ($_.Property -join ',') }
"== RULES"
wevtutil sl 'Microsoft-Windows-Privacy-Auditing/Operational' /e:true /q:true 2>&1
$pol='HKLM:\SOFTWARE\Policies\Microsoft\Windows\AppPrivacy'; $camp='HKLM:\SOFTWARE\Policies\Microsoft\Camera'
function rules($h){ if(Test-Path $pol){ Remove-Item $pol -Recurse -Force }; if($h.Count){ New-Item $pol -Force | Out-Null; foreach($k in $h.Keys){ New-ItemProperty $pol $k -Value $h[$k] -PropertyType DWord -Force | Out-Null } }; Start-Sleep -Milliseconds 700 }
function signed(){ Remove-Item C:\cam\r.txt -EA 0; $p = Start-Process rundll32.exe 'C:\cam\fakecam.dll,Read C:\cam\r.txt' -PassThru; if(-not $p.WaitForExit(9000)){ Stop-Process -Id $p.Id; 'hangs' }; Get-Content C:\cam\r.txt -EA 0 }
function system(){ Remove-Item C:\cam\s.txt -EA 0; schtasks /create /tn camsys /ru SYSTEM /sc once /st 23:59 /f /tr 'cmd /c C:\cam\probe.exe read 1 1 SYSTEM > C:\cam\s.txt 2>&1' | Out-Null; schtasks /run /tn camsys | Out-Null; for($i=0;$i -lt 24 -and -not (Get-Content C:\cam\s.txt -EA 0);$i++){ Start-Sleep -Milliseconds 300 }; Get-Content C:\cam\s.txt -EA 0 }
function all($t){ "-- $t"; & $P read 1 1 '  our kind, unsigned'; "  Microsoft's signed rundll32: $(signed)"; "  $(system)" }
all 'no rules'
rules @{LetAppsAccessCamera=2}; all 'deny all'
rules @{LetAppsAccessCamera=2;LetAppsAccessCamera_ForceAllowUnsigned=1}; all 'deny all, allow unsigned'
rules @{LetAppsAccessCamera_ForceDenyUnsigned=1}; all 'deny unsigned only'
rules @{}
"-- rule set while a program is reading"; $a = Start-Process $P 'read 1 5 running-one' -PassThru -NoNewWindow -RedirectStandardOutput C:\cam\a.txt; Start-Sleep 2; rules @{LetAppsAccessCamera=2}; $a.WaitForExit(9000) | Out-Null; Get-Content C:\cam\a.txt; rules @{}
"-- AllowCamera=0"; New-Item $camp -Force | Out-Null; New-ItemProperty $camp AllowCamera -Value 0 -PropertyType DWord -Force | Out-Null; Start-Sleep 1; & $P read 1 1 '  unsigned'; "  $(system)"; Remove-Item $camp -Recurse -Force; Start-Sleep 1; & $P read 1 1 '  rule gone again'
"-- the person's own switch off"; $np="$k\NonPackaged"; New-Item $np -Force | Out-Null; $old=(Get-ItemProperty $np -EA 0).Value; Set-ItemProperty $np Value Deny; Start-Sleep 1; & $P read 1 1 '  unsigned'; Set-ItemProperty $np Value Allow; Start-Sleep 1; & $P read 1 1 '  switched back by an ordinary program'
"-- device off while a program is reading"; $c=(Get-PnpDevice -Class Camera -EA 0 | Select-Object -First 1).InstanceId; "  $c"; if(-not $c){ "STOP: no device found"; Get-PnpDevice | ? { $_.FriendlyName -match "Made-up" -or $_.InstanceId -match "VCAM" } | % { "$($_.Class) $($_.Status) $($_.InstanceId)" }; if(-not $mk.HasExited){ Stop-Process -Id $mk.Id }; exit }
$a = Start-Process $P 'read 1 6 running-one' -PassThru -NoNewWindow -RedirectStandardOutput C:\cam\a.txt; Start-Sleep 2; $t=[Diagnostics.Stopwatch]::StartNew(); pnputil /disable-device "$c" | Select-Object -Last 2; "  took $($t.ElapsedMilliseconds) ms"; $a.WaitForExit(9000) | Out-Null; Get-Content C:\cam\a.txt
& $P read 1 1 '  after that'; "  state: $((Get-PnpDevice -InstanceId $c -EA 0).Status)"
runas /trustlevel:0x20000 "cmd /c pnputil /enable-device \`"$c\`" > C:\out\low.txt 2>&1" | Out-Null; Start-Sleep 2; "  without administrator rights: $(Get-Content C:\out\low.txt -EA 0)"
pnputil /enable-device "$c" | Select-Object -Last 1; Start-Sleep 1; & $P read 1 1 '  on again'
"-- events"; foreach($l in 'Microsoft-Windows-Privacy-Auditing/Operational','Microsoft-Windows-MF-FrameServer/Camera_FrameServer'){ $e = Get-WinEvent -LogName $l -MaxEvents 300 -EA SilentlyContinue; "$l : $(@($e).Count)"; $e | Group-Object Id | % { "  id $($_.Name) x$($_.Count): " + (($_.Group[0].Message -replace '\s+',' ') + ' | ' + ((([xml]$_.Group[0].ToXml()).Event.EventData.Data | % { "$($_.Name)=$($_.'#text')" }) -join '; ')) } }
if(-not $mk.HasExited){ Stop-Process -Id $mk.Id }
