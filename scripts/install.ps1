# Installs Northstar on this PC in one go. The install line in the README (get.ps1) gets this repo and runs Install.cmd,
# which asks for administrator rights and runs this. From a repo folder of your own: Install.cmd in it, or
# in an administrator PowerShell, from the repo folder:
#   powershell -ExecutionPolicy Bypass -File scripts\install.ps1                  everything (shows the plan, asks first)
#   ... -Skip clip,code                                                             leave parts out: engines, audio, clip, code
#   ... -Plan                                                                       only shows what it would do (no admin needed)
#   ... -Yes                                                                        no question (for scripts)
#   ... -NoShortcuts                                                               no Desktop / Start menu shortcuts (otherwise it asks)
#   ... -Folder D:\Northstar                                                       where Northstar goes (default: where it is, else C:\Northstar)
#   ... -GatewayAsAdmin                                                             keep the gateway running as administrator
#   ... -For PC\name                                                                whose Northstar it is (default: whoever is signed in here; Install.cmd passes it)
# Safe to run again: parts already installed are kept, parts that failed are tried again, and the code is updated.
# In order (each part uses the repo's own setup script where there is one, so there is one way to install each thing):
#   0. checks     Windows, administrator, NVIDIA driver, free disk, curl.exe and tar.exe
#   1. core       the engine folder <Folder>\Engine with this repo's desktop\ copied into it, its logs, secrets, models
#                 and image-models folders, and the Studio, Chats and Code folders beside it. Everything is in <Folder>.
#                 An older setup's C:\AI (a plain folder or a link) is used as it is, so an update never moves it.
#   2. engines    Windows CUDA 12 builds of llama.cpp (Chat, Code: the newest) and stable-diffusion.cpp (Image), with
#                 their CUDA runtime, checked against the SHA-256 GitHub lists for each file
#   3. tools      uv (Python manager) and ffmpeg (tools\install-ffmpeg.ps1), used by voice, music and Clip
#   4. audio      voice and music engines (tools\setup-audio.ps1); their models are picked in setup's Your Studio step
#   5. clip       Studio > Clip (tools\setup-clip.ps1)
#   6. gateway    the "Northstar Gateway" task (starts at boot, as you), started and checked. An account without
#                 administrator rights gets one that starts when it signs in
#   7. code       OpenCode (tools\setup-code.ps1) and the agent user (tools\setup-agent-user.ps1): Code works at this PC
#                 (http://127.0.0.1:1240). With Tailscale installed and signed in, also publicHost in
#                 config\northstar.json and the page and Code on the tailnet (tailscale serve, ports 443 and 8443).
#   8. rights     the gateway needs no administrator rights (tools\setup-no-admin.ps1: your account gets only the
#                 two things it needed admin for, its port and Code's house rules folder). Windows can give them to it
#                 anyway, and then this says so. Last, so the Code agent's tasks exist by then and your account may
#                 start them. -GatewayAsAdmin keeps it as administrator.
# No Chat, Code or image model is downloaded: the welcome screen on the page helps you pick one for this PC.
# To remove everything: Uninstall.cmd (or Manage > Uninstall Northstar on the page). Log: %TEMP%\northstar-install-*.log
param([string[]]$Skip = @(), [switch]$Plan, [switch]$Yes, [switch]$Pause, [string]$Folder = 'C:\Northstar', [switch]$NoShortcuts, [switch]$GatewayAsAdmin, [string]$For)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$Repo = Split-Path -Parent $PSScriptRoot
$Parts = 'engines', 'audio', 'clip', 'code'
$Ts = "${env:ProgramFiles}\Tailscale\tailscale.exe"
$Port = 1240
$Utf8 = New-Object Text.UTF8Encoding($false)

