# Installs Northstar on this PC. The install line in the README (get.ps1) gets this repo and runs Install.cmd, which asks
# Windows for permission (scripts\start-install.ps1) and runs this. From a repo folder of your own: Install.cmd in it, or in
# an administrator PowerShell, from the repo folder:
#   powershell -ExecutionPolicy Bypass -File scripts\install.ps1                  only the page; an update: what is here
#   ... -With voice,clip                                                            these parts too, without a tick on the page: chat, image, voice, music, clip, cad, code, or all
#   ... -With none                                                                  no part at all: an update leaves what is here alone
#   ... -Plan                                                                       only shows what it would do (no admin needed)
#   ... -Yes                                                                        doesn't open the page (for scripts)
#   ... -NoShortcuts                                                               no Desktop / Start menu shortcuts
#   ... -Folder D:\Northstar                                                       where Northstar goes (default: where it is, else C:\Northstar)
#   ... -GatewayAsAdmin                                                             keep the gateway running as administrator
#   ... -For PC\name                                                                whose Northstar it is (default: whoever is signed in here; Install.cmd passes it)
#   ... -Say <file>                                                                 what to tell the person goes there too, and "end <exit code>" last
# It asks nothing and is done in seconds: it puts in what the page needs and opens it. No engine is downloaded until
# you tick it on the page, which says first how big it is, and press Next. Then tools\install-parts.ps1 installs it without a
# window, and the page shows how far it is (gw\install.ps1).
# Safe to run again: parts already installed are kept, parts that failed are tried again, and the code is updated.
# In order (each part uses the repo's own setup script where there is one, so there is one way to install each thing):
#   0. checks     Windows, administrator, NVIDIA driver, free disk, curl.exe and tar.exe
#   1. core       the engine folder <Folder>\Engine with this repo's desktop\ copied into it, its logs, secrets, models
#                 and image-models folders, and the Studio, Chats and Code folders beside it. Everything is in <Folder>.
#                 From a signed release the install line puts the release's program beside Install.cmd (northstar.exe).
#                 Then that program places Northstar's files (northstar.exe install): it also removes files an older
#                 version had and this one doesn't, keeps its list in Engine\files.json, and is stored as Engine\northstar.exe.
#                 An older setup's C:\AI (a plain folder or a link) is used as it is, so an update never moves it.
#   2. parts      what is still to be installed is written down for the page: on a new install only what you named with -With. An
#                 update looks after what is here or was asked for, and adds or removes nothing
#   3. network    with Tailscale installed and signed in: publicHost in config\northstar.json and the page on the tailnet
#                 (tailscale serve, port 443; Code's port 8443 comes with Code)
#   4. gateway    the "Northstar Gateway" task (starts at boot, as you), without administrator rights
#                 (tools\setup-no-admin.ps1: your account gets only the two things it needed admin for, its port and Code's
#                 house rules folder; Windows can give the gateway those rights anyway, and then this says so).
#                 -GatewayAsAdmin keeps it as administrator. An account without administrator rights gets a gateway that
#                 starts when it signs in. It is started once, so nothing you begin on the page is cut off by the install.
#   5. shortcuts  Desktop and Start menu
#   6. the rest   the gateway installs the parts of 2 by itself, also after a restart of this PC. Code needs administrator
#                 rights (a Windows user for its agent, folder permissions), which not every gateway has, so this starts it.
# No Chat, Code or image model is downloaded: the welcome screen on the page helps you pick one for this PC.
# To remove everything: Uninstall.cmd (or Manage > Uninstall Northstar on the page). Log: %TEMP%\northstar-install-*.log
param([string[]]$With = @(), [switch]$Plan, [switch]$Yes, [string]$Folder = 'C:\Northstar', [switch]$NoShortcuts, [switch]$GatewayAsAdmin, [string]$For, [string]$Say)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$Repo = Split-Path -Parent $PSScriptRoot
$Program = Join-Path $Repo 'northstar.exe'   # only there when the install line took a signed release (get.ps1)
$Parts = 'chat', 'image', 'voice', 'music', 'clip', 'cad', 'code'
$Ts = "${env:ProgramFiles}\Tailscale\tailscale.exe"
$Port = 1240
$Utf8 = New-Object Text.UTF8Encoding($false)

