# Pull-only, versioned backup of the host PC's Northstar folder ({Studio,Chats,Data,Code,Engine}) to this second PC.
# The host's folder is desktopDataRoot in northstar.config.json (default C:\Northstar).
# Of Engine only what nobody can download again: your settings, Code skills and profile (config), the voices you cloned, the
# power history, your own 3D model set-ups (mesh) and Code's chats. A list of what comes along, not of what stays: a new
# program folder, or a file with keys in it (agent\run.json holds GitHub's and the add-ons'), can't slip in. The programs come
# back with the install line, the models with a download (the list is in Engine\config\MODELS.md). Everywhere left out: secrets
# folders, .env files, Python environments and model weights.
# Code's chats are one database that OpenCode keeps open. A copy of an open one can be torn, so they come along while Code is
# off; until then this looks again every hour. Without the agent's own account they lie in your user folder
# (.local\share\opencode, with those of an OpenCode of your own): that is Code-chats\ in the copy.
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

# The host's listing: what is there (name -> size and time), where Code-chats\ comes from, and what a program has open right now.
function Read-List([string]$text) {
    $r = @{ now = @{}; from = ''; busy = @() }
    foreach ($line in $text -split "`n") {
        if (-not $line) { continue }
        $p = $line -split "`t"
        if ($p[0] -eq '<from') { $r.from = $p[1] } elseif ($p[0] -eq '<busy') { $r.busy += $p[1] } else { $r.now[$p[0]] = "$($p[1])`t$($p[2])" }
    }
    return $r
}
# What to fetch, and what is gone there. What is open there is neither: its last copy stays as it is.
function Get-Changes($list, $old, [string]$cur) {
    $open = { param($k) @($list.busy | Where-Object { $k.StartsWith($_, [StringComparison]::OrdinalIgnoreCase) }).Count -gt 0 }
    foreach ($k in @($old.Keys)) { if (& $open $k) { $list.now[$k] = $old[$k] } }
    return @{ changed = @($list.now.Keys | Where-Object { -not (& $open $_) -and ($old[$_] -ne $list.now[$_] -or -not (Test-Path -LiteralPath "$cur\$_")) }); deleted = @($old.Keys | Where-Object { -not $list.now.ContainsKey($_) }) }
}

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
$want = '^(Studio|Chats|Data|Code|Code-chats)\\|^Engine\\(VERSION|DEPLOYED\.txt)$|^Engine\\(config|energy|mesh|audio\\voices)\\|^Engine\\agent\\home\\data\\opencode\\'
$skip = '^Data\\(northstar\.db|in-use)|(^|\\)(secrets|\.venv|__pycache__|models--[^\\]+)\\|\.(safetensors|bin|pt|pth|ckpt|gguf|onnx)$|(^|\\)\.env[^\\]*$'
function Add($dir, $as) {
  if (-not (Test-Path -LiteralPath $dir)) { return }
  $n = (Get-Item -LiteralPath $dir -Force).FullName.Length
  Get-ChildItem -LiteralPath $dir -Recurse -File -Force | ForEach-Object {
    $rel = $as + $_.FullName.Substring($n)
    if ($rel -notmatch $want -or $rel -match $skip -or ($rel -match '^(Code-chats|Engine\\agent)\\' -and $rel -notmatch '\\(opencode[^\\]*\.db(-wal|-shm)?$|storage\\)')) { return }
    [void]$sb.Append($rel).Append("`t").Append($_.Length).Append("`t").Append([long]($_.LastWriteTimeUtc - [datetime]'1970-01-01').TotalSeconds).Append("`n")
  }
}
foreach ($d in 'Studio','Chats','Data','Code') { Add "__SRC__\$d" $d }
foreach ($d in 'VERSION','DEPLOYED.txt','config','energy','mesh','audio\voices') { Add "__SRC__\Engine\$d" "Engine\$d" }
$own = "$env:USERPROFILE\.local\share\opencode"
[void]$sb.Append("<from`t$own`t`n")
foreach ($c in @("__SRC__\Engine\agent\home\data\opencode", 'Engine\agent\home\data\opencode'), @($own, 'Code-chats')) {
  $open = $false
  foreach ($f in Get-ChildItem -LiteralPath $c[0] -Filter 'opencode*.db' -File) { try { [IO.File]::Open($f.FullName, 'Open', 'Read', 'None').Close() } catch { $open = $true } }
  if ($open) { [void]$sb.Append("<busy`t$($c[1])\`t`n") } else { Add $c[0] $c[1] }
}
[Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($sb.ToString()))
'@
    $remote = $remote.Replace('__SRC__', $Src)
    $enc = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($remote))
    $b64 = (& $Ssh -o BatchMode=yes -o ConnectTimeout=15 $Host_ "powershell -NoProfile -EncodedCommand $enc" 2>$null) -join ''
    if ($LASTEXITCODE -ne 0 -or -not $b64) { Log 'Host PC not reachable; will retry next hour.'; exit 0 }
    $list = Read-List ([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($b64))); $now = $list.now
    if ($now.Count -eq 0) { Log 'Listing came back empty; refusing to treat everything as deleted.'; exit 1 }

    $old = @{}
    if (Test-Path $Manifest) { foreach ($l in Get-Content $Manifest -Encoding UTF8) { $p = $l -split "`t", 2; $old[$p[0]] = $p[1] } }
    $plan = Get-Changes $list $old $Cur; $changed = $plan.changed; $deleted = $plan.deleted
    $stamp = Get-Date -Format 'yyyy-MM-dd_HHmmss'
    $failed = @()

    # 2. Pull changed files into staging with one tar stream (cmd pipes are binary-safe; PS 5.1 pipes are not).
    if ($changed.Count) {
        $stage = "$Root\staging"; Remove-Item $stage -Recurse -Force -ErrorAction SilentlyContinue
        New-Item -ItemType Directory $stage | Out-Null
        # Paths go on the remote command line in batches (feeding tar a list on stdin over ssh stalls).
        # Start-Process redirects stdout straight to a file, so the tar bytes stay binary.
        $tarFile = "$Root\pull.tar"
        # Two places on the host: Northstar's folder, and the user folder's OpenCode chats (Code-chats\ here).
        foreach ($g in @{ from = $Src; to = $stage; files = @($changed | Where-Object { $_ -notlike 'Code-chats\*' }) }, @{ from = $list.from; to = "$stage\Code-chats"; files = @($changed | Where-Object { $_ -like 'Code-chats\*' } | ForEach-Object { $_.Substring(11) }) }) {
            if (-not $g.files.Count) { continue }
            New-Item -ItemType Directory -Force $g.to | Out-Null
            $batches = @(); $batch = @(); $len = 0
            foreach ($rel in $g.files) {
                $q = '\"' + ($rel -replace '\\', '/') + '\"'
                if ($len + $q.Length -gt 6000 -and $batch.Count) { $batches += , $batch; $batch = @(); $len = 0 }
                $batch += $q; $len += $q.Length + 1
            }
            if ($batch.Count) { $batches += , $batch }   # not $cur: PowerShell names are case-insensitive ($Cur)
            foreach ($b in $batches) {
                $args_ = "-o BatchMode=yes -o ConnectTimeout=15 -o ServerAliveInterval=30 $Host_ `"$Tar -cf - -C \`"$($g.from -replace '\\', '/')\`" $($b -join ' ')`""
                Start-Process $Ssh -ArgumentList $args_ -RedirectStandardOutput $tarFile -RedirectStandardError "$Root\pull.err" -NoNewWindow -Wait | Out-Null
                & $Tar -xf $tarFile -C $g.to 2>$null
            }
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
    # Before 2026-12-31 a file with keys in it came along (agent\run.json): its copies go, the dated ones too.
    Get-ChildItem $Cur, $Ver -Recurse -File -Force -Filter run.json -ErrorAction SilentlyContinue | Where-Object { $_.FullName -like '*\Engine\agent\run.json' } | Remove-Item -Force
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
    if ($list.busy.Count) { Log 'Code is running, so its chats did not come along: a copy of an open database can be torn. The next run looks again.'; exit 0 }
    Set-Content $okFile $stamp
} finally {
    # Put Tailscale back off, unless the Northstar window was opened meanwhile.
    if ($weUpped -and -not (Get-Process chrome -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$Repo\app\engine\*" })) { & $Ts down 2>$null | Out-Null }
}
