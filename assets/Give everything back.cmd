@echo off
rem Switches on again whatever Sekisho switched off. Works without Sekisho, with Windows' own tools only.
rem By hand instead: Device Manager, right-click the camera or the microphone, "Enable device".
net session >nul 2>&1
if errorlevel 1 (
  echo Windows asks for a yes, because switching devices on needs it.
  powershell -NoProfile -Command "Start-Process -Verb RunAs -FilePath '%~f0'"
  exit /b
)
sc config SekishoGate start= disabled >nul 2>&1
sc stop SekishoGate >nul 2>&1
powershell -NoProfile -Command "$s = Get-Service SekishoGate -EA 0; if ($s) { $s.WaitForStatus('Stopped', '00:00:20') }; $g = 'HKLM:\SOFTWARE\Sekisho\Gate'; $q = @((Get-ItemProperty $g -EA 0).Silenced | ? { $_ }); if ($q) { [array]::Reverse($q); $q | %% { Start-Service $_ -EA 0 }; Remove-ItemProperty $g -Name Silenced -EA 0 }; $k = 'HKLM:\SOFTWARE\Sekisho\Gate\Off'; $all = @((Get-Item $k -EA 0).Property); if (!$all) { 'Nothing is switched off by Sekisho.' }; foreach ($d in $all) { Enable-PnpDevice -InstanceId $d -Confirm:$false -EA 0; $p = Get-PnpDevice -InstanceId $d -EA 0; if ($p.Problem -eq 'CM_PROB_DISABLED') { 'STILL OFF  ' + $p.FriendlyName } else { 'on again   ' + $p.FriendlyName; Remove-ItemProperty -LiteralPath $k -Name $d -EA 0 } }"
echo.
echo Sekisho's gate is switched off now. Installing Sekisho again switches it on.
if not "%1"=="quiet" pause