# What the person reads: here, and in the window that asked for permission when this runs without one (-Say).
function Tell($t) { Write-Output $t; if ($Say) { [IO.File]::AppendAllText($Say, "$t`r`n", $Utf8) } }
function Leave([int]$code) { if ($Say) { [IO.File]::AppendAllText($Say, "end $code`r`n", $Utf8) }; exit $code }
# Part names: "clip,code" arrives as one string from Install.cmd, several from PowerShell.
$With = @($With | ForEach-Object { $_ -split '[,\s]+' } | Where-Object { $_ } | ForEach-Object { $_.ToLower() })
$bad = @($With | Where-Object { $_ -notin $Parts + 'all', 'none' })
if ($bad) { Tell "Unknown part: $($bad -join ', '). Parts: $($Parts -join ', '), or all, or none."; Leave 2 }
if ($With -contains 'all') { $With = $Parts }
$With = @($With | ForEach-Object { if ($_ -eq 'chat') { 'llm' } else { $_ } })   # its name in the files
$Folder = $Folder.TrimEnd('\')
if ($Folder -notmatch '^[A-Za-z]:\\[A-Za-z0-9_.\\-]+$') { Tell "-Folder must be a plain folder path like C:\Northstar (no spaces or quotes), not '$Folder'."; Leave 2 }

$Results = New-Object System.Collections.ArrayList
function Result($part, $state, $note) { [void]$Results.Add([ordered]@{ part = $part; state = $state; note = $note }); Write-Output "  $state $part$(if ($note) { ": $note" })" }
function Step($t) { Write-Output ''; Write-Output "== $t" }
# Runs a program. Windows PowerShell turns a program's error output into an error, which 'Stop' would end this script
# on (netsh and tailscale write there): inside here it is plain text, and $LASTEXITCODE says how it went.
function Native([scriptblock]$run) { $ErrorActionPreference = 'Continue'; & $run }
# Runs one of the repo's setup scripts in its own PowerShell, so its errors and exits stay its own. Exit code.
function Run-Script($file, [string[]]$a = @()) {
    Native { & powershell -NoProfile -ExecutionPolicy Bypass -File $file @a 2>&1 | ForEach-Object { Write-Host "    $_" } }
    return $LASTEXITCODE
}
# $null = none there, $true = opens this PC's page, $false = someone else's of the same name (one that opens another
# computer's Northstar, the launcher's, your own to a folder): kept as it is, so this PC's Northstar has no shortcut there.
function Test-OurLink($l) { if (Test-Path -LiteralPath $l) { [string](New-Object -ComObject WScript.Shell).CreateShortcut($l).Arguments -like "*127.0.0.1:$Port*" } }
# Makes the shortcuts that aren't someone else's. @{ state; note } for the summary: 'kept' when it made none.
function Add-Shortcuts([string[]]$links, $icon) {
    $sh = New-Object -ComObject WScript.Shell
    $other = @($links | Where-Object { (Test-OurLink $_) -eq $false }); $ours = @($links | Where-Object { $other -notcontains $_ })
    foreach ($l in $ours) {
        $x = $sh.CreateShortcut($l)
        $x.TargetPath = "$env:WINDIR\explorer.exe"; $x.Arguments = "http://127.0.0.1:$Port/"
        $x.IconLocation = "$icon,0"; $x.Description = 'Open Northstar in your browser'; $x.Save()
    }
    $kept = if ($other.Count -gt 1) { "$($other -join ' and ') open something else and are kept" } elseif ($other) { "$other opens something else and is kept" } else { '' }
    if (-not $ours) { return @{ state = 'kept'; note = "none made: $kept. This computer's Northstar opens at http://127.0.0.1:$Port/" } }
    return @{ state = 'ok'; note = "$($ours -join ' and ')$(if ($kept) { "; $kept" })" }
}

# The folder Northstar runs from, out of its task's arguments ('' when they name none): <Folder>\Engine\gateway.ps1.
function Get-TaskFolder([string]$arguments) { if ($arguments -match '-File\s+"?([A-Za-z]:\\[^"]*?)\\Engine\\gateway\.ps1') { return $Matches[1] }; return '' }

if ($MyInvocation.InvocationName -eq '.') { return }   # dot-sourced by tests\install_test.ps1: functions only

# ---- What is here now ----
$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
# Whose Northstar it is: whoever asked for it, also when another account gave the administrator rights.
. "$Repo\desktop\tools\person.ps1"
. "$Repo\desktop\tools\install-state.ps1"
$who = Get-Person $For
# Northstar is here already, in a folder picked with -Folder before: update that one instead of adding a second.
$gt = Get-ScheduledTask -TaskName 'Northstar Gateway' -ErrorAction SilentlyContinue
if (-not $PSBoundParameters.ContainsKey('Folder')) {
    $at = Get-TaskFolder ([string]@($gt.Actions)[0].Arguments)
    if ($at -and (Test-Path -LiteralPath "$at\Engine\gateway.ps1")) { $Folder = $at }
}
# The engine folder: <Folder>\Engine. Older setups kept it at C:\AI (a plain folder, or a link to the real folder):
# when that holds Northstar it is used as it is, so running this again updates it in place.
$old = Get-Item -LiteralPath 'C:\AI' -ErrorAction SilentlyContinue
$NsDir = if ($old -and (Test-Path -LiteralPath 'C:\AI\gateway.ps1')) { 'C:\AI' } else { "$Folder\Engine" }
$Eng = if ($NsDir -eq 'C:\AI' -and $old.Target) { @($old.Target)[0] } else { $NsDir }
$writePaths = ($NsDir -ne 'C:\AI') -and ($Folder -ne 'C:\Northstar') -and -not (Test-Path -LiteralPath "$NsDir\config\paths.json")
$smi = @("$env:SystemRoot\System32\nvidia-smi.exe", "${env:ProgramFiles}\NVIDIA Corporation\NVSMI\nvidia-smi.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
$drive = $Eng.Substring(0, 2)   # where the engines go: not always Windows' own drive
$free = [long](Get-PSDrive -Name $drive[0] -ErrorAction SilentlyContinue).Free
$tsHost = ''
if (Test-Path -LiteralPath $Ts) {
    try { $st = (Native { & $Ts status --json 2>$null } | Out-String) | ConvertFrom-Json; if ($st.BackendState -eq 'Running') { $tsHost = ([string]$st.Self.DNSName).TrimEnd('.') } } catch {}
}
$haveCore = Test-Path -LiteralPath "$NsDir\gateway.ps1"
$InstallRoot = $NsDir; $InstallDir = "$NsDir\install"   # the state of the Northstar that is updated, not of this repo folder
# What to do with each part. 'skipped' (-With none), 'left out' (removed on the page), 'here' (kept), 'install', 'ask' (on the
# page: a tick brings it). The setup scripts of voice, music, Clip and 3D CAD run again when an update changed them; Code's
# always, because its wall is checked again.
$do = [ordered]@{}
foreach ($k in $InstallParts.Keys) {
    $was = Get-InstallPart $k; $st = if ($was) { [string]$was['state'] } else { '' }
    $here = Test-InstallPart $k
    $do[$k] = if ($With -contains 'none') { 'skipped' }
              elseif ($st -eq 'off' -and $With -notcontains $k) { 'left out' }
              elseif ($k -ne 'code' -and $here -and (($st -eq 'ok' -and [string]$was['by'] -eq (Get-InstallBy $k)) -or (-not $st -and $k -in 'llm', 'image', 'cad'))) { 'here' }
              elseif ($here -or $With -contains $k -or $st -in 'waiting', 'running', 'failed') { 'install' }
              else { 'ask' }
}

# Desktop and Start menu shortcuts that open the page in your browser (through Explorer, like the end of the install).
$Links = @((Join-Path $who.desktop 'Northstar.lnk'), "$($who.roaming)\Microsoft\Windows\Start Menu\Programs\Northstar.lnk")
$haveLinks = @($Links | Where-Object { Test-OurLink $_ }).Count -eq $Links.Count
$otherLinks = @($Links | Where-Object { (Test-OurLink $_) -eq $false })
Write-Output 'Northstar install: plan'
function Show($label, $text) { Write-Output ("  {0,-9} {1}" -f $label, $text) }
Show 'checks' "Windows, admin $(if ($isAdmin) { 'yes' } else { 'NO' }), NVIDIA $(if ($smi) { 'yes' } else { 'NOT FOUND' }), free on $drive $([math]::Round($free / 1GB)) GB"
Show 'for' $(if ($gt) { "the account it already runs as: $($gt.Principal.UserId)" } elseif ($who.me) { $who.name } else { "$($who.name), who is signed in here ($env:USERNAME only gives permission). Northstar starts when they sign in" })
Show 'core' "$(if ($haveCore) { 'update the code in' } else { 'make' }) $NsDir$(if ($Eng -ne $NsDir) { " (= $Eng)" }); your settings and files are kept$(if (Test-Path -LiteralPath $Program) { '. The release''s program places Northstar''s files' })"
foreach ($k in $do.Keys) {
    Show $k $(switch ($do[$k]) { 'skipped' { 'skipped' } 'left out' { 'removed on the page (a tick there brings it back)' } 'here' { 'already here: kept' }
        'ask' { "waits for a tick on the page ($([math]::Round($InstallSizes[$k][0] / 1e9, 1)) GB)" }
        default { "$(if (Test-InstallPart $k) { 'checked again' } else { 'installed' }) while you use the page" } })
}
if ($do['code'] -eq 'install') {
    Write-Output "            (at this PC$(if ($tsHost) { " and on https://$tsHost (port 443 and 8443)" } else { " only (no Tailscale: phones and laptops can't reach it)" }), with a Windows user, NorthstarAgent, that may only use the"
    Write-Output "            Code folder: Northstar's folders are locked to you, and every drive gets a rule that keeps it out. Minutes on a full drive)"
}
Show 'gateway' $(if ($gt) { 'task exists: restarted once' } else { 'register the "Northstar Gateway" task and start it' })
Show 'shortcuts' $(if ($NoShortcuts) { 'skipped' } elseif ($haveLinks) { 'Desktop and Start menu "Northstar": already there, kept' } elseif ($otherLinks.Count -eq $Links.Count) { 'none made: the "Northstar" shortcuts you have open something else, and are kept' } else { "Desktop and Start menu `"Northstar`", which opens the page$(if ($otherLinks) { "; $($otherLinks -join ', ') opens something else and is kept" })" })
Show 'rights' $(if ($GatewayAsAdmin) { 'the gateway runs as administrator (-GatewayAsAdmin)' } else { 'the gateway''s task asks for normal rights, and what Windows gives it is checked (tools\setup-no-admin.ps1)' })
Write-Output '  No Chat, Code or image models are downloaded: pick them on the page''s welcome screen.'
if ($Plan) { Write-Output 'Nothing changed (plan only).'; Leave 0 }

# ---- 0. Checks ----
$stop = @()
if ($env:OS -ne 'Windows_NT') { $stop += 'Northstar runs on Windows 10 or 11 only.' }
if (-not $isAdmin) { $stop += 'Run this as administrator: double-click Install.cmd, or use an administrator PowerShell.' }
if ($GatewayAsAdmin -and -not $who.me) { $stop += "-GatewayAsAdmin needs an administrator's own account: $($who.name) has no administrator rights to give." }
if (-not $smi) { $stop += 'No NVIDIA driver found (nvidia-smi). Northstar''s engines need an NVIDIA GPU with its driver installed.' }
# A fresh install needs room for what it installs, or at least for Chat later, and a first model.
$need = 5e9 + (Get-RoomFor @($do.Keys | Where-Object { $_ -eq 'llm' -or $do[$_] -eq 'install' }))
if ($free -and $free -lt $need -and -not $haveCore) { $stop += "Only $([math]::Round($free / 1e9)) GB free on $drive. $(if (@($do.Values) -contains 'install') { 'What you asked for, Chat' } else { 'Chat' }) and a small model need about $([math]::Ceiling($need / 1e9)) GB." }
foreach ($x in 'curl.exe', 'tar.exe') { if (-not (Get-Command $x -ErrorAction SilentlyContinue)) { $stop += "$x is missing (it comes with Windows 10 and 11)." } }
if (-not (Test-Path -LiteralPath "$Repo\desktop\gateway.ps1")) { $stop += "Run this from the Northstar repo folder: $Repo\desktop is missing." }
if ($stop) { Tell ''; Tell 'Nothing changed:'; $stop | ForEach-Object { Tell "  - $_" }; Leave 1 }
$log = Join-Path $env:TEMP "northstar-install-$(Get-Date -Format yyyyMMdd-HHmmss).log"
Start-Transcript -LiteralPath $log | Out-Null
$t0 = Get-Date

# ---- 1. Core ----
Step 'core'
try {
    # A new Northstar folder is yours, the administrators' and Windows' from the start: at the top of a drive Windows lets
    # every account of this PC change a new folder. (An account without administrator rights needs its own entry anyway.)
    if (-not (Test-Path -LiteralPath $Folder) -and $NsDir -ne 'C:\AI') {
        New-Item -ItemType Directory -Force -Path $Folder | Out-Null
        & icacls.exe $Folder /inheritance:r /grant:r '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' "*$($who.sid):(OI)(CI)F" /Q | Out-Null
        if ($LASTEXITCODE) { throw "could not give $($who.name) the folder $Folder" }
    }
    New-Item -ItemType Directory -Force -Path $NsDir | Out-Null
    $note = ''
    if (Test-Path -LiteralPath $Program) {
        # The release's program carries Northstar's files and places them (engine-room\src\install). Your config, secrets,
        # models and logs are in none of its lists, so they stay.
        $said = [string](Native { & $Program install --root $NsDir 2>&1 | Out-String })
        if ($LASTEXITCODE) { throw $said.Trim() }
        $said.Trim() -split "`r?`n" | ForEach-Object { Write-Output "    $_" }
        # The program itself, for the front door (scripts\engine-room.ps1 switches to it). One that is running stays as it is.
        try { Copy-Item -LiteralPath $Program -Destination "$NsDir\northstar.exe" -Force } catch { $note = '; northstar.exe is in use there and was kept as it is' }
    } else {
        # Copy-Item -Force replaces only the files the repo has: your config, secrets, models and logs stay.
        Copy-Item -Path "$Repo\desktop\*" -Destination $NsDir -Recurse -Force
        # A list that a release's program left is no longer true for these files.
        Remove-Item -LiteralPath "$NsDir\files.json" -Force -ErrorAction SilentlyContinue
    }
    # A git folder doesn't hold its version the way GitHub's ZIP does (desktop\VERSION): write it down here.
    if ((Test-Path "$Repo\.git") -and (Get-Command git -ErrorAction SilentlyContinue)) { $v = Native { & git -C $Repo log -1 '--format=%h %D' 2>$null }; if ($v) { [IO.File]::WriteAllText("$NsDir\VERSION", "$v") } } else { try { (Get-Item "$NsDir\VERSION").LastWriteTime = Get-Date } catch {} }
    New-Item -ItemType Directory -Force -Path "$NsDir\logs", "$NsDir\secrets", "$NsDir\models", "$NsDir\image-models", "$NsDir\config" | Out-Null
    if ($writePaths) {   # Studio, Chats and Code beside the engine, in the folder you chose
        $pj = [ordered]@{ code = "$Folder\Code"; studio = "$Folder\Studio"; chats = "$Folder\Chats" }
        [IO.File]::WriteAllText("$NsDir\config\paths.json", ($pj | ConvertTo-Json), $Utf8)
    }
    . "$NsDir\llm-config.ps1"; $p = Get-NorthstarPaths   # Studio, Chats and Code: where config\paths.json says, else C:\Northstar
    New-Item -ItemType Directory -Force -Path $p.studio, $p.chats, $p.code | Out-Null
    # Made by an administrator for someone else: that account may change them.
    if (-not $gt -and -not $who.me) { foreach ($d in $NsDir, $p.studio, $p.chats, $p.code) { & icacls.exe $d /grant "*$($who.sid):(OI)(CI)M" /Q | Out-Null; if ($LASTEXITCODE) { throw "could not give $($who.name) the folder $d" } } }
    Copy-Item -LiteralPath "$Repo\northstar-icon.ico" -Destination "$NsDir\northstar.ico" -Force
    # ---- 2. What is still to be installed. The page shows it from its first moment.
    foreach ($k in $do.Keys) {
        $was = Get-InstallPart $k
        if ($do[$k] -eq 'here') { Set-InstallPart $k 'ok' }
        elseif ($do[$k] -eq 'install' -and -not ($was -and $was['state'] -eq 'running' -and (Test-Installer $(if ($k -eq 'code') { 'code' } else { 'parts' })))) { Set-InstallPart $k 'waiting' }
    }
    Result 'core' 'ok' "$(if ($Eng -ne $NsDir) { "$NsDir (= $Eng)" } else { $NsDir })$note"
} catch { Tell "Northstar could not be put in ${NsDir}: $($_.Exception.Message)"; Stop-Transcript | Out-Null; Tell "log: $log"; Leave 1 }

# ---- 3. Your tailnet. Before the gateway starts, which reads publicHost then. ----
if ($tsHost -and $do['code'] -eq 'install') {
    Step 'network'
    try {
        # publicHost: the page's tailnet name. Other settings in northstar.json are kept.
        $f = "$NsDir\config\northstar.json"; $cfg = [ordered]@{}
        if (Test-Path -LiteralPath $f) {
            $d = (New-Object System.Web.Script.Serialization.JavaScriptSerializer).DeserializeObject([IO.File]::ReadAllText($f))
            if ($d -isnot [System.Collections.IDictionary]) { throw "$f can't be read; fix or rename it, then run this again" }
            foreach ($k in $d.Keys) { $cfg[$k] = $d[$k] }
        }
        if ($cfg['publicHost'] -ne $tsHost) { $cfg['publicHost'] = $tsHost; [IO.File]::WriteAllText($f, ($cfg | ConvertTo-Json -Depth 10), $Utf8) }
        Native { & $Ts serve --bg --https=443 "http://127.0.0.1:$Port" 2>&1 } | Out-Null
        if ($LASTEXITCODE) { throw 'tailscale serve failed: turn on HTTPS certificates in the Tailscale admin console' }
        Result 'network' 'ok' "https://$tsHost"
    } catch { Result 'network' 'FAILED' $_.Exception.Message }
}

# ---- 4. Gateway, with its rights: started once ----
Step 'gateway'
$up = $false
try {
    $task = 'Northstar Gateway'
    $set = New-ScheduledTaskSettingsSet -ExecutionTimeLimit 0 -RestartCount 999 -RestartInterval (New-TimeSpan -Minutes 1) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable
    if (-not $gt) {   # as in docs\INSTALL.md step 7
        $a = New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$NsDir\gateway.ps1`""
        # Starts with the computer. Windows lets nobody set that up for another account (tried in every way on GitHub, Dec
        # 2026: access denied), so there it starts when that account signs in.
        $tr = if ($who.me) { New-ScheduledTaskTrigger -AtStartup } else { New-ScheduledTaskTrigger -AtLogOn -User $who.name }
        $pr = if ($who.me) { New-ScheduledTaskPrincipal -UserId $who.name -LogonType S4U -RunLevel Highest } else { New-ScheduledTaskPrincipal -UserId $who.name -LogonType Interactive -RunLevel Limited }
        Register-ScheduledTask $task -Action $a -Trigger $tr -Principal $pr -Settings $set | Out-Null
    }
    $undo = @(if ($GatewayAsAdmin) { '-Undo' })
    switch (Run-Script "$NsDir\tools\setup-no-admin.ps1" $undo) {
        0 { $up = $true; Result 'gateway' 'ok' "http://127.0.0.1:$Port/, $(if ($GatewayAsAdmin) { 'as administrator (-GatewayAsAdmin)' } else { 'without administrator rights' })" }
        3 { $up = $true; Result 'gateway' 'ok' "http://127.0.0.1:$Port/. Windows gave it administrator rights although its task asks for normal ones. Northstar works as before (docs\SECURITY.md, Gateway rights)" }
        default { throw "tools\setup-no-admin.ps1 stopped (see above). Read $NsDir\logs\gateway.log" }
    }
} catch { Result 'gateway' 'FAILED' $_.Exception.Message }

# ---- 5. Shortcuts ----
if ($NoShortcuts) { Result 'shortcuts' 'skipped' '' }
else {
    try {
        $r = Add-Shortcuts $Links "$NsDir\northstar.ico"
        # Windows keeps shortcut icons in a cache: ask it to redraw them, so a new icon shows without a sign-out.
        try { & "$env:WINDIR\System32\ie4uinit.exe" -show 2>$null } catch {}
        Result 'shortcuts' $r.state $r.note
    } catch { Result 'shortcuts' 'FAILED' $_.Exception.Message }
}

# ---- 6. The rest, without a window. The gateway has begun with the parts that need no administrator (gw\install.ps1). ----
try {
    if ($do['code'] -eq 'install') { Start-Process powershell.exe -WindowStyle Hidden -ArgumentList "-NoProfile -NonInteractive -ExecutionPolicy Bypass -File `"$NsDir\tools\install-parts.ps1`" -Kind code" }
    # What older versions left behind (about 12 GB): the second copy of everything uv downloaded. Each part clears its own now.
    $c = "$NsDir\tools\uv-cache"
    if ((Test-Path -LiteralPath $c) -and -not @('voice', 'music', 'clip', 'cad' | Where-Object { $do[$_] -eq 'install' })) { Start-Process cmd.exe -WindowStyle Hidden -ArgumentList "/d /c rd /s /q `"$c`"" }
} catch { Result 'code' 'FAILED' $_.Exception.Message }

# ---- Summary ----
$failed = @($Results | Where-Object { $_.state -eq 'FAILED' }); $rest = @($do.Keys | Where-Object { $do[$_] -eq 'install' })
Write-Output ''
$Results | ForEach-Object { Write-Output ("  {0,-7} {1}{2}" -f $_.state, $_.part, $(if ($_.note) { ": $($_.note)" })) }
Stop-Transcript | Out-Null
if ($up) {
    Tell "Northstar is ready after $([int]((Get-Date) - $t0).TotalSeconds) s: http://127.0.0.1:$Port/"
    if ($rest) { Tell "Still to come, while you use it: $(@($rest | ForEach-Object { $InstallParts[$_] }) -join ', '). The page shows how far it is." }
    if (@($do.Values) -contains 'ask') { Tell $(if ($haveCore) { 'More features: Manage > Add or remove features, on the page.' } else { 'Tick the features you want in setup, on the page, and press Next. Nothing of them is downloaded before that.' }) }
    if (-not $Yes -and -not $Say -and $who.me) { Start-Process explorer.exe "http://127.0.0.1:$Port/" }   # through Explorer, so the browser doesn't run as admin
}
foreach ($x in $failed) { Tell "  $($x.part) did not work: $($x.note)" }
if ($failed) { Tell "Paste the install line again to try once more: what is here already is kept. (log: $log)" }
Leave ([int](-not $up))
