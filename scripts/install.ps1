# Installs Northstar on this PC in one go: double-click Install.cmd in the repo (it asks for administrator rights), or
# in an administrator PowerShell, from the repo folder:
#   powershell -ExecutionPolicy Bypass -File scripts\install.ps1                  everything (shows the plan, asks first)
#   ... -Skip clip,code                                                             leave parts out: engines, audio, clip, code
#   ... -Plan                                                                       only shows what it would do (no admin needed)
#   ... -Yes                                                                        no question (for scripts)
#   ... -NoShortcuts                                                               no Desktop / Start menu shortcuts (otherwise it asks)
#   ... -Folder D:\Northstar                                                       where Northstar goes (default C:\Northstar)
#   ... -GatewayAsAdmin                                                             keep the gateway running as administrator
#   ... -Gpu amd                                                                    use AMD's engine builds whatever card is found
#                                                                                   (nvidia, amd, or auto to find it again; kept
#                                                                                   as "gpu" in config\northstar.json)
# Safe to run again: parts already installed are kept, parts that failed are tried again, and the code is updated.
# In order (each part uses the repo's own setup script where there is one, so there is one way to install each thing):
#   0. checks     Windows, administrator, graphics card (desktop\gw\gpu.ps1), free disk, curl.exe and tar.exe
#   1. core       the engine folder <Folder>\Engine with this repo's desktop\ copied into it, its logs, secrets, models
#                 and image-models folders, and the Studio, Chats and Code folders beside it. Everything is in <Folder>.
#                 An older setup's C:\AI (a plain folder or a link) is used as it is, so an update never moves it.
#   2. engines    the newest Windows CUDA 12 builds of llama.cpp (Chat, Code) and stable-diffusion.cpp (Image), with
#                 their CUDA runtime, checked against the SHA-256 GitHub lists for each file. AMD (experimental): their
#                 Vulkan builds instead, in folders of their own, and each must see the graphics card
#   3. tools      uv (Python manager) and ffmpeg (tools\install-ffmpeg.ps1), used by voice, music and Clip
#   4. audio      voice and music engines (tools\setup-audio.ps1); their models are picked in setup's Your Studio step
#   5. clip       Studio > Clip (tools\setup-clip.ps1)
#   6. gateway    the "Northstar Gateway" task (starts at boot, as you), started and checked
#   7. code       OpenCode (tools\setup-code.ps1) and the agent user (tools\setup-agent-user.ps1): Code works at this PC
#                 (http://127.0.0.1:1240). With Tailscale installed and signed in, also publicHost in
#                 config\northstar.json and the page and Code on the tailnet (tailscale serve, ports 443 and 8443).
#   8. rights     the gateway runs WITHOUT administrator rights (tools\setup-no-admin.ps1: your account gets only the
#                 two things it needed admin for, its port and Code's house rules folder). Last, so the Code agent's
#                 tasks exist by then and your account may start them. -GatewayAsAdmin keeps it as administrator.
# No Chat, Code or image model is downloaded: the welcome screen on the page helps you pick one for this PC.
# To remove everything: Uninstall.cmd (or Manage > Uninstall Northstar on the page). Log: %TEMP%\northstar-install-*.log
param([string[]]$Skip = @(), [switch]$Plan, [switch]$Yes, [switch]$Pause, [string]$Folder = 'C:\Northstar', [switch]$NoShortcuts, [switch]$GatewayAsAdmin, [ValidateSet('', 'auto', 'nvidia', 'amd')][string]$Gpu = '')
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
# Engines Northstar downloads: the newest release of each, Windows x64, in the build for this graphics card
# (desktop\gw\gpu.ps1: CUDA 12 for NVIDIA, since CUDA 13 builds need a newer driver; Vulkan for AMD).
. "$Repo\desktop\gw\gpu.ps1"
function Get-Engines([string]$vendor) {
    $b = Get-GpuBuild $vendor
    return @(
        [ordered]@{ name = 'llama.cpp'; repo = 'ggml-org/llama.cpp'; dir = "llama.cpp$($b.suffix)"; exe = 'llama-server.exe'; check = '--version'; main = $b.llama.main; runtime = $b.llama.runtime; label = $b.label; device = $b.device },
        [ordered]@{ name = 'stable-diffusion.cpp'; repo = 'leejet/stable-diffusion.cpp'; dir = "sd$($b.suffix)"; exe = 'sd-server.exe'; check = '--help'; main = $b.sd.main; runtime = $b.sd.runtime; label = $b.label; device = $b.device }
    )
}
# Throws when a build that must see the graphics card ($e.device) doesn't: it would start, and run on the processor.
function Assert-EngineDevice($e, [string]$listed) {
    if ($e.device -and $listed -notmatch $e.device) { throw "$($e.name) can't see a graphics card it can use ($($e.label)). Update your graphics driver, then run Install.cmd again." }
}
# "gpu" in northstar.json, for before the engine folder's own scripts are there. '' = not set or unreadable.
function Read-GpuSetting([string]$dir) { try { return [string]([IO.File]::ReadAllText("$dir\config\northstar.json") | ConvertFrom-Json).gpu } catch { return '' } }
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
    for ($i = 0; $i -lt 60; $i++) { Start-Sleep -Seconds 1; try { $null = Invoke-RestMethod "http://127.0.0.1:$Port/gw/status" -TimeoutSec 3; return $true } catch {} }
    return $false
}
function Get-Json($url) {
    $t = Native { & curl.exe -fsSL -H 'Accept: application/vnd.github+json' -H 'User-Agent: northstar-install' $url 2>&1 }
    if ($LASTEXITCODE) { throw "could not read $url (curl exit $LASTEXITCODE)" }
    return (($t -join "`n") | ConvertFrom-Json)
}
# Sets one key of config\northstar.json and keeps the rest.
function Set-Setting([string]$key, $value) {
    $f = "$NsDir\config\northstar.json"; $cfg = [ordered]@{}
    if (Test-Path -LiteralPath $f) {
        $d = (New-Object System.Web.Script.Serialization.JavaScriptSerializer).DeserializeObject([IO.File]::ReadAllText($f))
        if ($d -isnot [System.Collections.IDictionary]) { throw "$f can't be read; fix or rename it, then run this again" }
        foreach ($k in $d.Keys) { $cfg[$k] = $d[$k] }
    }
    $cfg[$key] = $value
    [IO.File]::WriteAllText($f, ($cfg | ConvertTo-Json -Depth 10), $Utf8)
}
# The newest release of $repo with an asset that matches $pattern: @{ rel; main }, or $null. GitHub's "latest" alone is
# not enough: llama.cpp's is a version number (v1.2.0) without Windows builds, which are on its numbered builds (b12939).
function Find-Release([string]$repo, [string]$pattern) {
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

if ($MyInvocation.InvocationName -eq '.') { return }   # dot-sourced by tests\install_test.ps1, gpu_test.ps1 and vulkan_check.ps1: functions only

# ---- What is here now ----
$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
# The engine folder: <Folder>\Engine. Older setups kept it at C:\AI (a plain folder, or a link to the real folder):
# when that holds Northstar it is used as it is, so running this again updates it in place.
$old = Get-Item -LiteralPath 'C:\AI' -ErrorAction SilentlyContinue
$NsDir = if ($old -and (Test-Path -LiteralPath 'C:\AI\gateway.ps1')) { 'C:\AI' } else { "$Folder\Engine" }
$Eng = if ($NsDir -eq 'C:\AI' -and $old.Target) { @($old.Target)[0] } else { $NsDir }
$writePaths = ($NsDir -ne 'C:\AI') -and ($Folder -ne 'C:\Northstar') -and -not (Test-Path -LiteralPath "$NsDir\config\paths.json")
$vendor = Get-GpuVendor $(if ($Gpu) { $Gpu } else { Read-GpuSetting $NsDir })
$Engines = Get-Engines $vendor
$music = (Get-GpuSupport $vendor 'music') -ne 'no'   # ACE-Step is left out where it can't run
$free = [long](Get-PSDrive -Name ($env:SystemDrive.TrimEnd(':')) -ErrorAction SilentlyContinue).Free
$tsHost = ''
if (Test-Path -LiteralPath $Ts) {
    try { $st = (Native { & $Ts status --json 2>$null } | Out-String) | ConvertFrom-Json; if ($st.BackendState -eq 'Running') { $tsHost = ([string]$st.Self.DNSName).TrimEnd('.') } } catch {}
}
$have = [ordered]@{
    core = Test-Path -LiteralPath "$NsDir\gateway.ps1"
    engines = @($Engines | Where-Object { Test-Path -LiteralPath "$NsDir\$($_.dir)\$($_.exe)" }).Count -eq $Engines.Count
    tools = (Test-Path -LiteralPath "$NsDir\tools\uv\uv.exe") -and (Test-Path -LiteralPath "$NsDir\tools\ffmpeg\bin\ffmpeg.exe")
    audio = (Test-Path -LiteralPath "$NsDir\audio\voice\.venv\Scripts\python.exe") -and (-not $music -or (Test-Path -LiteralPath "$NsDir\audio\ace-step\.venv"))
    clip = Test-Path -LiteralPath "$NsDir\clip\.venv\Scripts\autoclip.exe"
    gateway = [bool](Get-ScheduledTask -TaskName 'Northstar Gateway' -ErrorAction SilentlyContinue)
    code = Test-Path -LiteralPath "$NsDir\tools\opencode\opencode.exe"
}

# Desktop and Start menu shortcuts that open the page in your browser (through Explorer, like the end of the install).
$Links = @((Join-Path ([Environment]::GetFolderPath('Desktop')) 'Northstar.lnk'), "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Northstar.lnk")
$haveLinks = @($Links | Where-Object { Test-Path -LiteralPath $_ }).Count -eq $Links.Count
Write-Output 'Northstar install: plan'
function Show($label, $text) { Write-Output ("  {0,-9} {1}" -f $label, $text) }
$state = { param($k) if ($have[$k]) { 'already here: checked and kept' } else { 'install' } }
Show 'checks' "Windows, admin $(if ($isAdmin) { 'yes' } else { 'NO' }), graphics card $(switch ($vendor) { 'nvidia' { 'NVIDIA' } 'amd' { 'AMD (experimental)' } default { 'NOT FOUND' } }), free on $env:SystemDrive $([math]::Round($free / 1GB)) GB"
Show 'core' "$(if ($have.core) { 'update the code in' } else { 'make' }) $NsDir$(if ($Eng -ne $NsDir) { " (= $Eng)" }); your settings and files are kept"
Show 'engines' $(if (-not (Wanted 'engines')) { 'skipped' } else { & $state 'engines' })
Show 'tools' $(if (-not ((Wanted 'audio') -or (Wanted 'clip'))) { 'skipped (audio and clip are skipped)' } else { & $state 'tools' })
Show 'audio' $(if (-not (Wanted 'audio')) { 'skipped' } else { "$(& $state 'audio')$(if (-not $music) { ' (voice only: music needs an NVIDIA card for now)' })" })
Show 'clip' $(if (-not (Wanted 'clip')) { 'skipped' } else { & $state 'clip' })
Show 'gateway' $(if ($have.gateway) { 'task exists: restarted' } else { 'register the "Northstar Gateway" task and start it' })
Show 'shortcuts' $(if ($NoShortcuts) { 'skipped' } elseif ($haveLinks) { 'Desktop and Start menu "Northstar": already there, kept' } else { 'Desktop and Start menu "Northstar", which opens the page (it asks first)' })
Show 'code' $(if (-not (Wanted 'code')) { 'skipped' } elseif (-not $tsHost) { "$(& $state 'code'), at this PC only (no Tailscale: phones and laptops can't reach it), with the agent user" } else { "$(& $state 'code'), at this PC and on https://$tsHost (port 443 and 8443), with the agent user" })
Show 'rights' $(if ($GatewayAsAdmin) { 'the gateway runs as administrator (-GatewayAsAdmin)' } else { 'the gateway runs without administrator rights (tools\setup-no-admin.ps1)' })
Write-Output '  No Chat, Code or image models are downloaded: pick them on the page''s welcome screen.'
if ($Plan) { Write-Output 'Nothing changed (plan only).'; Done; exit 0 }

# ---- 0. Checks ----
$stop = @()
if ($env:OS -ne 'Windows_NT') { $stop += 'Northstar runs on Windows 10 or 11 only.' }
if (-not $isAdmin) { $stop += 'Run this as administrator: double-click Install.cmd, or use an administrator PowerShell.' }
if ($vendor -eq 'none') { $stop += 'No supported graphics card found. Northstar''s engines need an NVIDIA card, or an AMD Radeon card (experimental), with its driver installed.' }
# A fresh install needs room for the engines (a rough figure: about 50 GB with voice, music and Clip; models need more).
if ($free -and $free -lt 50GB -and -not $have.core) { $stop += "Only $([math]::Round($free / 1GB)) GB free on $env:SystemDrive. The engines alone need about 50 GB; models need more." }
foreach ($x in 'curl.exe', 'tar.exe') { if (-not (Get-Command $x -ErrorAction SilentlyContinue)) { $stop += "$x is missing (it comes with Windows 10 and 11)." } }
if (-not (Test-Path -LiteralPath "$Repo\desktop\gateway.ps1")) { $stop += "Run this from the Northstar repo folder: $Repo\desktop is missing." }
if ($stop) { Write-Output ''; Write-Output 'Nothing changed:'; $stop | ForEach-Object { Write-Output "  - $_" }; Done; exit 1 }
if (-not $Yes) {
    if (-not [Environment]::UserInteractive -or [Console]::IsInputRedirected) { Write-Output 'Nothing changed. Run again with -Yes to install.'; exit 0 }
    if ((Read-Host 'Press Enter to install (type N to cancel)') -match '^\s*n') { Write-Output 'Cancelled. Nothing changed.'; Done; exit 0 }
    if (-not $NoShortcuts -and -not $haveLinks) { $NoShortcuts = (Read-Host 'Add Northstar to your Desktop and Start menu, so you never type the address? (Y/n)') -match '^\s*n' }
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
    New-Item -ItemType Directory -Force -Path "$NsDir\logs", "$NsDir\secrets", "$NsDir\models", "$NsDir\image-models", "$NsDir\config" | Out-Null
    if ($writePaths) {   # Studio, Chats and Code beside the engine, in the folder you chose
        $pj = [ordered]@{ code = "$Folder\Code"; studio = "$Folder\Studio"; chats = "$Folder\Chats" }
        [IO.File]::WriteAllText("$NsDir\config\paths.json", ($pj | ConvertTo-Json), $Utf8)
    }
    . "$NsDir\llm-config.ps1"; $p = Get-NorthstarPaths   # Studio, Chats and Code: where config\paths.json says, else C:\Northstar
    New-Item -ItemType Directory -Force -Path $p.studio, $p.chats, $p.code | Out-Null
    if ($Gpu -and $Gpu -ne (Read-GpuSetting $NsDir)) { Set-Setting 'gpu' $Gpu }
    Result 'core' 'ok' $(if ($Eng -ne $NsDir) { "$NsDir (= $Eng)" } else { $NsDir })
} catch { Result 'core' 'FAILED' $_.Exception.Message; Stop-Transcript | Out-Null; Write-Output "log: $log"; Done; exit 1 }

# ---- 2. Engines ----
Step 'engines'
if (-not (Wanted 'engines')) { Result 'engines' 'skipped' '' }
else {
    foreach ($e in $Engines) {
        $dir = "$NsDir\$($e.dir)"
        $see = { if ($e.device) { Assert-EngineDevice $e ((Native { & "$dir\$($e.exe)" --list-devices 2>&1 }) -join "`n") } }
        if (Test-Path -LiteralPath "$dir\$($e.exe)") { try { & $see; Result $e.name 'ok' 'already installed (kept)' } catch { Result $e.name 'FAILED' $_.Exception.Message }; continue }
        $tmp = Join-Path $env:TEMP "northstar-$($e.dir)-$(Get-Random)"
        try {
            $found = Find-Release $e.repo $e.main
            if (-not $found) { throw "$($e.name)'s last releases have no Windows $($e.label) build. docs\INSTALL.md step 4 says how to add one by hand." }
            $rel = $found.rel; $main = $found.main
            $rt = if ($e.runtime) { Select-ReleaseAsset $rel.assets $e.runtime }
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
            if ($LASTEXITCODE -eq -1073741515) { throw "$($e.exe) is missing a DLL ($($e.label) runtime?): $out" }   # 0xC0000135
            & $see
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
    $miss = @("$NsDir\audio\voice\.venv\Scripts\python.exe") + @(if ($music) { "$NsDir\audio\ace-step\.venv" }) | Where-Object { -not (Test-Path -LiteralPath $_) }
    if ($miss) { Result 'audio' 'FAILED' "missing $($miss -join ', '): read $NsDir\logs\audio-setup.log" } else { Result 'audio' 'ok' $(if ($music) { 'voice and music' } else { 'voice, on the processor (music needs an NVIDIA card for now)' }) }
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
        $pr = New-ScheduledTaskPrincipal -UserId "$env:USERDOMAIN\$env:USERNAME" -LogonType S4U -RunLevel Highest
        $s = New-ScheduledTaskSettingsSet -ExecutionTimeLimit 0 -RestartCount 999 -RestartInterval (New-TimeSpan -Minutes 1) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable
        Register-ScheduledTask $task -Action $a -Trigger (New-ScheduledTaskTrigger -AtStartup) -Principal $pr -Settings $s | Out-Null
    }
    # Restart, so the gateway runs the code just copied.
    if (Restart-Gateway) { Result 'gateway' 'ok' "http://127.0.0.1:$Port/" } else { Result 'gateway' 'FAILED' "no answer on port $Port after a minute: read $NsDir\logs\gateway.log" }
} catch { Result 'gateway' 'FAILED' $_.Exception.Message }

# ---- 6b. Shortcuts ----
Step 'shortcuts'
if ($NoShortcuts) { Result 'shortcuts' 'skipped' '' }
else {
    try {
        Copy-Item -LiteralPath "$Repo\northstar-icon.ico" -Destination "$NsDir\northstar.ico" -Force
        $sh = New-Object -ComObject WScript.Shell
        $kept = ''
        foreach ($l in $Links) {
            $x = $sh.CreateShortcut($l)
            # Another shortcut of the same name (the launcher's, or your own to a folder) is not ours: keep it.
            if ((Test-Path -LiteralPath $l) -and $x.Arguments -notlike "*127.0.0.1:$Port*") { $kept += " (kept your own $l)"; continue }
            $x.TargetPath = "$env:WINDIR\explorer.exe"; $x.Arguments = "http://127.0.0.1:$Port/"
            $x.IconLocation = "$NsDir\northstar.ico,0"; $x.Description = 'Open Northstar in your browser'; $x.Save()
        }
        # Windows keeps shortcut icons in a cache: ask it to redraw them, so a new icon shows without a sign-out.
        try { & "$env:WINDIR\System32\ie4uinit.exe" -show 2>$null } catch {}
        Result 'shortcuts' 'ok' "Northstar on your Desktop and in the Start menu$kept"
    } catch { Result 'shortcuts' 'FAILED' $_.Exception.Message }
}

# ---- 7. Code (at this PC; on the tailnet too when Tailscale is set up) ----
Step 'code'
if (-not (Wanted 'code')) { Result 'code' 'skipped' '' }
else {
    try {
        if ($tsHost) {
            # publicHost: the page's tailnet name. Other settings in northstar.json are kept.
            if ([string](Get-NorthstarCfg)['publicHost'] -ne $tsHost) { Set-Setting 'publicHost' $tsHost }
            Native { & $Ts serve --bg --https=443 "http://127.0.0.1:$Port" 2>&1 } | Out-Null
            if ($LASTEXITCODE) { throw 'tailscale serve failed: turn on HTTPS certificates in the Tailscale admin console' }
        }
        if (Run-Script "$NsDir\tools\setup-code.ps1") { throw 'tools\setup-code.ps1 stopped (see above)' }
        if (Run-Script "$NsDir\tools\setup-agent-user.ps1") { throw 'tools\setup-agent-user.ps1 stopped (see above)' }
        # The gateway reads publicHost and what is installed when it starts.
        if (-not (Restart-Gateway)) { throw "the gateway did not come back: read $NsDir\logs\gateway.log" }
        $where = if ($tsHost) { "http://127.0.0.1:$Port and https://$tsHost" } else { "http://127.0.0.1:$Port (install Tailscale and run Install.cmd again to use it from your phone or laptop)" }
        Result 'code' 'ok' "$where; your Code sign-in password: $NsDir\secrets\opencode-password.txt"
    } catch { Result 'code' 'FAILED' $_.Exception.Message }
}

# ---- 8. Gateway rights: without admin unless -GatewayAsAdmin ----
# The task is registered as admin in step 6 (it can't listen on its port without the reservation this makes). The
# script gives your account just the port and Code's house rules folder, sets the task to normal rights, lets your
# account start and stop the Northstar tasks (the agent's, made in step 7, too), restarts the gateway and checks it.
Step 'rights'
try {
    $gt = Get-ScheduledTask -TaskName 'Northstar Gateway' -ErrorAction SilentlyContinue
    if (-not $gt) { throw 'there is no gateway task (see gateway above)' }
    if ($GatewayAsAdmin) {
        if ($gt.Principal.RunLevel -eq 'Highest') { Result 'rights' 'ok' 'the gateway runs as administrator (-GatewayAsAdmin)' }
        elseif (Run-Script "$NsDir\tools\setup-no-admin.ps1" @('-Undo')) { throw 'tools\setup-no-admin.ps1 -Undo stopped (see above)' }
        else { Result 'rights' 'ok' 'the gateway runs as administrator again (-GatewayAsAdmin)' }
    } elseif (Run-Script "$NsDir\tools\setup-no-admin.ps1") { throw "tools\setup-no-admin.ps1 stopped (see above). Install.cmd -GatewayAsAdmin keeps the gateway as administrator" }
    else { Result 'rights' 'ok' 'the gateway runs without administrator rights' }
} catch { Result 'rights' 'FAILED' $_.Exception.Message }

# ---- Summary ----
$failed = @($Results | Where-Object { $_.state -eq 'FAILED' })
Write-Output ''
Write-Output "Northstar install finished in $([int]((Get-Date) - $t0).TotalMinutes) min$(if ($failed) { " with $($failed.Count) problem(s)" }):"
$Results | ForEach-Object { Write-Output ("  {0,-7} {1}{2}" -f $_.state, $_.part, $(if ($_.note) { ": $($_.note)" })) }
if ($failed) { Write-Output 'Fix what it says and run Install.cmd again: parts that are already installed are kept.' }
Stop-Transcript | Out-Null
Write-Output "log: $log"
if (@($Results | Where-Object { $_.part -eq 'gateway' -and $_.state -eq 'ok' }).Count) {
    Write-Output "Open http://127.0.0.1:$Port/ in your browser. The welcome screen helps you pick a model."
    if (-not $Yes) { Start-Process explorer.exe "http://127.0.0.1:$Port/" }   # through Explorer, so the browser doesn't run as admin
}
Done
exit [int][bool]$failed