# The newest release's asset whose name matches $pattern, or $null. $assets: GitHub's release JSON 'assets'.
function Select-ReleaseAsset($assets, [string]$pattern) {
    @($assets | Where-Object { $_.name -match $pattern } | Sort-Object { $_.name.Length }) | Select-Object -First 1
}
# Engines Northstar downloads, Windows x64, CUDA 12 (CUDA 13 builds need a newer driver): the newest release, or the one in
# 'tag'. stable-diffusion.cpp has a tag because later releases (from 2026-11-24) have no /sdcpp/v1/models/load and
# /sdcpp/v1/upscale, which Northstar uses for every picked model and for Upscale. Move it only together with gw\engines.ps1.
$Engines = @(
    [ordered]@{ name = 'llama.cpp'; repo = 'ggml-org/llama.cpp'; dir = 'llama.cpp'; exe = 'llama-server.exe'; check = '--version'
                main = '^llama-.*-bin-win-cuda-?12[\d.]*-x64\.zip$'; runtime = '^cudart-llama-bin-win-cuda-?12[\d.]*-x64\.zip$' },
    [ordered]@{ name = 'stable-diffusion.cpp'; repo = 'leejet/stable-diffusion.cpp'; dir = 'sd'; exe = 'sd-server.exe'; check = '--help'; tag = 'master-1117-0d71f96'
                main = '^sd-.*-bin-win-cuda-?12[\d.]*-x64\.zip$'; runtime = '^cudart-sd-bin-win-cu(da-?)?12[\d.]*-x64\.zip$' }
)
# Skip names: "clip,code" arrives as one string from Install.cmd, several from PowerShell.
$Skip = @($Skip | ForEach-Object { $_ -split '[,\s]+' } | Where-Object { $_ } | ForEach-Object { $_.ToLower() })
$bad = @($Skip | Where-Object { $_ -notin $Parts })
if ($bad) { Write-Output "Unknown part to skip: $($bad -join ', '). Parts: $($Parts -join ', ')."; exit 2 }
function Wanted($part) { $part -notin $Skip }
$Folder = $Folder.TrimEnd('\')
if ($Folder -notmatch '^[A-Za-z]:\\[A-Za-z0-9_.\\-]+$') { Write-Output "-Folder must be a plain folder path like C:\Northstar (no spaces or quotes), not '$Folder'."; exit 2 }

$Results = New-Object System.Collections.ArrayList
function Result($part, $state, $note) { [void]$Results.Add([ordered]@{ part = $part; state = $state; note = $note }); Write-Output "  $state $part$(if ($note) { ": $note" })" }
function Done {
    if ($Pause) { Read-Host 'Press Enter to close' | Out-Null }
}
function Step($t) { Write-Output ''; Write-Output "== $t" }
# Runs a program. Windows PowerShell turns a program's error output into an error, which 'Stop' would end this script
# on (llama-server prints its version there): inside here it is plain text, and $LASTEXITCODE says how it went.
function Native([scriptblock]$run) { $ErrorActionPreference = 'Continue'; & $run }
# Runs one of the repo's setup scripts in its own PowerShell, so its errors and exits stay its own. Exit code.
function Run-Script($file, [string[]]$a = @()) {
    Native { & powershell -NoProfile -ExecutionPolicy Bypass -File $file @a 2>&1 | ForEach-Object { Write-Host "    $_" } }
    return $LASTEXITCODE
}
function Restart-Gateway {
    Stop-ScheduledTask -TaskName 'Northstar Gateway' -ErrorAction SilentlyContinue
    Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -like '*gateway.ps1*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    Start-Sleep -Seconds 2
    Start-ScheduledTask -TaskName 'Northstar Gateway'
    for ($i = 0; $i -lt 60; $i++) { Start-Sleep -Seconds 1; try { $null = Invoke-RestMethod "http://127.0.0.1:$Port/gw/status" -TimeoutSec 3; return $true } catch { if ([int]$_.Exception.Response.StatusCode -eq 403) { return $true } } }   # 403: it answers, but only the account it belongs to
    return $false
}
function Get-Json($url) {
    $t = Native { & curl.exe -fsSL -H 'Accept: application/vnd.github+json' -H 'User-Agent: northstar-install' $url 2>&1 }
    if ($LASTEXITCODE) { throw "could not read $url (curl exit $LASTEXITCODE)" }
    return (($t -join "`n") | ConvertFrom-Json)
}
# The newest release of $repo with an asset that matches $pattern: @{ rel; main }, or $null. GitHub's "latest" alone is
# not enough: llama.cpp's is a version number (v1.2.0) without Windows builds, which are on its numbered builds (b12939).
# With $tag: that release and no other.
function Find-Release([string]$repo, [string]$pattern, [string]$tag = '') {
    if ($tag) {
        $rel = Get-Json "https://api.github.com/repos/$repo/releases/tags/$tag"
        $main = Select-ReleaseAsset $rel.assets $pattern
        return $(if ($main) { @{ rel = $rel; main = $main } } else { $null })
    }
    $rel = Get-Json "https://api.github.com/repos/$repo/releases/latest"
    $main = Select-ReleaseAsset $rel.assets $pattern
    if ($main) { return @{ rel = $rel; main = $main } }
    foreach ($r in @(Get-Json "https://api.github.com/repos/$repo/releases?per_page=30" | ForEach-Object { $_ })) {
        if ($r.draft) { continue }
        $main = Select-ReleaseAsset $r.assets $pattern
        if ($main) { return @{ rel = $r; main = $main } }
    }
    return $null
}
# Downloads one release asset to $dest and checks it against the SHA-256 GitHub lists for it (newer releases list one).
function Get-Asset($asset, $dest) {
    Native { & curl.exe -L --fail -s -S --retry 3 -o $dest $asset.browser_download_url 2>&1 } | Out-Null
    if ($LASTEXITCODE) { throw "$($asset.name): download failed (curl exit $LASTEXITCODE)" }
    $want = [string]$asset.digest
    if ($want -match '^sha256:([0-9a-fA-F]{64})$') {
        if ((Get-FileHash -Algorithm SHA256 -LiteralPath $dest).Hash -ne $Matches[1]) { Remove-Item -LiteralPath $dest -Force; throw "$($asset.name) does not match its SHA-256: nothing was installed" }
        return 'checksum ok'
    }
    return 'no checksum listed for this release'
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
$have = [ordered]@{
    core = Test-Path -LiteralPath "$NsDir\gateway.ps1"
    engines = @($Engines | Where-Object { Test-Path -LiteralPath "$NsDir\$($_.dir)\$($_.exe)" }).Count -eq $Engines.Count
    tools = (Test-Path -LiteralPath "$NsDir\tools\uv\uv.exe") -and (Test-Path -LiteralPath "$NsDir\tools\ffmpeg\bin\ffmpeg.exe")
    audio = (Test-Path -LiteralPath "$NsDir\audio\voice\.venv\Scripts\python.exe") -and (Test-Path -LiteralPath "$NsDir\audio\ace-step\.venv")
    clip = Test-Path -LiteralPath "$NsDir\clip\.venv\Scripts\autoclip.exe"
    gateway = [bool]$gt
    code = Test-Path -LiteralPath "$NsDir\tools\opencode\opencode.exe"
}

# Desktop and Start menu shortcuts that open the page in your browser (through Explorer, like the end of the install).
$Links = @((Join-Path $who.desktop 'Northstar.lnk'), "$($who.roaming)\Microsoft\Windows\Start Menu\Programs\Northstar.lnk")
$haveLinks = @($Links | Where-Object { Test-OurLink $_ }).Count -eq $Links.Count
$otherLinks = @($Links | Where-Object { (Test-OurLink $_) -eq $false })
Write-Output 'Northstar install: plan'
function Show($label, $text) { Write-Output ("  {0,-9} {1}" -f $label, $text) }
$state = { param($k) if ($have[$k]) { 'already here: checked and kept' } else { 'install' } }
Show 'checks' "Windows, admin $(if ($isAdmin) { 'yes' } else { 'NO' }), NVIDIA $(if ($smi) { 'yes' } else { 'NOT FOUND' }), free on $drive $([math]::Round($free / 1GB)) GB"
Show 'for' $(if ($gt) { "the account it already runs as: $($gt.Principal.UserId)" } elseif ($who.me) { $who.name } else { "$($who.name), who is signed in here ($env:USERNAME only gives permission). Northstar starts when they sign in" })
Show 'core' "$(if ($have.core) { 'update the code in' } else { 'make' }) $NsDir$(if ($Eng -ne $NsDir) { " (= $Eng)" }); your settings and files are kept"
Show 'engines' $(if (-not (Wanted 'engines')) { 'skipped' } else { & $state 'engines' })
Show 'tools' $(if (-not ((Wanted 'audio') -or (Wanted 'clip'))) { 'skipped (audio and clip are skipped)' } else { & $state 'tools' })
Show 'audio' $(if (-not (Wanted 'audio')) { 'skipped' } else { & $state 'audio' })
Show 'clip' $(if (-not (Wanted 'clip')) { 'skipped' } else { & $state 'clip' })
Show 'gateway' $(if ($have.gateway) { 'task exists: restarted' } else { 'register the "Northstar Gateway" task and start it' })
Show 'shortcuts' $(if ($NoShortcuts) { 'skipped' } elseif ($haveLinks) { 'Desktop and Start menu "Northstar": already there, kept' } elseif ($otherLinks.Count -eq $Links.Count) { 'none made: the "Northstar" shortcuts you have open something else, and are kept' } else { "Desktop and Start menu `"Northstar`", which opens the page (it asks first)$(if ($otherLinks) { "; $($otherLinks -join ', ') opens something else and is kept" })" })
Show 'code' $(if (-not (Wanted 'code')) { 'skipped' } elseif (-not $tsHost) { "$(& $state 'code'), at this PC only (no Tailscale: phones and laptops can't reach it), with the agent user" } else { "$(& $state 'code'), at this PC and on https://$tsHost (port 443 and 8443), with the agent user" })
if (Wanted 'code') { Write-Output "            (a Windows user, NorthstarAgent, that may only use the Code folder: Northstar's folders are locked to you, and every drive gets a rule that keeps it out. Minutes on a full drive)" }
Show 'rights' $(if ($GatewayAsAdmin) { 'the gateway runs as administrator (-GatewayAsAdmin)' } else { 'the gateway''s task asks for normal rights, and what Windows gives it is checked (tools\setup-no-admin.ps1)' })
Write-Output '  No Chat, Code or image models are downloaded: pick them on the page''s welcome screen.'
if ($Plan) { Write-Output 'Nothing changed (plan only).'; Done; exit 0 }

# ---- 0. Checks ----
$stop = @()
if ($env:OS -ne 'Windows_NT') { $stop += 'Northstar runs on Windows 10 or 11 only.' }
if (-not $isAdmin) { $stop += 'Run this as administrator: double-click Install.cmd, or use an administrator PowerShell.' }
if ($GatewayAsAdmin -and -not $who.me) { $stop += "-GatewayAsAdmin needs an administrator's own account: $($who.name) has no administrator rights to give." }
if (-not $smi) { $stop += 'No NVIDIA driver found (nvidia-smi). Northstar''s engines need an NVIDIA GPU with its driver installed.' }
# A fresh install needs room for the engines (a rough figure: about 50 GB with voice, music and Clip; models need more).
if ($free -and $free -lt 50GB -and -not $have.core) { $stop += "Only $([math]::Round($free / 1GB)) GB free on $drive. The engines alone need about 50 GB; models need more." }
foreach ($x in 'curl.exe', 'tar.exe') { if (-not (Get-Command $x -ErrorAction SilentlyContinue)) { $stop += "$x is missing (it comes with Windows 10 and 11)." } }
if (-not (Test-Path -LiteralPath "$Repo\desktop\gateway.ps1")) { $stop += "Run this from the Northstar repo folder: $Repo\desktop is missing." }
if ($stop) { Write-Output ''; Write-Output 'Nothing changed:'; $stop | ForEach-Object { Write-Output "  - $_" }; Done; exit 1 }
if (-not $Yes) {
    if (-not [Environment]::UserInteractive -or [Console]::IsInputRedirected) { Write-Output 'Nothing changed. Run again with -Yes to install.'; exit 0 }
    if ((Read-Host 'Press Enter to install (type N to cancel)') -match '^\s*n') { Write-Output 'Cancelled. Nothing changed.'; Done; exit 0 }
    if (-not $NoShortcuts -and -not $haveLinks -and $otherLinks.Count -lt $Links.Count) { $NoShortcuts = (Read-Host 'Add Northstar to your Desktop and Start menu, so you never type the address? (Y/n)') -match '^\s*n' }
}
$log = Join-Path $env:TEMP "northstar-install-$(Get-Date -Format yyyyMMdd-HHmmss).log"
Start-Transcript -LiteralPath $log | Out-Null
$t0 = Get-Date

# ---- 1. Core ----
Step 'core'
try {
    New-Item -ItemType Directory -Force -Path $NsDir | Out-Null
    # Copy-Item -Force replaces only the files the repo has: your config, secrets, models and logs stay.
    Copy-Item -Path "$Repo\desktop\*" -Destination $NsDir -Recurse -Force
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
    Result 'core' 'ok' $(if ($Eng -ne $NsDir) { "$NsDir (= $Eng)" } else { $NsDir })
} catch { Result 'core' 'FAILED' $_.Exception.Message; Stop-Transcript | Out-Null; Write-Output "log: $log"; Done; exit 1 }

# ---- 2. Engines ----
Step 'engines'
if (-not (Wanted 'engines')) { Result 'engines' 'skipped' '' }
else {
    foreach ($e in $Engines) {
        $dir = "$NsDir\$($e.dir)"
        if (Test-Path -LiteralPath "$dir\$($e.exe)") { Result $e.name 'ok' 'already installed (kept)'; continue }
        $tmp = Join-Path $env:TEMP "northstar-$($e.dir)-$(Get-Random)"
        try {
            $found = Find-Release $e.repo $e.main $e.tag
            if (-not $found) { throw "$($e.name)$(if ($e.tag) { " $($e.tag) has" } else { "'s last releases have" }) no Windows CUDA 12 build. docs\INSTALL.md step 4 says how to add one by hand." }
            $rel = $found.rel; $main = $found.main
            $rt = Select-ReleaseAsset $rel.assets $e.runtime
            New-Item -ItemType Directory -Force -Path "$tmp\main", "$tmp\rt", $dir | Out-Null
            Write-Output "  $($e.name) $($rel.tag_name): $($main.name)$(if ($rt) { " + $($rt.name)" })"
            $sum = Get-Asset $main "$tmp\main.zip"; Expand-Archive -LiteralPath "$tmp\main.zip" -DestinationPath "$tmp\main" -Force
            $exe = Get-ChildItem -LiteralPath "$tmp\main" -Recurse -Filter $e.exe | Select-Object -First 1
            if (-not $exe) { throw "$($main.name) has no $($e.exe). docs\INSTALL.md step 4 says what to do." }
            if ($rt) { $null = Get-Asset $rt "$tmp\rt.zip"; Expand-Archive -LiteralPath "$tmp\rt.zip" -DestinationPath "$tmp\rt" -Force }
            # Every file of the build next to the exe (it needs its DLLs beside it), then the CUDA runtime DLLs.
            Copy-Item -Path "$($exe.DirectoryName)\*" -Destination $dir -Recurse -Force
            Get-ChildItem -LiteralPath "$tmp\rt" -Recurse -Filter *.dll | Copy-Item -Destination $dir -Force
            $out = Native { & "$dir\$($e.exe)" $e.check 2>&1 } | Select-Object -First 3
            if ($LASTEXITCODE -eq -1073741515) { throw "$($e.exe) is missing a DLL (CUDA runtime?): $out" }   # 0xC0000135
            Result $e.name 'ok' "$($rel.tag_name), $sum"
        } catch { Result $e.name 'FAILED' $_.Exception.Message }
        finally { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }
    }
}

# ---- 3. Tools: uv and ffmpeg (voice, music and Clip need them) ----
if ((Wanted 'audio') -or (Wanted 'clip')) {
    Step 'tools'
    try {
        if (-not (Test-Path -LiteralPath "$NsDir\tools\uv\uv.exe")) {   # the same download as tools\setup-audio.ps1
            $zip = Join-Path $env:TEMP 'northstar-uv.zip'
            Native { & curl.exe -L --fail -s -S --retry 3 -o $zip 'https://github.com/astral-sh/uv/releases/latest/download/uv-x86_64-pc-windows-msvc.zip' 2>&1 } | Out-Null
            if ($LASTEXITCODE) { throw "uv download failed (curl exit $LASTEXITCODE)" }
            Expand-Archive -LiteralPath $zip -DestinationPath "$NsDir\tools\uv" -Force; Remove-Item -LiteralPath $zip -Force
        }
        if (Run-Script "$NsDir\tools\install-ffmpeg.ps1") { throw 'tools\install-ffmpeg.ps1 failed (see above)' }
        Result 'tools' 'ok' "uv $((Native { & "$NsDir\tools\uv\uv.exe" --version 2>&1 }) -replace '^uv ', ''), ffmpeg"
    } catch { Result 'tools' 'FAILED' $_.Exception.Message }
}

# ---- 4. Voice and music ----
Step 'audio'
if (-not (Wanted 'audio')) { Result 'audio' 'skipped' '' }
else {
    Write-Output "  a few GB of downloads; details in $NsDir\logs\audio-setup.log"
    $null = Run-Script "$NsDir\tools\setup-audio.ps1"   # logs to a file and goes on after a failed step: the check below decides
    $miss = @("$NsDir\audio\voice\.venv\Scripts\python.exe", "$NsDir\audio\ace-step\.venv") | Where-Object { -not (Test-Path -LiteralPath $_) }
    if ($miss) { Result 'audio' 'FAILED' "missing $($miss -join ', '): read $NsDir\logs\audio-setup.log" } else { Result 'audio' 'ok' 'voice and music' }
}

# ---- 5. Clip ----
Step 'clip'
if (-not (Wanted 'clip')) { Result 'clip' 'skipped' '' }
elseif (-not (Test-Path -LiteralPath "$NsDir\tools\ffmpeg\bin\ffmpeg.exe")) { Result 'clip' 'FAILED' 'needs uv and ffmpeg, which did not install (see tools above)' }
else {
    if (Run-Script "$NsDir\tools\setup-clip.ps1") { Result 'clip' 'FAILED' 'tools\setup-clip.ps1 stopped (see above)' } else { Result 'clip' 'ok' '' }
}

# ---- 6. Gateway ----
Step 'gateway'
try {
    $task = 'Northstar Gateway'
    if (-not (Get-ScheduledTask -TaskName $task -ErrorAction SilentlyContinue)) {   # as in docs\INSTALL.md step 7
        $a = New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$NsDir\gateway.ps1`""
        # Starts with the computer. Windows lets nobody set that up for another account (tried in every way on GitHub, Dec
        # 2026: access denied), so there it starts when that account signs in.
        $tr = if ($who.me) { New-ScheduledTaskTrigger -AtStartup } else { New-ScheduledTaskTrigger -AtLogOn -User $who.name }
        $pr = if ($who.me) { New-ScheduledTaskPrincipal -UserId $who.name -LogonType S4U -RunLevel Highest } else { New-ScheduledTaskPrincipal -UserId $who.name -LogonType Interactive -RunLevel Limited }
        $s = New-ScheduledTaskSettingsSet -ExecutionTimeLimit 0 -RestartCount 999 -RestartInterval (New-TimeSpan -Minutes 1) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable
        Register-ScheduledTask $task -Action $a -Trigger $tr -Principal $pr -Settings $s | Out-Null
    }
    # An account without administrator rights can't listen on the port before it is reserved (setup-no-admin.ps1 does it again at the end).
    if (-not $gt -and -not $who.me) { Native { & netsh http add urlacl "url=http://+:$Port/" "sddl=D:(A;;GX;;;$($who.sid))" 2>&1 } | Out-Null }
    # Restart, so the gateway runs the code just copied.
    if (Restart-Gateway) { Result 'gateway' 'ok' "http://127.0.0.1:$Port/" } else { Result 'gateway' 'FAILED' "no answer on port $Port after a minute: read $NsDir\logs\gateway.log" }
} catch { Result 'gateway' 'FAILED' $_.Exception.Message }

# ---- 6b. Shortcuts ----
Step 'shortcuts'
if ($NoShortcuts) { Result 'shortcuts' 'skipped' '' }
else {
    try {
        Copy-Item -LiteralPath "$Repo\northstar-icon.ico" -Destination "$NsDir\northstar.ico" -Force
        $r = Add-Shortcuts $Links "$NsDir\northstar.ico"
        # Windows keeps shortcut icons in a cache: ask it to redraw them, so a new icon shows without a sign-out.
        try { & "$env:WINDIR\System32\ie4uinit.exe" -show 2>$null } catch {}
        Result 'shortcuts' $r.state $r.note
    } catch { Result 'shortcuts' 'FAILED' $_.Exception.Message }
}

# ---- 7. Code (at this PC; on the tailnet too when Tailscale is set up) ----
Step 'code'
if (-not (Wanted 'code')) { Result 'code' 'skipped' '' }
else {
    try {
        if ($tsHost) {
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
        }
        # A fresh install: Code stays off until its wall is up and tested, also when a step before that stops.
        if (-not $have.code -and -not (Get-AgentWall)) { Set-AgentWall 'unfinished' 'its set-up stopped half way' }
        if (Run-Script "$NsDir\tools\setup-code.ps1") { throw 'tools\setup-code.ps1 stopped (see above)' }
        if (Run-Script "$NsDir\tools\setup-agent-user.ps1") { throw 'the agent''s wall is not complete (see above), so Code stays off. Everything else works' }
        # The gateway reads publicHost and what is installed when it starts.
        if (-not (Restart-Gateway)) { throw "the gateway did not come back: read $NsDir\logs\gateway.log" }
        $where = if ($tsHost) { "http://127.0.0.1:$Port and https://$tsHost" } else { "http://127.0.0.1:$Port (install Tailscale and run Install.cmd again to use it from your phone or laptop)" }
        Result 'code' 'ok' "$where; your Code sign-in password: $NsDir\secrets\opencode-password.txt"
    } catch { Result 'code' 'FAILED' $_.Exception.Message }
}

# ---- 8. Gateway rights: without admin unless -GatewayAsAdmin ----
# The task is registered as admin in step 6 (it can't listen on its port without the reservation this makes). The
# script gives your account just the port and Code's house rules folder, sets the task to normal rights, lets your
# account start and stop the Northstar tasks (the agent's, made in step 7, too), restarts the gateway and asks it which
# rights it really has: Windows can give a task more than it asks for.
Step 'rights'
try {
    $gt = Get-ScheduledTask -TaskName 'Northstar Gateway' -ErrorAction SilentlyContinue
    if (-not $gt) { throw 'there is no gateway task (see gateway above)' }
    if ($GatewayAsAdmin) {
        if ($gt.Principal.RunLevel -eq 'Highest') { Result 'rights' 'ok' 'the gateway runs as administrator (-GatewayAsAdmin)' }
        elseif (Run-Script "$NsDir\tools\setup-no-admin.ps1" @('-Undo')) { throw 'tools\setup-no-admin.ps1 -Undo stopped (see above)' }
        else { Result 'rights' 'ok' 'the gateway runs as administrator again (-GatewayAsAdmin)' }
    } else {
        switch (Run-Script "$NsDir\tools\setup-no-admin.ps1") {
            0 { Result 'rights' 'ok' 'the gateway runs without administrator rights' }
            3 { Result 'rights' 'admin' 'Windows gave the gateway administrator rights although its task asks for normal ones. Northstar works as before (docs\SECURITY.md, Gateway rights)' }
            default { throw "tools\setup-no-admin.ps1 stopped (see above). Install.cmd -GatewayAsAdmin keeps the gateway as administrator" }
        }
    }
} catch { Result 'rights' 'FAILED' $_.Exception.Message }

# ---- Summary ----
$failed = @($Results | Where-Object { $_.state -eq 'FAILED' })
Write-Output ''
Write-Output "Northstar install finished in $([int]((Get-Date) - $t0).TotalMinutes) min$(if ($failed) { " with $($failed.Count) problem(s)" }):"
$Results | ForEach-Object { Write-Output ("  {0,-7} {1}{2}" -f $_.state, $_.part, $(if ($_.note) { ": $($_.note)" })) }
if ($failed) { Write-Output 'Fix what it says and paste the install line again (or run Install.cmd): parts that are already installed are kept.' }
Stop-Transcript | Out-Null
Write-Output "log: $log"
if (@($Results | Where-Object { $_.part -eq 'gateway' -and $_.state -eq 'ok' }).Count) {
    Write-Output "Open http://127.0.0.1:$Port/ in your browser. The welcome screen helps you pick a model."
    if (-not $Yes -and $who.me) { Start-Process explorer.exe "http://127.0.0.1:$Port/" }   # through Explorer, so the browser doesn't run as admin
}
Done
exit [int][bool]$failed
