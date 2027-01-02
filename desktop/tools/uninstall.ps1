# Removes Northstar from this PC. Run in an administrator PowerShell:
#   powershell -ExecutionPolicy Bypass -File C:\Northstar\Engine\tools\uninstall.ps1        shows what it would remove, then asks
#   ... -Yes                                                                   removes Northstar without asking, KEEPS your files
#   ... -Yes -DeleteMyFiles                                                    also deletes your files (see below), for good
#   ... -Plan                                                                  only shows the plan, changes nothing
# Run without -Yes from a script (no console to ask in) it only shows the plan.
# Removes: Northstar's scheduled tasks ("Northstar ..."), its processes, its tailscale serve entries (only those that
# point at Northstar's ports), its firewall rules, the NorthstarAgent user with its profile, rights and every folder
# permission it was given, OpenCode's Northstar settings (%ProgramData%\opencode and the user's own, when they are
# Northstar's), the engine folder (programs, settings, secrets, logs) and an older setup's C:\AI link, the install files in
# %LOCALAPPDATA%\Northstar\Setup (get.ps1 puts them there), the test kit in %TEMP%,
# the voice engine's model download in the user's Hugging Face cache, and the launcher's Desktop/Start menu shortcuts.
# "Your files" = Studio creations, Chats, the store in Data, Code projects, models (in the engine folder) and Code's chat history.
# Without -DeleteMyFiles they stay where they are, with normal Windows permissions again, and models are moved out of
# the engine folder first (to <Northstar folder>\models-kept). Not touched: programs Northstar didn't install
# (Tailscale, NVIDIA driver, Python, Bun), other experiments next to it, and the repo itself.
# Safe to run again if it stopped half way (it works without the engine folder too). Log: %TEMP%\northstar-uninstall-*.log
# -Root <engine folder>: where Northstar is, for a copy of this script run from outside it (the Manage sheet's
# Uninstall button runs one from %TEMP%, so this script is not inside the folder it deletes). Default: this script's.
# Double-click Uninstall.cmd in the repo to run it as administrator.
# -For <account>: from Uninstall.cmd, who asked. Only used when no gateway task says whose Northstar this is.
param([switch]$Yes, [switch]$DeleteMyFiles, [switch]$Plan, [string]$Root, [string]$For)
$ErrorActionPreference = 'Continue'
Set-Location -LiteralPath $env:TEMP   # a shell sitting inside the engine folder would stop it from being deleted

