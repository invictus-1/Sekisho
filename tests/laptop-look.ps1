# After laptop-new-parts.ps1: the locked pictures of that trial are put where Sekisho looks for them, the owner looks, and when the window is closed they go back.
# No camera, no microphone, no lock, no administrator rights. -Seconds is for the throwaway Windows. Plain letters only.
param([int]$Seconds = 1200)
$pics = [Environment]::GetFolderPath('MyPictures'); $place = if($pics -match '(?i)\\onedrive'){ "$env:USERPROFILE\Sekisho" } else { "$pics\Sekisho" }; $mine = "$env:LOCALAPPDATA\Sekisho"
$from = Get-ChildItem $PSScriptRoot -Directory -Filter 'locked pictures of the trial*' | sort LastWriteTime | Select-Object -Last 1
if(-not $from){ 'STOP: there are no pictures of a trial here. Nothing was changed.'; exit 2 }
if((Test-Path "$place\Locked") -or (Test-Path $mine) -or (Get-Process sekisho -EA 0)){ 'STOP: Sekisho is open or has pictures already. Nothing was changed.'; exit 2 }
$home_ = $from.FullName; $had = Test-Path $place; $null = New-Item -ItemType Directory -Force $place; Move-Item $home_ "$place\Locked" -EA Stop
try {
  $p = Start-Process "$PSScriptRoot\sekisho.exe" -PassThru
  ''; '>>> Press Pictures on the left and type the password of the trial. Look as long as you like, up to 20 minutes, then close the Sekisho window. This one puts everything back.'; ''
  $null = $p.WaitForExit($Seconds * 1000); if(-not $p.HasExited){ Stop-Process -Id $p.Id -Force; $null = $p.WaitForExit(5000) }
} finally {
  Move-Item "$place\Locked" $home_; if(-not $had -and -not (Get-ChildItem $place -Force)){ [IO.Directory]::Delete($place) }; if(Test-Path $mine){ Move-Item $mine "$PSScriptRoot\kept by the window $(Get-Date -Format HHmmss)" }
  if((Test-Path $home_) -and -not (Test-Path "$place\Locked") -and -not (Test-Path $mine)){ 'Everything is back in the folder of the trial.' } else { 'BAD: something was left behind.' }
}
