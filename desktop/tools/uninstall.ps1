# Removes Northstar from this PC. Run in an administrator PowerShell:
#   powershell -ExecutionPolicy Bypass -File C:\AI\tools\uninstall.ps1            shows what it would remove, changes nothing
#   powershell -ExecutionPolicy Bypass -File C:\AI\tools\uninstall.ps1 -Yes       removes Northstar, KEEPS your files
#   ... -Yes -DeleteMyFiles                                                        also deletes your files (see below), for good
# Removes: the scheduled tasks named "Northstar ...", Northstar's processes, its tailscale serve entries (ports 443 and
# 8443), the NorthstarAgent user with its profile, rights and every folder permission it was given, OpenCode's
# Northstar config, the engine folder (programs, settings, secrets, logs) and the C:\AI link.
# "Your files" = Studio creations, Chats, Code projects, models (in the engine folder) and Code's chat history.
# Without -DeleteMyFiles they stay where they are, with normal Windows permissions again, and models are moved out of
# the engine folder first (to <Northstar folder>\models-kept). Not touched: programs Northstar didn't install
# (Tailscale, Syncthing, NVIDIA driver), and the laptop side (the repo, the launcher) if you use one.
param([switch]$Yes, [switch]$DeleteMyFiles)
$ErrorActionPreference = 'Continue'
$Root = Split-Path -Parent $PSScriptRoot
. "$Root\llm-config.ps1"
if (-not ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'Run this in an administrator PowerShell.'
}
$paths = Get-NorthstarPaths
$sb = Get-AgentSandbox
$eng = (Get-Item -LiteralPath $NorthstarRoot).FullName; $t = (Get-Item -LiteralPath $NorthstarRoot).Target; if ($t) { $eng = @($t)[0] }
$link = if ($t) { (Get-Item -LiteralPath $NorthstarRoot).FullName } else { $null }
$home2 = Split-Path $eng   # the folder that holds engine, Studio, Chats, Code (C:\Northstar), when they share one
$mine = @($paths.studio, $paths.chats, $paths.code)
$tasks = @(Get-ScheduledTask -ErrorAction SilentlyContinue | Where-Object { $_.TaskName -like 'Northstar*' })
$ocCfg = Join-Path $env:USERPROFILE '.config\opencode'
$ocOurs = (Test-Path -LiteralPath "$ocCfg\northstar-rules.md") -or ((Test-Path -LiteralPath "$ocCfg\AGENTS.md") -and (Select-String -LiteralPath "$ocCfg\AGENTS.md" -Pattern '^# Northstar Code rules' -Quiet))
$ocSys = "$env:ProgramData\opencode"   # OpenCode 2's system settings: Northstar's when it holds its house rules
$ocSysOurs = Test-Path -LiteralPath "$ocSys\northstar-rules.md"

Write-Output 'Northstar uninstall'
Write-Output "  scheduled tasks: $(if ($tasks) { ($tasks.TaskName) -join ', ' } else { 'none' })"
Write-Output "  agent user: $(if ($sb) { "$($sb['user']) (+ its profile, rights, $(@($sb['denied']).Count) folder denies, $(@($sb['granted']).Count) extra folders)" } elseif (Get-LocalUser $AgentUser -ErrorAction SilentlyContinue) { $AgentUser } else { 'none' })"
Write-Output "  tailscale serve: ports 443 and 8443 (if Northstar's)"
Write-Output "  engine folder: $eng$(if ($link) { " and the link $link" })"
$ocList = @(); if ($ocOurs) { $ocList += $ocCfg }; if ($ocSysOurs) { $ocList += $ocSys }
Write-Output "  OpenCode config: $(if ($ocList) { $ocList -join ', ' } else { 'none of Northstar''s' })"
if ($DeleteMyFiles) { Write-Output "  YOUR FILES, DELETED FOR GOOD: $($mine -join ', '), models, Code chat history$(if ((Test-Path $home2) -and $home2.Length -gt 3) { ", and then $home2 if empty" })" }
else { Write-Output "  your files are KEPT: $($mine -join ', '); models move to $home2\models-kept" }
if (-not $Yes) { Write-Output 'Nothing changed. Run again with -Yes to remove it.'; exit 0 }