# Where things are. From the engine's own settings when they are still there, otherwise the documented defaults.
# The installed engine folder when this script doesn't run from inside it: the folder the "Northstar Gateway" task
# starts gateway.ps1 from (install.ps1 -Folder can put it anywhere), else an older setup's C:\AI (Northstar's files,
# or its link to C:\Northstar\Engine), else the default C:\Northstar\Engine.
function Find-Engine {
    $arg = [string](@((Get-ScheduledTask -TaskName 'Northstar Gateway' -ErrorAction SilentlyContinue).Actions) | Select-Object -First 1).Arguments
    if ($arg -match '-File\s+"?([A-Za-z]:\\[^"]*?)\\gateway\.ps1') { return $Matches[1] }
    $ai = Get-Item -LiteralPath 'C:\AI' -ErrorAction SilentlyContinue
    if ($ai -and ((Test-Path -LiteralPath 'C:\AI\gateway.ps1') -or ([string]@($ai.Target)[0]).TrimEnd('\') -eq 'C:\Northstar\Engine')) { return 'C:\AI' }
    return 'C:\Northstar\Engine'
}
if (-not $Root) {
    $Root = Split-Path -Parent $PSScriptRoot
    # Run from the repo (Uninstall.cmd): the repo's desktop folder is not the installed engine, so find that instead.
    if (Test-Path -LiteralPath (Join-Path (Split-Path -Parent $Root) 'Install.cmd')) { $Root = Find-Engine }
}
if (Test-Path -LiteralPath "$Root\llm-config.ps1") { . "$Root\llm-config.ps1"; $paths = Get-NorthstarPaths; $sb = Get-AgentSandbox }
else {
    $NorthstarRoot = Find-Engine
    $AgentUser = 'NorthstarAgent'; $sb = $null
    $paths = [ordered]@{ code = 'C:\Northstar\Code'; studio = 'C:\Northstar\Studio'; chats = 'C:\Northstar\Chats'; data = 'C:\Northstar\Data' }
}
$engItem = Get-Item -LiteralPath $NorthstarRoot -ErrorAction SilentlyContinue
$eng = $null; $link = $null
if ($engItem) { $t = $engItem.Target; if ($t) { $eng = @($t)[0]; $link = $engItem.FullName } else { $eng = $engItem.FullName } }
elseif (Test-Path -LiteralPath 'C:\Northstar\Engine') { $eng = 'C:\Northstar\Engine' }
# The folder that holds the engine, Studio, Chats and Code: the engine folder's parent, else Studio's. Never a drive root:
# a plain C:\AI folder (not a link to C:\Northstar\Engine) has C:\ as its parent, and the steps below reset permissions
# on this folder's whole tree (and delete it when it is empty). $null when both are at a drive root.
function Test-DriveRoot($p) { $p = [string]$p; -not $p -or [IO.Path]::GetPathRoot($p).TrimEnd('\', '/') -eq $p.TrimEnd('\', '/') }
$home2 = @($(if ($eng) { Split-Path $eng }), (Split-Path $paths.studio)) | Where-Object { -not (Test-DriveRoot $_) } | Select-Object -First 1
$mine = @($paths.studio, $paths.chats, $paths.data, $paths.code)
$tasks = @(Get-ScheduledTask -ErrorAction SilentlyContinue | Where-Object { $_.TaskName -like 'Northstar*' })
$fw = @(Get-NetFirewallRule -DisplayName 'Northstar*' -ErrorAction SilentlyContinue)
# Northstar belongs to the account its task runs as. An administrator can be removing it for someone else (their password
# typed in after Uninstall.cmd asked): then that account's folders count, not the administrator's.
$who = @{ me = $true; profile = $env:USERPROFILE; local = $env:LOCALAPPDATA; roaming = $env:APPDATA; desktop = [Environment]::GetFolderPath('Desktop') }
$own = [string]($tasks | Where-Object { $_.TaskName -eq 'Northstar Gateway' } | Select-Object -First 1).Principal.UserId; if (-not $own) { $own = $For }
if ($own -and (Test-Path -LiteralPath "$PSScriptRoot\person.ps1")) { . "$PSScriptRoot\person.ps1"; try { $who = Get-Person $own } catch { Write-Output "note: no folders found for $own, so this account's are used" } }
$ocCfg = Join-Path $who.profile '.config\opencode'
$ocOurs = (Test-Path -LiteralPath "$ocCfg\northstar-rules.md") -or ((Test-Path -LiteralPath "$ocCfg\AGENTS.md") -and (Select-String -LiteralPath "$ocCfg\AGENTS.md" -Pattern '^# Northstar Code rules' -Quiet))
# OpenCode 2's system settings. OpenCode only reads them from %ProgramData%\opencode (that is why they can't live in
# the Northstar folder) and Northstar locks the folder to administrators so no project can override them. They are
# Northstar's when its house rules or its plugins are in there; anything else there belongs to someone else.
$ocSys = "$env:ProgramData\opencode"
$ocSysOurs = (Test-Path -LiteralPath "$ocSys\northstar-rules.md") -or [bool](Get-ChildItem -LiteralPath "$ocSys\plugins" -Filter 'northstar-*.js' -ErrorAction SilentlyContinue)
$setup = "$($who.local)\Northstar\Setup"   # what the install line downloaded (get.ps1)
$e2e = Join-Path $env:TEMP 'northstar-e2e'   # the page tests' browser kit (tests\run.ps1)
$ocData = Join-Path $who.profile '.local\share\opencode'   # Code's chat history when the agent runs as you
# The voice engine (Chatterbox) downloads its model into the user's Hugging Face cache, not the engine folder.
$hf = if ($env:HF_HOME -and $who.me) { "$env:HF_HOME\hub" } else { Join-Path $who.profile '.cache\huggingface\hub' }
$hfOurs = @(Get-ChildItem -LiteralPath $hf -Directory -Filter 'models--ResembleAI--chatterbox*' -ErrorAction SilentlyContinue)
# Desktop / Start menu shortcuts into Northstar: the launcher's (they start NorthstarLauncher.pyw), the installer's
# (Explorer opening the page at 127.0.0.1:1240) and any that point
# into the engine folder. Shortcuts to your files stay, unless the files are deleted (checked at the end).
$sh = New-Object -ComObject WScript.Shell
$lnkDirs = $who.desktop, [Environment]::GetFolderPath('CommonDesktopDirectory'), "$($who.roaming)\Microsoft\Windows\Start Menu\Programs", "$env:ProgramData\Microsoft\Windows\Start Menu\Programs"
function Get-NsLinks([string[]]$into) {
    @(foreach ($d in $lnkDirs) { Get-ChildItem -LiteralPath $d -Filter *.lnk -ErrorAction SilentlyContinue | Where-Object {
        $l = $sh.CreateShortcut($_.FullName); $tp = [string]$l.TargetPath
        $l.Arguments -like '*NorthstarLauncher.pyw*' -or ($l.TargetPath -like '*\explorer.exe' -and $l.Arguments -like '*127.0.0.1:1240*') -or @($into | Where-Object { $_ -and ($tp -eq $_ -or $tp -like "$_\*") }).Count } })
}
$lnks = Get-NsLinks @($eng, $NorthstarRoot)
$ts = "${env:ProgramFiles}\Tailscale\tailscale.exe"
$tsStatus = if (Test-Path $ts) { (& $ts serve status 2>$null | Out-String) } else { '' }
$serve = @(); if ($tsStatus -match '127\.0\.0\.1:1240') { $serve += 443 }; if ($tsStatus -match '127\.0\.0\.1:4097|127\.0\.0\.1:4096') { $serve += 8443 }
$agentExists = [bool](Get-LocalUser $AgentUser -ErrorAction SilentlyContinue)

function Show($label, $items) { Write-Output ("  {0,-17} {1}" -f $label, $(if (@($items | Where-Object { $_ }).Count) { (@($items | Where-Object { $_ }) -join ', ') } else { 'none' })) }
Write-Output 'Northstar uninstall: plan'
Show 'scheduled tasks' ($tasks.TaskName)
Show 'agent user' $(if ($agentExists) { "$AgentUser (+ its profile, rights$(if ($sb) { ", $(@($sb['denied']).Count) folder denies, $(@($sb['granted']).Count) extra folders" }))" })
Show 'tailscale serve' ($serve | ForEach-Object { "https port $_" })
Show 'firewall rules' ($fw.DisplayName)
Show 'engine folder' (@($eng | Where-Object { $_ -and (Test-Path -LiteralPath $_) }) + @($link | Where-Object { $_ } | ForEach-Object { "the link $_" }))
Show 'OpenCode config' (@($ocCfg | Where-Object { $ocOurs }) + @($ocSys | Where-Object { $ocSysOurs }))
Show 'install files' (@($setup) | Where-Object { Test-Path -LiteralPath $_ })
Show 'test kit' (@($e2e) | Where-Object { Test-Path -LiteralPath $_ })
Show 'voice model cache' ($hfOurs.FullName)
Show 'shortcuts' ($lnks.FullName)
$ocDataShown = if (Test-Path -LiteralPath $ocData) { ", $ocData" } else { '' }
if ($DeleteMyFiles) { Write-Output "  YOUR FILES, DELETED FOR GOOD: $($mine -join ', '), models, Code chat history$ocDataShown$(if ($home2) { ", and then $home2 if empty" })" }
else { Write-Output "  your files are KEPT: $($mine -join ', '); $(if ($home2) { "models move to $home2\models-kept" } else { "models stay in $eng (no folder to move them to)" })" }

if ($Plan) { Write-Output 'Nothing changed (plan only).'; exit 0 }
if (-not ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    Write-Output 'Nothing changed. Removing needs an administrator PowerShell (the plan above does not).'; exit 1
}
if (-not $Yes) {
    if (-not [Environment]::UserInteractive -or [Console]::IsInputRedirected) { Write-Output 'Nothing changed. Run again with -Yes to remove it.'; exit 0 }
    if ((Read-Host 'Type REMOVE to uninstall Northstar (anything else cancels)') -cne 'REMOVE') { Write-Output 'Cancelled. Nothing changed.'; exit 0 }
    if (-not $DeleteMyFiles -and (Read-Host "Also delete your files ($($mine -join ', '), models, Code chats) for good? Type DELETE, or press Enter to keep them") -ceq 'DELETE') { $DeleteMyFiles = $true }
}
# Runs a program that can take minutes. A line says what it does, and while it runs the seconds count up under it.
$live = $Host.Name -eq 'ConsoleHost' -and -not [Console]::IsOutputRedirected
function Run-Long([string]$text, [string]$exe, [string]$arguments) {
    Write-Output "$text..."
    $p = Start-Process $exe $arguments -WindowStyle Hidden -PassThru; $w = [Diagnostics.Stopwatch]::StartNew()
    while (-not $p.WaitForExit(500)) { if ($live) { [Console]::Write("`r  $([int]$w.Elapsed.TotalSeconds) s ") } }
    if ($live) { [Console]::Write("`r$(' ' * 20)`r") }
}
function Quote($p) { if ($p -match '\s') { "`"$($p.TrimEnd('\'))`"" } else { $p } }   # a drive's top, D:\, has no space: a quote behind its \ would not end there
Write-Output 'Removing Northstar. This can take minutes: it is done when it says so here. Stopped before that? Run it again.'
$log = Join-Path $env:TEMP "northstar-uninstall-$(Get-Date -Format yyyyMMdd-HHmmss).log"
Start-Transcript -LiteralPath $log | Out-Null

# Stop everything first, so no file is held open.
foreach ($x in $tasks) { Stop-ScheduledTask -TaskName $x.TaskName -ErrorAction SilentlyContinue }
$under = @($eng, $NorthstarRoot) | Where-Object { $_ }
# Another app's (or your own) opencode, llama-server or sd-server is left alone. Without llm-config.ps1: what runs from these folders is ours.
if (-not (Get-Command Get-OwnProcess -ErrorAction SilentlyContinue)) { function Get-OwnProcess($name) { Get-Process $name -ErrorAction SilentlyContinue | Where-Object { $p = $_.Path; -not $p -or @($under | Where-Object { $p.StartsWith("$($_.TrimEnd('\'))\", 'OrdinalIgnoreCase') }).Count } } }
foreach ($n in 'opencode', 'llama-server', 'sd-server') { Get-OwnProcess $n | Stop-Process -Force -ErrorAction SilentlyContinue }
Get-Process northstar-gate -ErrorAction SilentlyContinue | Stop-Process -Force
Get-CimInstance Win32_Process -Filter "Name='python.exe' OR Name='pythonw.exe' OR Name='uv.exe' OR Name='powershell.exe' OR Name='ffmpeg.exe' OR Name='curl.exe' OR Name='bun.exe' OR Name='northstar.exe' OR Name='northstar-try.exe'" |
    Where-Object { $p = $_; $p.ProcessId -ne $PID -and @($under | Where-Object { $p.ExecutablePath -like "$_\*" -or $p.CommandLine -like "*$_\*" }).Count } |
    ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue; Write-Output "stopped $($_.Name) $($_.ProcessId)" }
foreach ($x in $tasks) { Unregister-ScheduledTask -TaskName $x.TaskName -Confirm:$false; Write-Output "removed task $($x.TaskName)" }
& netsh http delete urlacl url=http://+:1240/ 2>$null | Out-Null   # tools\setup-no-admin.ps1's reservation, if any

foreach ($port in $serve) { & $ts serve "--https=$port" off 2>$null | Out-Null; Write-Output "removed tailscale serve :$port" }
foreach ($r in $fw) { Remove-NetFirewallRule -Name $r.Name; Write-Output "removed firewall rule $($r.DisplayName)" }

# The agent user.
$u = Get-LocalUser $AgentUser -ErrorAction SilentlyContinue
if ($u) {
    $sid = $u.SID.Value
    # Each folder's rule goes from everything in it: on a full drive that takes minutes.
    $rules = @(@($sb['denied']) + @($sb['refused']) + @($sb['seen']) + @($sb['granted'] | ForEach-Object { $_['path'] }) | Where-Object { $_ -and (Test-Path -LiteralPath $_) }); $n = 0
    foreach ($d in $rules) { $n++; Run-Long "taking the rule for Code's user off $d ($n of $($rules.Count))" 'icacls.exe' "$(Quote $d) /remove *$sid /C /Q" }
    if (Test-Path -LiteralPath "$PSScriptRoot\agent-lsa.ps1") { . "$PSScriptRoot\agent-lsa.ps1"; [void][NsLsa]::Set($sid, 'SeBatchLogonRight', $false) }
    Get-CimInstance Win32_UserProfile | Where-Object SID -eq $sid | Remove-CimInstance -ErrorAction SilentlyContinue   # its profile folder
    Remove-LocalUser -SID $sid
    Remove-ItemProperty -Path 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon\SpecialAccounts\UserList' -Name $AgentUser -ErrorAction SilentlyContinue
    Write-Output "removed user $AgentUser"
}

# Files.
if ($ocOurs) { Remove-Item -LiteralPath $ocCfg -Recurse -Force; Write-Output "removed $ocCfg" }
if ($ocSysOurs) { Remove-Item -LiteralPath $ocSys -Recurse -Force; Write-Output "removed $ocSys" }
if (Test-Path -LiteralPath $e2e) { Remove-Item -LiteralPath $e2e -Recurse -Force; Write-Output "removed $e2e" }
if (Test-Path -LiteralPath $setup) {
    Remove-Item -LiteralPath $setup -Recurse -Force; Write-Output "removed $setup"
    $d = Split-Path $setup; if (-not @(Get-ChildItem -LiteralPath $d -Force).Count) { Remove-Item -LiteralPath $d }
}
foreach ($x in $hfOurs) { Remove-Item -LiteralPath $x.FullName -Recurse -Force; Write-Output "removed $($x.FullName)" }
foreach ($x in $lnks) { Remove-Item -LiteralPath $x.FullName -Force; Write-Output "removed shortcut $($x.FullName)" }
if ($DeleteMyFiles) {
    foreach ($d in $mine + @($ocData)) { if ($d -and (Test-Path -LiteralPath $d)) { Run-Long "deleting $d" 'cmd.exe' "/d /c rmdir /s /q `"$d`""; Write-Output "deleted $d" } }
} elseif ($eng -and -not $home2) {
    Write-Output "no folder outside the engine folder to keep your models in: $eng is left in place so nothing of yours is lost"; $eng = $null
} elseif ($eng) {
    if (Test-Path -LiteralPath "$eng\models") { Move-Item -LiteralPath "$eng\models" "$home2\models-kept"; Write-Output "models kept in $home2\models-kept" }
    if (Test-Path -LiteralPath "$eng\image-models") { New-Item -ItemType Directory -Force "$home2\models-kept" | Out-Null; Move-Item -LiteralPath "$eng\image-models" "$home2\models-kept\image-models" }
    if (Test-Path -LiteralPath "$eng\agent\home\data\opencode") { Move-Item -LiteralPath "$eng\agent\home\data\opencode" "$home2\code-chats-kept"; Write-Output "Code chat history kept in $home2\code-chats-kept" }
    # Anything that could not be moved out stays put, and the engine folder with it, rather than being deleted.
    $stuck = @("$eng\models", "$eng\image-models", "$eng\agent\home\data\opencode" | Where-Object { Test-Path -LiteralPath $_ })
    if ($stuck) { Write-Output "could not move $($stuck -join ', '): the engine folder is left in place so nothing of yours is lost"; $eng = $null }
}
if ($link) { cmd /c rmdir "`"$link`""; Write-Output "removed link $link" }   # rmdir without /s removes only the link
if ($eng -and (Test-Path -LiteralPath $eng)) { Run-Long "deleting $eng" 'cmd.exe' "/d /c rmdir /s /q `"$eng`""; Write-Output "deleted $eng" }
# What is left gets normal Windows permissions again (setup-agent-user.ps1 had locked it).
foreach ($d in @($home2) + $mine) {
    if (-not (Test-DriveRoot $d) -and (Test-Path -LiteralPath $d)) { Run-Long "giving $d normal Windows permissions" 'icacls.exe' "$(Quote $d) /reset /T /C /Q"; icacls $d /inheritance:e /Q 2>$null | Out-Null }
}
if ($DeleteMyFiles -and $home2 -and (Test-Path -LiteralPath $home2) -and -not @(Get-ChildItem -LiteralPath $home2 -Force).Count) { Remove-Item -LiteralPath $home2; Write-Output "deleted $home2" }
# Shortcuts to your files, now that they are gone.
if ($DeleteMyFiles) { foreach ($x in Get-NsLinks (@($home2) + $mine)) { if (-not (Test-Path -LiteralPath $sh.CreateShortcut($x.FullName).TargetPath)) { Remove-Item -LiteralPath $x.FullName -Force; Write-Output "removed shortcut $($x.FullName)" } } }

# Check: anything still here is listed, so nothing is left behind silently.
$left = @()
$left += @(Get-ScheduledTask -ErrorAction SilentlyContinue | Where-Object { $_.TaskName -like 'Northstar*' } | ForEach-Object { "task $($_.TaskName)" })
if (Get-LocalUser $AgentUser -ErrorAction SilentlyContinue) { $left += "user $AgentUser" }
$left += @(Get-NetFirewallRule -DisplayName 'Northstar*' -ErrorAction SilentlyContinue | ForEach-Object { "firewall rule $($_.DisplayName)" })
foreach ($p in @($link, $eng, $setup, $e2e) + @($ocSys | Where-Object { $ocSysOurs }) + @($ocCfg | Where-Object { $ocOurs })) { if ($p -and (Test-Path -LiteralPath $p)) { $left += $p } }
if (Test-Path $ts) { $st = (& $ts serve status 2>$null | Out-String); if ($st -match '127\.0\.0\.1:(1240|4096|4097)') { $left += 'tailscale serve entry for Northstar' } }
Stop-Transcript | Out-Null
if ($left) { Write-Output "NOT fully removed (a file may be in use; restart the PC and run this again): $($left -join '; ')"; Write-Output "log: $log"; exit 1 }
Write-Output "Northstar is removed. Log: $log"
