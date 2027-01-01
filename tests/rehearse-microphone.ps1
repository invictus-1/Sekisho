# Rehearses laptop-microphone.ps1 with pretend devices: nothing real is touched. Lies beside it, with probe.exe (tests/camera).
# Cases: normal crash stuck nostop restart missing shared notask. Example: powershell -File rehearse-microphone.ps1 crash 1   (1 = with -Cut)
param($case,$cut)
$global:flag=0; $global:aud='Running'
$global:st='OK'; $global:tk=$false; $global:tries=0
$m=[pscustomobject]@{Class='AudioEndpoint';FriendlyName='Mic Array (Pretend)';Status='OK';InstanceId='SWD\{0.0.1.0}m'}; $s=[pscustomobject]@{Class='AudioEndpoint';FriendlyName='Speakers';Status='OK';InstanceId='SWD\{0.0.0.0}s'}
function Get-PnpDevice { param($Class,$InstanceId,[switch]$PresentOnly,$EA) if($Class){ if($case -ne 'missing'){ $m }; $s } elseif($InstanceId -eq 'SW\X&MIC\1'){ [pscustomobject]@{Class='MEDIA';FriendlyName='PretendMic';Status=$global:st;InstanceId=$InstanceId} } else { $s } }
function Get-PnpDeviceProperty { param($InstanceId,$KeyName,$EA) [pscustomobject]@{Data= if($KeyName -match 'Reboot'){ $case -eq 'restart' } elseif($InstanceId -match '1\.0' -or $case -eq 'shared'){'SW\X&MIC\1'}else{'SW\SPK\1'}} }
function switch-off { Write-Host "CALL off, sound $global:aud, listeners $($null -ne $a)"; $global:flag=1; if($global:aud -eq 'Running' -and $null -ne $a){ 'answer 23' } else { $global:st='Error'; 'answer 0' }; if($case -eq 'crash' -and $null -ne $a){ throw 'made-up crash' } }
function New-ScheduledTaskTrigger { 't' }; function New-ScheduledTaskAction { param($Execute,$Argument) "$Execute $Argument" }; function New-ScheduledTaskSettingsSet { 's' }
function Register-ScheduledTask { [CmdletBinding()]param($TaskName,$Trigger,$User,$RunLevel,[switch]$Force,$Action,$Settings) if($case -eq 'notask'){ throw 'no task' }; $global:tk=$true; Write-Host "TASK $Action" }
function Unregister-ScheduledTask { param($TaskName,[switch]$Confirm,$EA) $global:tk=$false }
function Get-ScheduledTask { param($TaskName,$EA) if($global:tk){ 1 } }
function Enable-PnpDevice { [CmdletBinding()]param($InstanceId,$Confirm) Write-Host "CALL enable, sound $global:aud"; $global:tries++; if($case -ne 'stuck'){ $global:st='OK'; $global:flag=0 } }
function Get-ItemProperty { param($Path,$EA) if("$Path" -match '\\Enum\\'){ [pscustomobject]@{ConfigFlags=$global:flag} } }
function Get-Service { param($Name) [pscustomobject]@{Status=$global:aud;DependentServices=@([pscustomobject]@{Name='Hangs';Status='Running'},[pscustomobject]@{Name='Sleeps';Status='Stopped'})} }
function Stop-Service { [CmdletBinding()]param($Name,[switch]$Force) $global:aud='Stopped'; if($case -eq 'nostop'){ throw 'made-up: stopping broke' } }
function Start-Service { [CmdletBinding()]param($Name) Write-Host "START $Name"; if($Name -eq 'Audiosrv'){ $global:aud='Running' } }
. "$PSScriptRoot\laptop-microphone.ps1" -Name 'Mic Array (Pretend)' -Cut:([bool]$cut)
"END state=$global:st task=$global:tk tries=$global:tries flag=$global:flag sound=$global:aud"
