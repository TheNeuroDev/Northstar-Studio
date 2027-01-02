# Lets the Northstar gateway work WITHOUT administrator rights, so restarts and deploys need no admin prompt.
# When your account is an administrator Windows gives the gateway those rights all the same: it does that for every task
# that starts at boot without a stored password, although the task says Limited (seen on two computers, Dec 2026). The
# front door (northstar.exe) is started by the same task and has the same rights. So this asks the gateway what it really
# has, and ends with exit code 3 when that is administrator rights. Everything else it sets up is done then.
# Run once, in an administrator PowerShell (again any time: it repairs):
#   powershell -ExecutionPolicy Bypass -File C:\Northstar\Engine\tools\setup-no-admin.ps1              switch to no-admin
#   ... -WithAgent                                                                          also run setup-agent-user.ps1 first
#   ... -Undo                                                                               back to running as admin
#   ... -KeepRunning                                                                        only what came later: Code's folder and tasks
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
param([switch]$WithAgent, [switch]$Undo, [switch]$KeepRunning, [int]$Port = 1240)
$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot
. "$Root\llm-config.ps1"
if (-not ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'Run this in an administrator PowerShell (right-click PowerShell > Run as administrator).'
}
function Say($t) { Write-Output "  $t" }
# The last line and the exit code, from what the gateway says it has ($admin: true, false, or $null when it did not say).
function Get-RightsEnd($admin) {
    if ($null -eq $admin) { return @{ code = 1; text = "The gateway answers on port $Port but did not say which rights it has. Run this again." } }
    if ($Undo) { return $(if ($admin) { @{ code = 0; text = "ok: the gateway answers on port $Port, running as admin" } } else { @{ code = 1; text = "The gateway answers on port $Port but still runs without admin rights." } }) }
    if (-not $admin) { return @{ code = 0; text = "ok: the gateway answers on port $Port, running without admin rights" } }
    return @{ code = 3; text = "The gateway answers on port $Port, but Windows gave it administrator rights although its task asks for normal ones (docs/SECURITY.md, Gateway rights). Northstar works as before." }
}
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
# Gateways that are running (-KeepRunning: Code was just installed beside one) keep their port and are not restarted.
if (-not $KeepRunning) {
& netsh http delete urlacl url=$url 2>$null | Out-Null
if (-not $Undo) {
    $r = & netsh http add urlacl url=$url sddl="D:(A;;GX;;;$ownerSid)"
    if ($LASTEXITCODE -ne 0) { throw "could not reserve $url for ${owner}: $r" }
    Say "$owner may listen on $url"
} else { Say "removed the reservation of $url" }
}

# 2. Code's house rules folder.
if (-not (Test-Path -LiteralPath $oc)) { $null = Lock-OcSystemDir }   # llm-config.ps1: SYSTEM/Administrators change, users read
if (-not $Undo) { icacls $oc /grant "*${ownerSid}:(OI)(CI)M" /Q | Out-Null; Say "$owner may change $oc" }
else { icacls $oc /remove:g "*$ownerSid" /Q | Out-Null; Say "$owner may only read $oc again" }
if ($LASTEXITCODE) { throw "could not change the permissions of $oc" }

# 3. The tasks: the gateway's run level; your account may run, stop and change them.
if (-not $KeepRunning) {
    $p = New-ScheduledTaskPrincipal -UserId $gt.Principal.UserId -LogonType $gt.Principal.LogonType -RunLevel $(if ($Undo) { 'Highest' } else { 'Limited' })
    Set-ScheduledTask -TaskName $GwTask -Principal $p | Out-Null
    Say "$GwTask runs $(if ($Undo) { 'as admin' } else { 'at normal rights' })"
}
$svc = New-Object -ComObject Schedule.Service; $svc.Connect()
foreach ($n in $GwTask, $AgentTask, $AgentTaskOwner) {
    try { $t = $svc.GetFolder('\').GetTask($n) } catch { continue }
    $sd = $t.GetSecurityDescriptor(4) -replace "\(A;[^)]*;;;$ownerSid\)", ''   # 4 = the access list only
    if (-not $Undo) { $sd += "(A;;FA;;;$ownerSid)" }
    $t.SetSecurityDescriptor($sd, 0)
    Say "$n`: $owner $(if ($Undo) { 'has the default rights again' } else { 'may run, stop and change it' })"
}

if ($KeepRunning) { Write-Output "ok: $owner may use Code; the gateway was left running"; exit 0 }

# 4. Restart the gateway and check it answers.
Stop-ScheduledTask -TaskName $GwTask -ErrorAction SilentlyContinue
$old = @(Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -like '*gateway.ps1*' })
if ($old) { $old | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }; Start-Sleep -Seconds 2 }
for ($i = 0; $i -lt 440 -and @([Net.NetworkInformation.IPGlobalProperties]::GetIPGlobalProperties().GetActiveTcpListeners() | Where-Object { $_.Port -eq $Port }).Count; $i++) { Start-Sleep -Milliseconds 250 }   # the front door ends its engines first, and has the port until then
Start-ScheduledTask -TaskName $GwTask
$ok = $false; $since = Get-Date
while (-not $ok -and ((Get-Date) - $since).TotalSeconds -lt 60) {
    Start-Sleep -Milliseconds 200
    # Windows takes about 2 s to say no to a port nobody listens on; its own list of open ports is there at once.
    if (-not @([Net.NetworkInformation.IPGlobalProperties]::GetIPGlobalProperties().GetActiveTcpListeners() | Where-Object { $_.Port -eq $Port })) { continue }
    try { $null = Invoke-RestMethod "http://127.0.0.1:$Port/gw/status" -TimeoutSec 3; $ok = $true } catch { $ok = [int]$_.Exception.Response.StatusCode -in 401, 403 }   # 403: it answers, but only its own account. 401: its sign-in is on
}
if (-not $ok) { Write-Output "The gateway did not answer on port $Port. Read $Root\logs\gateway.log; run this again with -Undo to go back."; exit 1 }
$own = @{}; try { $own['X-Northstar-Program'] = [IO.File]::ReadAllText("$Root\secrets\program-key.txt").Trim() } catch {}   # there while the sign-in is on
$admin = $null; try { $h = Invoke-RestMethod "http://127.0.0.1:$Port/gw/health" -TimeoutSec 60 -Headers $own; if ($h.admin -is [bool]) { $admin = $h.admin } } catch {
    # It belongs to another account, so it doesn't tell this one. What starts at that account's sign-in with normal rights has
    # no others (the extra ones above come with starting at boot).
    if ([int]$_.Exception.Response.StatusCode -eq 403 -and "$($gt.Principal.LogonType)" -eq 'Interactive' -and -not $Undo) { $admin = $false }
}
$end = Get-RightsEnd $admin
Write-Output $end.text
exit $end.code
