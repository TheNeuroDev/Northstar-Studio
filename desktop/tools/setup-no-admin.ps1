# Lets the Northstar gateway run WITHOUT administrator rights, so restarts and deploys need no admin prompt.
# Run once, in an administrator PowerShell (again any time: it repairs):
#   powershell -ExecutionPolicy Bypass -File C:\Northstar\Engine\tools\setup-no-admin.ps1              switch to no-admin
#   ... -WithAgent                                                                          also run setup-agent-user.ps1 first
#   ... -Undo                                                                               back to running as admin
# The gateway only needed admin for two things; this gives your account just those two, once:
#   1. listening on http://+:<port>/ (any host name, so tailscale serve and the laptop reach it): a Windows URL
#      reservation (netsh http urlacl) for your account
#   2. writing Code's house rules in %ProgramData%\opencode (mode.ps1 Get-OcConfigDir picks it when it can write
#      there): your account may change that folder. The agent user, when set up, still may only read it.
# Then the "Northstar Gateway" task runs at normal rights (RunLevel Limited), and your account may start, stop and
# change the Northstar tasks (the gateway's and the Code agent's), so deploy.ps1 and mode.ps1 work from a normal shell.
# Without the agent user (-WithAgent / tools\setup-agent-user.ps1) Code's agent runs as you and can change Northstar's
# files: Windows' wall around it only exists with the agent user.
# Ends by restarting the gateway and checking it answers; tools\uninstall.ps1 removes the URL reservation.
param([switch]$WithAgent, [switch]$Undo, [int]$Port = 1240)
$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot
. "$Root\llm-config.ps1"
if (-not ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'Run this in an administrator PowerShell (right-click PowerShell > Run as administrator).'
}
function Say($t) { Write-Output "  $t" }
$GwTask = 'Northstar Gateway'
$gt = Get-ScheduledTask -TaskName $GwTask -ErrorAction SilentlyContinue
if (-not $gt) { throw "No scheduled task '$GwTask': set it up first (docs/INSTALL.md step 7)." }
$owner = $gt.Principal.UserId; if ($owner -notmatch '\\') { $owner = "$env:COMPUTERNAME\$owner" }
$ownerSid = (New-Object Security.Principal.NTAccount($owner)).Translate([Security.Principal.SecurityIdentifier]).Value
Write-Output "Northstar owner: $owner"
$url = "http://+:$Port/"
$oc = "$env:ProgramData\opencode"

if ($WithAgent -and -not $Undo) {
    & powershell -NoProfile -ExecutionPolicy Bypass -File "$PSScriptRoot\setup-agent-user.ps1"
    if ($LASTEXITCODE -ne 0) { throw 'setup-agent-user.ps1 failed (see above); nothing else was changed.' }
}

# 1. URL reservation.
& netsh http delete urlacl url=$url 2>$null | Out-Null
if (-not $Undo) {
    $r = & netsh http add urlacl url=$url sddl="D:(A;;GX;;;$ownerSid)"
    if ($LASTEXITCODE -ne 0) { throw "could not reserve $url for ${owner}: $r" }
    Say "$owner may listen on $url"
} else { Say "removed the reservation of $url" }

# 2. Code's house rules folder.
if (-not (Test-Path -LiteralPath $oc)) { $null = Lock-OcSystemDir }   # llm-config.ps1: SYSTEM/Administrators change, users read
if (-not $Undo) { icacls $oc /grant "*${ownerSid}:(OI)(CI)M" /Q | Out-Null; Say "$owner may change $oc" }
else { icacls $oc /remove:g "*$ownerSid" /Q | Out-Null; Say "$owner may only read $oc again" }
if ($LASTEXITCODE) { throw "could not change the permissions of $oc" }

# 3. The tasks: the gateway's run level; your account may run, stop and change them.
$p = New-ScheduledTaskPrincipal -UserId $gt.Principal.UserId -LogonType $gt.Principal.LogonType -RunLevel $(if ($Undo) { 'Highest' } else { 'Limited' })
Set-ScheduledTask -TaskName $GwTask -Principal $p | Out-Null
Say "$GwTask runs $(if ($Undo) { 'as admin' } else { 'at normal rights' })"
$svc = New-Object -ComObject Schedule.Service; $svc.Connect()
foreach ($n in $GwTask, $AgentTask, $AgentTaskOwner) {
    try { $t = $svc.GetFolder('\').GetTask($n) } catch { continue }
    $sd = $t.GetSecurityDescriptor(4) -replace "\(A;[^)]*;;;$ownerSid\)", ''   # 4 = the access list only
    if (-not $Undo) { $sd += "(A;;FA;;;$ownerSid)" }
    $t.SetSecurityDescriptor($sd, 0)
    Say "$n`: $owner $(if ($Undo) { 'has the default rights again' } else { 'may run, stop and change it' })"
}

# 4. Restart the gateway and check it answers.
Stop-ScheduledTask -TaskName $GwTask -ErrorAction SilentlyContinue
Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -like '*gateway.ps1*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
Start-Sleep -Seconds 2
Start-ScheduledTask -TaskName $GwTask
$ok = $false
for ($i = 0; $i -lt 40 -and -not $ok; $i++) {
    Start-Sleep -Seconds 1
    try { $null = Invoke-RestMethod "http://127.0.0.1:$Port/gw/status" -TimeoutSec 3; $ok = $true } catch {}
}
if (-not $ok) { Write-Output "The gateway did not answer on port $Port. Read $Root\logs\gateway.log; run this again with -Undo to go back."; exit 1 }
# What it really runs with, not what the task says (Windows gives a "Limited" boot task full rights: tools\drop-admin.ps1).
$adm = $null; try { $adm = [bool](Invoke-RestMethod "http://127.0.0.1:$Port/gw/code/settings" -TimeoutSec 15).gwadmin } catch {}
if (-not $Undo -and $adm) { Write-Output "The gateway answers on port $Port but still has administrator rights. Read $Root\logs\gateway.log."; exit 1 }
Write-Output "ok: the gateway answers on port $Port, running $(if ($Undo) { 'as admin' } else { 'without admin rights' })"
