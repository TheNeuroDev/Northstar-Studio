# Installs the parts of Northstar the page is waiting for, one after the other, without a window. What to install and how
# far it is: <Engine>\install (tools\install-state.ps1). Log: <Engine>\logs\install-<kind>.log
#   -Kind parts   Chat's engine, pictures, voice, music, Clip, 3D CAD. The gateway starts this (gw\install.ps1) as you,
#                 without administrator rights, and again by itself after a restart. A cut-off download goes on.
#   -Kind code    Code and its wall, which make a Windows account and so need administrator rights. Started by the gateway
#                 where Windows gave it those rights (an administrator's own Northstar), else by the installer
#                 (scripts\install.ps1), which has them.
param([ValidateSet('parts', 'code')][string]$Kind = 'parts')
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
. "$PSScriptRoot\install-state.ps1"
$Root = $InstallRoot
$Log = "$Root\logs\install-$Kind.log"

# The newest release's asset whose name matches $pattern, or $null. $assets: GitHub's release JSON 'assets'.
function Select-ReleaseAsset($assets, [string]$pattern) {
    @($assets | Where-Object { $_.name -match $pattern } | Sort-Object { $_.name.Length }) | Select-Object -First 1
}
# Engines Northstar downloads, Windows x64, CUDA 12 (CUDA 13 builds need a newer driver): the newest release, and the one in
# 'known' (name, bytes, SHA-256 of its files, as GitHub lists them) when GitHub doesn't say which is the newest: it answers
# only so many questions an hour for everyone behind one internet address. The tests install the known one: move it when a
# newer one has been tried. 'pinned' takes the known one always, without asking. stable-diffusion.cpp is pinned because
# later releases (from 2026-11-24) have no /sdcpp/v1/models/load and /sdcpp/v1/upscale, which Northstar uses for every
# picked model and for Upscale. Move it only together with gw\engines.ps1.
$Engines = @(
    [ordered]@{ key = 'llm'; name = 'llama.cpp'; repo = 'ggml-org/llama.cpp'; dir = 'llama.cpp'; exe = 'llama-server.exe'; check = '--version'
                known = @{ tag = 'b13893'; files = @(@('llama-b13893-bin-win-cuda-12.4-x64.zip', 394642923, '8a340bae4b7ea95479e48589e78eb62eef196ed95821f7b794573a35a8a173ea'),
                    @('cudart-llama-bin-win-cuda-12.4-x64.zip', 391443627, '8c79a9b226de4b3cacfd1f83d24f962d0773be79f1e7b75c6af4ded7e32ae1d6')) }
                main = '^llama-.*-bin-win-cuda-?12[\d.]*-x64\.zip$'; runtime = '^cudart-llama-bin-win-cuda-?12[\d.]*-x64\.zip$' },
    [ordered]@{ key = 'image'; name = 'stable-diffusion.cpp'; repo = 'leejet/stable-diffusion.cpp'; dir = 'sd'; exe = 'sd-server.exe'; check = '--help'; pinned = $true
                known = @{ tag = 'master-1117-0d71f96'; files = @(@('sd-master-0d71f96-bin-win-cuda12-x64.zip', 413016565, 'b2db431b50e5c5b87c25b6b52006627eae866193634112f68c57daf7c1c8cb0d'),
                    @('cudart-sd-bin-win-cu12-x64.zip', 563452046, 'fe20366827d357c00797eebb58244dddab7fd9a348d70090c3871004c320f38d')) }
                main = '^sd-.*-bin-win-cuda-?12[\d.]*-x64\.zip$'; runtime = '^cudart-sd-bin-win-cu(da-?)?12[\d.]*-x64\.zip$' }
)
# Runs a program. Windows PowerShell turns a program's error output into an error, which 'Stop' would end this script
# on (llama-server prints its version there): inside here it is plain text, and $LASTEXITCODE says how it went.
function Native([scriptblock]$run) { $ErrorActionPreference = 'Continue'; & $run }
# One question to GitHub, asked once: there is a version to fall back on. No --retry: GitHub can say "come back in an hour".
function Get-Json($url) {
    $t = Native { & curl.exe -fsSL --connect-timeout 15 --max-time 30 -H 'Accept: application/vnd.github+json' -H 'User-Agent: northstar-install' $url 2>&1 }
    if ($LASTEXITCODE) { throw "no answer from GitHub (curl $LASTEXITCODE): $(@($t)[-1])" }
    return (($t -join "`n") | ConvertFrom-Json)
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
# Which release of an engine to install: @{ rel; main; known }, known = $true when GitHub gave no newest one to take.
function Get-EngineRelease($e) {
    $why = ''; $found = $null
    if (-not $e.pinned) { try { $found = Find-Release $e.repo $e.main; if (-not $found) { $why = 'its last releases have no Windows CUDA 12 build' } } catch { $why = "$($_.Exception.Message)" } }
    if ($found) { $found.known = $false; return $found }
    if ($why) { Write-Host "$($e.name): $why. The known version is used: $($e.known.tag)" }
    $files = @($e.known.files | ForEach-Object { [pscustomobject]@{ name = $_[0]; size = [long]$_[1]; digest = "sha256:$($_[2])"; browser_download_url = "https://github.com/$($e.repo)/releases/download/$($e.known.tag)/$($_[0])" } })
    return @{ rel = [pscustomobject]@{ tag_name = $e.known.tag; assets = $files }; main = (Select-ReleaseAsset $files $e.main); known = [bool]$why }
}
# Downloads one release asset and checks it against the SHA-256 GitHub lists for it (newer releases list one).
function Get-Asset($asset, $dest, $text) {
    Get-File $asset.browser_download_url $dest $text ([long]$asset.size)
    if ([string]$asset.digest -match '^sha256:([0-9a-fA-F]{64})$' -and (Get-FileHash -Algorithm SHA256 -LiteralPath $dest).Hash -ne $Matches[1]) {
        Remove-Item -LiteralPath $dest -Force; throw "$($asset.name) is not the file GitHub lists (SHA-256), so it was thrown away. Try again."
    }
}
function Install-Engine($e) {
    $dir = "$Root\$($e.dir)"; $dl = "$InstallDir\download"; $tmp = "$dl\$($e.dir)"
    Say-Install "looking up $($e.name)"
    $found = Get-EngineRelease $e
    $main = $found.main; $rt = Select-ReleaseAsset $found.rel.assets $e.runtime
    Get-Asset $main "$dl\$($main.name)" "$($e.name) $($found.rel.tag_name)$(if ($found.known) { ' (a tested version: GitHub can''t name the newest right now)' })"
    if ($rt) { Get-Asset $rt "$dl\$($rt.name)" 'the CUDA files it needs' }
    Say-Install "unpacking $($e.name)"
    if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp -Recurse -Force }
    try {
        Expand-Archive -LiteralPath "$dl\$($main.name)" -DestinationPath "$tmp\main" -Force
        $exe = Get-ChildItem -LiteralPath "$tmp\main" -Recurse -Filter $e.exe | Select-Object -First 1
        if (-not $exe) { throw "$($main.name) has no $($e.exe). docs\INSTALL.md step 4 says what to do." }
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
        # Every file of the build next to the exe (it needs its DLLs beside it), then the CUDA runtime DLLs.
        Copy-Item -Path "$($exe.DirectoryName)\*" -Destination $dir -Recurse -Force
        if ($rt) { Expand-Archive -LiteralPath "$dl\$($rt.name)" -DestinationPath "$tmp\rt" -Force; Get-ChildItem -LiteralPath "$tmp\rt" -Recurse -Filter *.dll | Copy-Item -Destination $dir -Force }
    } finally { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }
    $out = Native { & "$dir\$($e.exe)" $e.check 2>&1 } | Select-Object -First 3
    if ($LASTEXITCODE -eq -1073741515) { throw "$($e.exe) is missing a DLL (CUDA runtime?): $out" }   # 0xC0000135
    Remove-Item -LiteralPath (@("$dl\$($main.name)") + @(if ($rt) { "$dl\$($rt.name)" })) -Force
}
function Install-Part([string]$key) {
    if ($key -in 'llm', 'image') { Install-Engine ($Engines | Where-Object { $_.key -eq $key }); return }
    if ($key -in 'music', 'clip') { & "$PSScriptRoot\install-ffmpeg.ps1" }
    switch ($key) {
        'cad' { & "$PSScriptRoot\setup-uv.ps1"; & "$PSScriptRoot\setup-cad.ps1" }
        'clip' { & "$PSScriptRoot\setup-uv.ps1"; & "$PSScriptRoot\setup-clip.ps1" }
        default { & "$PSScriptRoot\setup-audio.ps1" -Only $key }
    }
}
# One of Code's setup scripts in a PowerShell of its own, so its errors and exits stay its own. Its lines go to the log, and
# the ones that mark a step to the page. Its exit code.
function Run-Script($file, [string[]]$a = @()) {
    $words = [ordered]@{ '^\s*user ' = 'making a Windows account for its agent'; '^\s*locked ' = "locking Northstar's own folders"; 'keeping the agent out of (\S+)' = 'keeping its agent out of your other files (minutes on a full drive)'; '^== |PASS|break' = 'trying to break out, to see that it holds' }
    Native { & powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $file @a 2>&1 | ForEach-Object {
        $l = "$_"; Write-Host "    $l"; foreach ($w in $words.Keys) { if ($l -match $w) { Say-Install $words[$w]; break } } } }
    return $LASTEXITCODE
}
function Install-Code {
    . "$Root\llm-config.ps1"
    # A fresh install: Code stays off until its wall is up and tested, also when a step before that stops.
    if (-not (Test-InstallPart 'code') -and -not (Get-AgentWall)) { Set-AgentWall 'unfinished' 'its set-up stopped half way' }
    $ran = [bool]@(Get-OwnProcess opencode).Count   # yours, started from another folder, is left alone
    if ($ran) { Get-ScheduledTask -TaskName $AgentTask -ErrorAction SilentlyContinue | Stop-ScheduledTask -ErrorAction SilentlyContinue; Get-OwnProcess opencode | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep 1 }
    if (Run-Script "$PSScriptRoot\setup-code.ps1") { throw "OpenCode could not be set up. More in $Log" }
    if (Run-Script "$PSScriptRoot\setup-agent-user.ps1") { throw "The wall around its agent is not complete, so Code stays off. Everything else works. More in $Log" }
    # What setup-no-admin.ps1 gave your account before these existed. Not when the gateway is kept as administrator.
    if ((Get-ScheduledTask -TaskName 'Northstar Gateway').Principal.RunLevel -ne 'Highest' -and (Run-Script "$PSScriptRoot\setup-no-admin.ps1" @('-KeepRunning'))) { throw "Your account did not get to start Code. More in $Log" }
    if ($ran) { $null = Run-Script "$Root\mode.ps1" @('workspace') }
}

