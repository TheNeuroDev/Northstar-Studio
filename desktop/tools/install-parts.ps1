# Installs the parts of Northstar the page is waiting for, one after the other, without a window. What to install and how
# far it is: <Engine>\install (tools\install-state.ps1). Log: <Engine>\logs\install-<kind>.log
#   -Kind parts   Chat's engine, pictures, voice, music, Clip, 3D CAD. The gateway starts this (gw\install.ps1) as you,
#                 without administrator rights, and again by itself after a restart. A cut-off download goes on.
#   -Kind code    Code and its wall, which make a Windows account and so need administrator rights. Started by the installer
#                 (scripts\install.ps1), through the task "Northstar Setup" when you are an administrator: it goes on after
#                 a restart, and removes itself once Code is set up.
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
# Engines Northstar downloads, Windows x64, CUDA 12 (CUDA 13 builds need a newer driver): the newest release, or the one in
# 'tag'. stable-diffusion.cpp has a tag because later releases (from 2026-11-24) have no /sdcpp/v1/models/load and
# /sdcpp/v1/upscale, which Northstar uses for every picked model and for Upscale. Move it only together with gw\engines.ps1.
$Engines = @(
    [ordered]@{ key = 'llm'; name = 'llama.cpp'; repo = 'ggml-org/llama.cpp'; dir = 'llama.cpp'; exe = 'llama-server.exe'; check = '--version'
                main = '^llama-.*-bin-win-cuda-?12[\d.]*-x64\.zip$'; runtime = '^cudart-llama-bin-win-cuda-?12[\d.]*-x64\.zip$' },
    [ordered]@{ key = 'image'; name = 'stable-diffusion.cpp'; repo = 'leejet/stable-diffusion.cpp'; dir = 'sd'; exe = 'sd-server.exe'; check = '--help'; tag = 'master-1117-0d71f96'
                main = '^sd-.*-bin-win-cuda-?12[\d.]*-x64\.zip$'; runtime = '^cudart-sd-bin-win-cu(da-?)?12[\d.]*-x64\.zip$' }
)
# Runs a program. Windows PowerShell turns a program's error output into an error, which 'Stop' would end this script
# on (llama-server prints its version there): inside here it is plain text, and $LASTEXITCODE says how it went.
function Native([scriptblock]$run) { $ErrorActionPreference = 'Continue'; & $run }
function Get-Json($url) {
    $t = Native { & curl.exe -fsSL --connect-timeout 30 --retry 3 -H 'Accept: application/vnd.github+json' -H 'User-Agent: northstar-install' $url 2>&1 }
    if ($LASTEXITCODE -eq 22) { throw 'GitHub did not say which version is the newest: it may have had too many questions from your network. Try again in an hour.' }
    if ($LASTEXITCODE) { throw "GitHub could not be reached. Check this computer's internet connection, then try again. (curl $LASTEXITCODE)" }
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
    $found = Find-Release $e.repo $e.main $e.tag
    if (-not $found) { throw "$($e.name)$(if ($e.tag) { " $($e.tag) has" } else { "'s last releases have" }) no Windows CUDA 12 build. docs\INSTALL.md step 4 says how to add one by hand." }
    $main = $found.main; $rt = Select-ReleaseAsset $found.rel.assets $e.runtime
    Get-Asset $main "$dl\$($main.name)" "$($e.name) $($found.rel.tag_name)"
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
    $ran = [bool](Get-Process opencode -ErrorAction SilentlyContinue)
    if ($ran) { Get-ScheduledTask -TaskName $AgentTask -ErrorAction SilentlyContinue | Stop-ScheduledTask -ErrorAction SilentlyContinue; Get-Process opencode -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep 1 }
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
        Set-InstallPart $key 'ok'; Write-Output "$key is in after $([int]((Get-Date) - $t).TotalSeconds) s"
    } catch { Set-InstallPart $key 'failed' '' 0 0 $_.Exception.Message; Write-Output "$key FAILED after $([int]((Get-Date) - $t).TotalSeconds) s: $($_.Exception.Message) ($($_.InvocationInfo.ScriptName):$($_.InvocationInfo.ScriptLineNumber))" }
}
try { Stop-Transcript | Out-Null } catch {}
$lock.ReleaseMutex(); $lock.Dispose()
$c = Get-InstallPart 'code'
if ($Kind -eq 'code' -and $c -and $c['state'] -eq 'ok') { Unregister-ScheduledTask -TaskName $InstallTask -Confirm:$false -ErrorAction SilentlyContinue }