# Stop everything.
foreach ($x in $tasks) { Stop-ScheduledTask -TaskName $x.TaskName -ErrorAction SilentlyContinue }
foreach ($n in 'opencode', 'northstar-gate', 'llama-server', 'sd-server') { Get-Process $n -ErrorAction SilentlyContinue | Stop-Process -Force }
Get-CimInstance Win32_Process -Filter "Name='python.exe' OR Name='uv.exe'" | Where-Object { $_.ExecutablePath -like "$eng\*" -or $_.CommandLine -like "*$eng*" -or $_.CommandLine -like '*C:\AI\*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
foreach ($x in $tasks) { Unregister-ScheduledTask -TaskName $x.TaskName -Confirm:$false; Write-Output "removed task $($x.TaskName)" }

# tailscale serve: only entries that point at Northstar's ports.
$ts = "${env:ProgramFiles}\Tailscale\tailscale.exe"
if (Test-Path $ts) {
    $st = (& $ts serve status 2>$null | Out-String)
    if ($st -match '127\.0\.0\.1:1240') { & $ts serve --https=443 off 2>$null | Out-Null; Write-Output 'removed tailscale serve :443' }
    if ($st -match '127\.0\.0\.1:4097') { & $ts serve --https=8443 off 2>$null | Out-Null; Write-Output 'removed tailscale serve :8443' }
}
Get-NetFirewallRule -DisplayName 'Northstar*' -ErrorAction SilentlyContinue | Remove-NetFirewallRule

# The agent user.
$u = Get-LocalUser $AgentUser -ErrorAction SilentlyContinue
if ($u) {
    $sid = $u.SID.Value
    foreach ($d in @(@($sb['denied']) + @($sb['granted'] | ForEach-Object { $_['path'] }))) { if ($d -and (Test-Path -LiteralPath $d)) { icacls $d /remove "*$sid" /C /Q 2>$null | Out-Null } }
    . "$PSScriptRoot\agent-lsa.ps1"; [void][NsLsa]::Set($sid, 'SeBatchLogonRight', $false)
    Get-CimInstance Win32_UserProfile | Where-Object SID -eq $sid | Remove-CimInstance -ErrorAction SilentlyContinue   # its profile folder
    Remove-LocalUser -SID $sid
    Remove-ItemProperty -Path 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon\SpecialAccounts\UserList' -Name $AgentUser -ErrorAction SilentlyContinue
    Write-Output "removed user $AgentUser"
}

# Files.
$ocData = Join-Path $env:USERPROFILE '.local\share\opencode'
if ($ocOurs) { Remove-Item -LiteralPath $ocCfg -Recurse -Force; Write-Output "removed $ocCfg" }
if ($ocSysOurs) { Remove-Item -LiteralPath $ocSys -Recurse -Force; Write-Output "removed $ocSys" }
if ($DeleteMyFiles) {
    foreach ($d in $mine + @($ocData)) { if ($d -and (Test-Path -LiteralPath $d)) { cmd /c rmdir /s /q "`"$d`""; Write-Output "deleted $d" } }
} else {
    if (Test-Path -LiteralPath "$eng\models") { Move-Item -LiteralPath "$eng\models" "$home2\models-kept" -ErrorAction SilentlyContinue; Write-Output "models kept in $home2\models-kept" }
    if (Test-Path -LiteralPath "$eng\image-models") { Move-Item -LiteralPath "$eng\image-models" "$home2\models-kept\image-models" -ErrorAction SilentlyContinue }
    if (Test-Path -LiteralPath "$eng\agent\home\data\opencode") { Move-Item -LiteralPath "$eng\agent\home\data\opencode" "$home2\code-chats-kept" -ErrorAction SilentlyContinue; Write-Output "Code chat history kept in $home2\code-chats-kept" }
}
if ($link) { cmd /c rmdir "`"$link`""; Write-Output "removed link $link" }   # rmdir without /s removes only the link
if (Test-Path -LiteralPath $eng) { cmd /c rmdir /s /q "`"$eng`""; Write-Output "deleted $eng" }
# What is left gets normal Windows permissions again (setup-agent-user.ps1 had locked it).
foreach ($d in @($home2) + $mine) {
    if ($d -and (Test-Path -LiteralPath $d)) { icacls $d /reset /T /C /Q 2>$null | Out-Null; icacls $d /inheritance:e /Q 2>$null | Out-Null }
}
if ($DeleteMyFiles -and $home2.Length -gt 3 -and (Test-Path -LiteralPath $home2) -and -not @(Get-ChildItem -LiteralPath $home2 -Force).Count) { Remove-Item -LiteralPath $home2; Write-Output "deleted $home2" }
Write-Output 'Northstar is removed.'
