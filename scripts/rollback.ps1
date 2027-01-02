# Put a deploy backup back on the desktop and restart the gateway (over SSH, or directly when run on the desktop itself).
#
#   powershell -ExecutionPolicy Bypass -File scripts\rollback.ps1              # list the backups
#   powershell -ExecutionPolicy Bypass -File scripts\rollback.ps1 latest       # the newest backup
#   powershell -ExecutionPolicy Bypass -File scripts\rollback.ps1 deploy-20261206-101500 [-Yes]
#
# A backup holds the live files from just before that deploy (C:\Northstar\Engine\archive\deploy-<stamp>\):
# *.ps1, web\, gw\, tools\ scripts, audio\ scripts. Files a later deploy added are left in place.
# The current live files are saved first as deploy-<stamp>-before-rollback, so a rollback can be undone: give that name. "latest" never means one of those.
param([string]$Backup, [switch]$Yes)

$ErrorActionPreference = 'Stop'
$Northstar = . (Join-Path $PSScriptRoot 'northstar-config.ps1')
$DesktopHost = $Northstar.desktopSsh
$DR = $Northstar.desktopRoot   # the Northstar folder on the desktop (default C:\Northstar\Engine)
$Ssh = 'C:\Windows\System32\OpenSSH\ssh.exe'
$Local = [bool]$Northstar.desktopLocal   # running on the desktop itself: no SSH
function Remote($script) {
    $ErrorActionPreference = 'Continue'   # an error line of the other computer is only text here: with 'Stop' it would end this script half way
    $enc = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes("`$ProgressPreference='SilentlyContinue'; $script"))
    if ($Local) { & powershell -NoProfile -EncodedCommand $enc 2>$null | Where-Object { $_ -notmatch '#< CLIXML|<Objs' }; return }
    & $Ssh -o BatchMode=yes -o ConnectTimeout=8 $DesktopHost "powershell -NoProfile -EncodedCommand $enc" 2>$null |
        Where-Object { $_ -notmatch '#< CLIXML|<Objs' }
}

$list = @(Remote "Get-ChildItem $DR\archive -Directory -Filter 'deploy-*' | Sort-Object Name -Descending | ForEach-Object Name")
if (-not $Backup) { Write-Host 'Deploy backups on the host computer (newest first):'; $list | ForEach-Object { Write-Host "  $_" }; return }
if ($Backup -eq 'latest') { $Backup = $list | Where-Object { $_ -notlike '*-before-rollback' } | Select-Object -First 1 }
if ($Backup -notmatch '^deploy-[\w\-]+$' -or $Backup -notin $list) { throw "no backup named '$Backup' (run without arguments to list them)" }
if (-not $Yes) {
    $a = Read-Host "Put $Backup back on the live site and restart the gateway? (y/n)"
    if ($a -ne 'y') { Write-Host 'Nothing changed.'; return }
}
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
Remote @"
`$b = '$DR\archive\$Backup'; `$s = '$DR\archive\deploy-$stamp-before-rollback'
New-Item -ItemType Directory -Force "`$s\web", "`$s\gw", "`$s\tools", "`$s\audio", "`$s\skills" | Out-Null
Copy-Item $DR\*.ps1, $DR\DEPLOYED.txt `$s\ -ErrorAction SilentlyContinue
Copy-Item $DR\web\* "`$s\web\" -ErrorAction SilentlyContinue
Copy-Item $DR\gw\* "`$s\gw\" -ErrorAction SilentlyContinue
Get-ChildItem $DR\tools -File | Where-Object { `$_.Extension -in '.ps1', '.js', '.py' } | Copy-Item -Destination "`$s\tools\" -ErrorAction SilentlyContinue
Get-ChildItem $DR\audio -File | Copy-Item -Destination "`$s\audio\" -ErrorAction SilentlyContinue
Get-ChildItem $DR\skills -File -ErrorAction SilentlyContinue | Copy-Item -Destination "`$s\skills\" -ErrorAction SilentlyContinue
Get-ChildItem `$b -File -Filter *.ps1 | Copy-Item -Destination $DR\ -Force
foreach (`$d in 'web', 'gw', 'tools', 'audio', 'skills') { if (Test-Path "`$b\`$d") { Get-ChildItem "`$b\`$d" -File | Copy-Item -Destination "$DR\`$d\" -Force } }
[IO.File]::WriteAllText('$DR\DEPLOYED.txt', "rolled back to $Backup on `$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')`r`n(what was live before the rollback: `$s)`r`n")
Stop-ScheduledTask -TaskName 'Northstar Gateway'
Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { `$_.CommandLine -like '*gateway.ps1*' } | ForEach-Object { Stop-Process -Id `$_.ProcessId -Force }
Start-Sleep -Seconds 2
for (`$i = 0; `$i -lt 440 -and (Get-NetTCPConnection -LocalPort 1240 -State Listen -ErrorAction SilentlyContinue); `$i++) { Start-Sleep -Milliseconds 250 }   # the front door ends its engines first, and has the port until then
Start-ScheduledTask -TaskName 'Northstar Gateway'
for (`$i = 0; `$i -lt 30 -and -not (Get-NetTCPConnection -LocalPort 1240 -State Listen -ErrorAction SilentlyContinue); `$i++) { Start-Sleep -Seconds 1 }
"restored $Backup (to undo that: rollback.ps1 deploy-$stamp-before-rollback); gateway listening: " + [bool](Get-NetTCPConnection -LocalPort 1240 -State Listen -ErrorAction SilentlyContinue)
"@ | ForEach-Object { Write-Host $_ }