if ($MyInvocation.InvocationName -eq '.') { return }   # dot-sourced by tests\install_test.ps1: functions only

try { $lock = New-Object Threading.Mutex($false, (Get-InstallLockName $Kind)); $mine = $lock.WaitOne(0) } catch [Threading.AbandonedMutexException] { $mine = $true } catch { $mine = $false }
if (-not $mine) { exit 0 }   # another one is at it
[void][IO.Directory]::CreateDirectory("$Root\logs")
try { Start-Transcript -LiteralPath $Log -Append | Out-Null } catch {}
try { (Get-Process -Id $PID).PriorityClass = 'BelowNormal' } catch {}   # the page goes first; what this starts inherits it
$todo = if ($Kind -eq 'code') { @('code') } else { @($InstallParts.Keys | Where-Object { $_ -ne 'code' }) }
while ($true) {
    # Looked up again each time: a part can be left out or added on the page while others are installed. 'running' without an
    # installer is one that was cut off.
    $key = $todo | Where-Object { $p = Get-InstallPart $_; $p -and $p['state'] -in 'waiting', 'running' } | Select-Object -First 1
    if (-not $key) { break }
    $env:NORTHSTAR_PART = $key; $t = Get-Date
    Write-Output "$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss') $key"
    Set-InstallPart $key 'running' 'starting'
    try {
        if ($key -eq 'code') { Install-Code } else { Install-Part $key }
        if (-not (Test-InstallPart $key)) { throw "Something is missing after its set-up. More in $Log" }
        if ($key -in 'voice', 'music', 'clip', 'cad') { Say-Install 'tidying up'; Clear-SetupCache }
        Set-InstallPart $key 'ok'; Write-Output "$key is in after $([int]((Get-Date) - $t).TotalSeconds) s"
    } catch { Set-InstallPart $key 'failed' '' 0 0 "$($_.Exception.Message)$(if (Test-SmartAppControl) { ' Smart App Control is on in Windows and may have blocked it.' })"; Write-Output "$key FAILED after $([int]((Get-Date) - $t).TotalSeconds) s: $($_.Exception.Message) ($($_.InvocationInfo.ScriptName):$($_.InvocationInfo.ScriptLineNumber))" }
}
try { Stop-Transcript | Out-Null } catch {}
$lock.ReleaseMutex(); $lock.Dispose()
