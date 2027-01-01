# Plays laptop-new-parts.ps1 through in the throwaway Windows, with the made-up camera and no microphone. Cases: normal, crash, stuck, cut (the script dies, only the task is left).
#   python Security/fast/box.py <tests/rehearse-new-parts.ps1> laptop-new-parts.ps1 sekisho-gate.exe sekisho-made-up.exe probe.exe fakecam.dll
if ($env:USERNAME -ne 'WDAGUtilityAccount') { 'Only in the throwaway Windows.'; exit 1 }
$C = 'C:\cam'; $id = '{5b0f6a52-7d1e-4c39-9a44-0c2b8f6e1d77}'; md $C -Force | Out-Null; Copy-Item C:\mine\* $C; Move-Item "$C\sekisho-made-up.exe" "$C\sekisho.exe"; icacls $C /grant '*S-1-1-0:(OI)(CI)RX' /T /Q | Out-Null
reg add "HKLM\SOFTWARE\Classes\CLSID\$id\InprocServer32" /ve /d "$C\fakecam.dll" /f | Out-Null; reg add "HKLM\SOFTWARE\Classes\CLSID\$id\InprocServer32" /v ThreadingModel /d Both /f | Out-Null
Start-Service Audiosrv; $cam = Start-Process "$C\probe.exe" 'dev 300' -PassThru -NoNewWindow -RedirectStandardOutput "$C\make.txt"; Start-Sleep 4; Get-Content "$C\make.txt"
foreach ($case in 'normal', 'crash', 'cut', 'stuck') {
  "==== $case"; powershell -NoProfile -ExecutionPolicy Bypass -File "$C\laptop-new-parts.ps1" -Name none -Rehearse $case
  if ($case -eq 'cut') { $d = Get-PnpDevice -Class Camera -PresentOnly; "left behind: camera $($d.Problem), service $((Get-Service SekishoGate).Status)"; $t = 'Sekisho trial - everything back on'; Start-ScheduledTask $t; for ($i = 0; $i -lt 60 -and (Get-PnpDevice -Class Camera -PresentOnly).Status -ne 'OK'; $i++) { Start-Sleep -Milliseconds 500 }
    "the task alone: camera $((Get-PnpDevice -Class Camera -PresentOnly).Status), service $((Get-Service SekishoGate).Status) $((Get-Service SekishoGate).StartType)"; Unregister-ScheduledTask $t -Confirm:$false; & "$C\sekisho-gate.exe" uninstall; Get-Process sekisho -EA 0 | Stop-Process -Force; if (Test-Path "$env:LOCALAPPDATA\Sekisho") { Move-Item "$env:LOCALAPPDATA\Sekisho" "$C\kept after the cut" }; $l = "$([Environment]::GetFolderPath('MyPictures'))\Sekisho\Locked"; if (Test-Path $l) { Move-Item $l "$C\locked after the cut" } }
}
Stop-Process -Id $cam.Id -Force -EA 0
