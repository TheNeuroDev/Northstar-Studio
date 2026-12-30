# Pull-only, versioned backup of the host PC's Northstar folder ({Studio,Chats,Data,Code,Engine}) to this second PC.
# The host's folder is desktopDataRoot in northstar.config.json (default C:\Northstar).
# Engine = the app itself: engines, settings, scripts. Left out: model weights (re-download them; the list is in
# Engine\config\MODELS.md), secrets, logs, deploy backups, Python environments and download caches (setup scripts
# rebuild those), and the clip engine's work files.
# Only two things run on the host PC, both read-only: a file listing and `tar -c` (stdout).
# Layout: <laptopRoot>\Backups\Host\current\  = latest copy
#         <laptopRoot>\Backups\Host\versions\<stamp>\  = files that were changed or deleted at that run
# A delete on the desktop never reaches this copy: the file moves to versions\ here.
# Scheduled hourly by register-backup-task.ps1; does real work at most once per 20 h unless -Force.
param([switch]$Force, [int]$KeepDays = 180)
$ErrorActionPreference = 'Continue'   # native ssh/tar stderr must not throw in PS 5.1; moves use -ErrorAction Stop
$Repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)   # this script lives in scripts\extras
$Northstar = . (Join-Path $Repo 'scripts\northstar-config.ps1')   # northstar.config.json (your values; not in git)
$Root = Join-Path $Northstar.laptopRoot 'Backups\Host'
$Src = if ($Northstar.desktopDataRoot) { "$($Northstar.desktopDataRoot)".TrimEnd('\') } else { 'C:\Northstar' }
if ($Src -notmatch '^[A-Za-z]:\\[A-Za-z0-9_.\\-]*$') { throw "northstar.config.json: desktopDataRoot must be a plain folder path like C:\Northstar, not '$Src'." }
$Cur = "$Root\current"; $Ver = "$Root\versions"; $Manifest = "$Root\manifest.tsv"; $Log = "$Root\backup.log"
$Ssh = 'C:\Windows\System32\OpenSSH\ssh.exe'; $Tar = 'C:\Windows\System32\tar.exe'
$Host_ = $Northstar.desktopSsh
$Ts = 'C:\Program Files\Tailscale\tailscale.exe'
New-Item -ItemType Directory -Force $Cur, $Ver | Out-Null
function Log($m) { $l = "$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss') $m"; Add-Content $Log $l -Encoding UTF8; Write-Host $l }

$mutex = New-Object Threading.Mutex($false, 'NorthstarBackup')
if (-not $mutex.WaitOne(0)) { exit 0 }   # another run is in progress
$okFile = "$Root\last-success.txt"
if (-not $Force -and (Test-Path $okFile) -and ((Get-Date) - (Get-Item $okFile).LastWriteTime).TotalHours -lt 20) { exit 0 }

# The Northstar launcher turns Tailscale off when its window closes; connect for the run, then put it back.
$weUpped = $false
if ((Test-Path $Ts) -and -not ((& $Ts status --json 2>$null) -match '"BackendState": "Running"')) {
    & $Ts up 2>$null | Out-Null; Start-Sleep -Seconds 5; $weUpped = $true
}
try {
    # 1. Listing (read-only). Base64 of UTF-8 so non-ASCII names survive the console.
    $remote = @'
$ErrorActionPreference='SilentlyContinue'; $ProgressPreference='SilentlyContinue'
$sb = New-Object Text.StringBuilder
$skip = '^Data\\(northstar\.db|in-use)|^Engine\\(secrets|logs|archive|code-home|dl|models|image-models)\\|^Engine\\clip\\hf\\|\.(safetensors|bin|pt|pth|ckpt|gguf|onnx)$|\\models--[^\\]+\\|^Engine\\tools\\uv-cache\\|^Engine\\clip\\(\.venv|home|uploads)\\|^Engine\\audio\\[^\\]+\\\.venv\\|\\__pycache__\\'
foreach ($d in 'Studio','Chats','Data','Code','Engine') {
  Get-ChildItem "__SRC__\$d" -Recurse -File -Force | ForEach-Object {
    $rel = $_.FullName.Substring(__SRCLEN__)   # strip '<host folder>\'
    if ($rel -match '(^|\\)secrets(\\|$)' -or $_.Name -like '.env*' -or $rel -match $skip) { return }
    [void]$sb.Append($rel).Append("`t").Append($_.Length).Append("`t").Append([long]($_.LastWriteTimeUtc - [datetime]'1970-01-01').TotalSeconds).Append("`n")
  }
}
[Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($sb.ToString()))
'@
    $remote = $remote.Replace('__SRCLEN__', [string]($Src.Length + 1)).Replace('__SRC__', $Src)
    $enc = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($remote))
    $b64 = (& $Ssh -o BatchMode=yes -o ConnectTimeout=15 $Host_ "powershell -NoProfile -EncodedCommand $enc" 2>$null) -join ''
    if ($LASTEXITCODE -ne 0 -or -not $b64) { Log 'Host PC not reachable; will retry next hour.'; exit 0 }
    $now = @{}
    foreach ($line in [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($b64)) -split "`n") {
        if ($line) { $p = $line -split "`t"; $now[$p[0]] = "$($p[1])`t$($p[2])" }
    }
    if ($now.Count -eq 0) { Log 'Listing came back empty; refusing to treat everything as deleted.'; exit 1 }

    $old = @{}
    if (Test-Path $Manifest) { foreach ($l in Get-Content $Manifest -Encoding UTF8) { $p = $l -split "`t", 2; $old[$p[0]] = $p[1] } }
    $changed = @($now.Keys | Where-Object { $old[$_] -ne $now[$_] -or -not (Test-Path -LiteralPath "$Cur\$_") })
    $deleted = @($old.Keys | Where-Object { -not $now.ContainsKey($_) })
    $stamp = Get-Date -Format 'yyyy-MM-dd_HHmmss'
    $failed = @()

    # 2. Pull changed files into staging with one tar stream (cmd pipes are binary-safe; PS 5.1 pipes are not).
    if ($changed.Count) {
        $stage = "$Root\staging"; Remove-Item $stage -Recurse -Force -ErrorAction SilentlyContinue
        New-Item -ItemType Directory $stage | Out-Null
        # Paths go on the remote command line in batches (feeding tar a list on stdin over ssh stalls).
        # Start-Process redirects stdout straight to a file, so the tar bytes stay binary.
        $batches = @(); $batch = @(); $len = 0
        foreach ($rel in $changed) {
            $q = '\"' + ($rel -replace '\\', '/') + '\"'
            if ($len + $q.Length -gt 6000 -and $batch.Count) { $batches += , $batch; $batch = @(); $len = 0 }
            $batch += $q; $len += $q.Length + 1
        }
        if ($batch.Count) { $batches += , $batch }   # not $cur: PowerShell names are case-insensitive ($Cur)
        $tarFile = "$Root\pull.tar"
        foreach ($b in $batches) {
            $args_ = "-o BatchMode=yes -o ConnectTimeout=15 -o ServerAliveInterval=30 $Host_ `"$Tar -cf - -C $($Src -replace '\\', '/') $($b -join ' ')`""
            Start-Process $Ssh -ArgumentList $args_ -RedirectStandardOutput $tarFile -RedirectStandardError "$Root\pull.err" -NoNewWindow -Wait | Out-Null
            & $Tar -xf $tarFile -C $stage 2>$null
        }
        Remove-Item $tarFile, "$Root\pull.err" -ErrorAction SilentlyContinue
        foreach ($rel in $changed) {
            $src = "$stage\$rel"
            # The cost ledger is rewritten every few seconds, so its size moves between the listing and the copy.
            $live = $rel -like 'Engine\energy\*'
            if (-not (Test-Path -LiteralPath $src) -or (-not $live -and (Get-Item -LiteralPath $src).Length -ne [long]($now[$rel] -split "`t")[0])) { $failed += $rel; continue }
            $dst = "$Cur\$rel"
            if (Test-Path -LiteralPath $dst) { $v = "$Ver\$stamp\$rel"; New-Item -ItemType Directory -Force (Split-Path $v) | Out-Null; Move-Item -LiteralPath $dst $v -ErrorAction Stop }
            New-Item -ItemType Directory -Force (Split-Path $dst) | Out-Null
            Move-Item -LiteralPath $src $dst -ErrorAction Stop
        }
        Remove-Item $stage -Recurse -Force -ErrorAction SilentlyContinue
    }
    # 3. Deleted on the host PC: keep the last copy under versions\<stamp>\.
    foreach ($rel in $deleted) {
        $dst = "$Cur\$rel"
        if (Test-Path -LiteralPath $dst) { $v = "$Ver\$stamp\$rel"; New-Item -ItemType Directory -Force (Split-Path $v) | Out-Null; Move-Item -LiteralPath $dst $v -ErrorAction Stop }
    }
    # 4. Manifest = what current\ now holds (failed files are left out, so they retry next run).
    $lines = foreach ($k in $now.Keys) { if ($failed -notcontains $k) { "$k`t$($now[$k])" } elseif ($old.ContainsKey($k)) { "$k`t$($old[$k])" } }
    [IO.File]::WriteAllLines($Manifest, [string[]]$lines, (New-Object Text.UTF8Encoding $false))
    # 5. Retention.
    Get-ChildItem $Ver -Directory | Where-Object { $_.CreationTime -lt (Get-Date).AddDays(-$KeepDays) } | Remove-Item -Recurse -Force
    # Big files (over 1 GB) in versions are kept 30 days only.
    Get-ChildItem $Ver -Directory | Where-Object { $_.CreationTime -lt (Get-Date).AddDays(-30) } | ForEach-Object { Get-ChildItem $_.FullName -Recurse -File | Where-Object Length -gt 1GB | Remove-Item -Force }

    $mb = '{0:N0}' -f ((Get-ChildItem $Cur -Recurse -File -Force | Measure-Object Length -Sum).Sum / 1MB)
    Log "OK: $($now.Count) files ($mb MB), pulled $($changed.Count - $failed.Count), deleted-upstream $($deleted.Count), failed $($failed.Count)"
    foreach ($f in $failed) { Log "  failed: $f" }
    if ($failed.Count) { exit 1 }
    Set-Content $okFile $stamp
} finally {
    # Put Tailscale back off, unless the Northstar window was opened meanwhile.
    if ($weUpped -and -not (Get-Process chrome -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$Repo\app\engine\*" })) { & $Ts down 2>$null | Out-Null }
}
