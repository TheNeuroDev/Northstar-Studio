# C:\Northstar\Engine\gw\health.ps1 - dot-sourced by C:\Northstar\Engine\gateway.ps1 (shares its variables and functions).
# ---------------- Health: is Northstar OK? ----------------
#   GET /gw/health   read-only, no GPU, cached for 60 s
#   {status: ok|warn, problems: [plain-English lines], version, deployed, started, uptime_h, disk_free_gb, errors_24h,
#    last_errors: [up to 8 log lines], folders: {MB per folder}, strays: [leftover helper processes], logs: {MB}}
# The weekly check and tests\smoke.ps1 read it. pid is the gateway's own process, for tests\northstar_processes.ps1. Log rotation lives here too.
$GatewayStarted = Get-Date
$HealthCache = @{ at = [DateTime]::MinValue; value = $null }

# gateway.log -> gateway.log.1 .. .5 once it passes 10 MB (checked at start, every 500 lines and daily).
function Rotate-Log($file, [long]$max = 10MB, [int]$keep = 5) {
    try {
        if (-not (Test-Path -LiteralPath $file) -or (Get-Item -LiteralPath $file).Length -lt $max) { return }
        for ($i = $keep - 1; $i -ge 1; $i--) { if (Test-Path -LiteralPath "$file.$i") { Move-Item -LiteralPath "$file.$i" "$file.$($i + 1)" -Force } }
        Move-Item -LiteralPath $file "$file.1" -Force
    } catch {}
}
# Each Clip, 3D and mesh job has a log of its own, and Music's and the search's can be from before they were told to write no text.
# One that nothing has written to for a week goes; one in use can't.
function Prune-Logs {
    Get-ChildItem -Path "$LogDir\clip-*.log", "$LogDir\cad-*.log", "$LogDir\mesh-*.log", "$LogDir\music-server.log*", "$Root\search\searxng.log" -File -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -ne 'clip-setup.log' -and $_.Name -ne 'cad-setup.log' -and $_.LastWriteTime -lt (Get-Date).AddDays(-7) } | Remove-Item -Force -ErrorAction SilentlyContinue
}
function Tail-Lines($file, [long]$bytes = 2MB) {
    if (-not (Test-Path -LiteralPath $file)) { return @() }
    $fs = New-Object IO.FileStream($file, [IO.FileMode]::Open, [IO.FileAccess]::Read, ([IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete))
    try {
        if ($fs.Length -gt $bytes) { [void]$fs.Seek(-$bytes, 'End') }
        $txt = (New-Object IO.StreamReader($fs, $Utf8)).ReadToEnd()
    } finally { $fs.Dispose() }
    return @($txt -split "`r?`n")
}
function Dir-MB($dir) {
    if (-not $dir -or -not (Test-Path -LiteralPath $dir)) { return 0 }
    $sum = (Get-ChildItem -LiteralPath $dir -Recurse -File -Force -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum
    return [Math]::Round([double]$sum / 1MB, 1)
}
function Health {
    if (((Get-Date) - $HealthCache.at).TotalSeconds -lt 60 -and $HealthCache.value) { return $HealthCache.value }
    $problems = New-Object System.Collections.ArrayList

    # Errors in the last 24 hours (a cancel is not an error).
    $since = (Get-Date).AddDays(-1).ToString('yyyy-MM-dd HH:mm:ss')
    $errs = @(foreach ($f in "$LogDir\gateway.log.1", "$LogDir\gateway.log") {
        Tail-Lines $f | Where-Object { $_.Length -gt 19 -and $_.Substring(0, 19) -ge $since -and $_ -match '(?i)error|failed|timed out|never arrived|did not' -and $_ -notmatch 'failed: Cancelled\.' }
    })
    if ($errs.Count -gt 20) { [void]$problems.Add("$($errs.Count) errors in the gateway log in the last 24 hours") }

    $free = 0; try { $free = [Math]::Round((New-Object IO.DriveInfo($Root.Substring(0, 1))).AvailableFreeSpace / 1GB, 1) } catch {}
    if ($free -lt 30) { [void]$problems.Add("only $free GB free on the Northstar drive") }

    $folders = [ordered]@{
        clip_uploads = [double](Dir-MB "$ClipDir\uploads"); clip_work = [double]((Dir-MB "$ClipDir\home\media") + (Dir-MB "$ClipDir\home\work"))
        studio_trash = [double](Dir-MB $Trash); chats_trash = [double](Dir-MB "$Chats\.trash"); logs = [double](Dir-MB $LogDir)
    }
    if ($folders.clip_uploads -gt 5120) { [void]$problems.Add("$([int]($folders.clip_uploads / 1024)) GB of clip uploads left behind") }

    # Helper processes with no job to belong to (a cancel or crash that didn't clean up).
    $strays = @()
    if (-not (Clip-Running)) {
        $strays = @(Get-CimInstance Win32_Process -Filter "Name='ffmpeg.exe' OR Name='python.exe'" -ErrorAction SilentlyContinue |
            Where-Object { $_.Name -ne 'python.exe' -or $_.CommandLine -like '*clip_run.py*' } |
            ForEach-Object { "$($_.Name) pid $($_.ProcessId), started $(if ($_.CreationDate) { $_.CreationDate.ToString('MMM d HH:mm') })" })
        # ffmpeg is also used by the music engine while it saves a song
        if (@($Tasks.Values | Where-Object { $_.kind -eq 'music' -and $_.status -eq 'running' }).Count) { $strays = @($strays | Where-Object { $_ -notlike 'ffmpeg*' }) }
    }
    if ($strays.Count) { [void]$problems.Add("$($strays.Count) leftover helper process(es): $($strays -join '; ')") }

    if ($DoorWhy) { [void]$problems.Add("the front door is not in use: $DoorWhy") }

    $logs = [ordered]@{}
    foreach ($n in 'gateway.log', 'chat-debug.log') { $p = "$LogDir\$n"; $logs[$n] = [double]$(if (Test-Path -LiteralPath $p) { [Math]::Round((Get-Item -LiteralPath $p).Length / 1MB, 1) } else { 0 }) }
    if ($logs['gateway.log'] -gt 12) { [void]$problems.Add('gateway.log is not being rotated') }

    $deployed = ''; try { $deployed = ([IO.File]::ReadAllLines("$Root\DEPLOYED.txt") | Select-Object -First 2) -join ' / ' } catch {}
    # Plain .NET types only: the JSON serializer fails on PowerShell-wrapped strings ("circular reference").
    $v = [ordered]@{
        status = [string]$(if ($problems.Count) { 'warn' } else { 'ok' }); problems = [string[]]@($problems | ForEach-Object { [string]$_ })
        version = [string](Get-Version); deployed = [string]$deployed; started = $GatewayStarted.ToString('yyyy-MM-dd HH:mm:ss'); uptime_h = [double][Math]::Round(((Get-Date) - $GatewayStarted).TotalHours, 1)
        disk_free_gb = [double]$free; errors_24h = [int]$errs.Count; last_errors = [string[]]@($errs | Select-Object -Last 8 | ForEach-Object { [string]$_ })
        pid = [int]$PID; admin = [bool]$IsAdmin; folders = $folders; strays = [string[]]@($strays | ForEach-Object { [string]$_ }); logs = $logs; checked = (Get-Date).ToString('yyyy-MM-dd HH:mm:ss')
    }
    $HealthCache.at = Get-Date; $HealthCache.value = $v
    return $v
}
Rotate-Log "$LogDir\gateway.log"
