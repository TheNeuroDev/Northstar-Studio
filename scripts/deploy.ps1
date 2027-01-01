# Push Northstar Studio from this project folder to the desktop (C:\Northstar\Engine): over SSH from a second machine, or directly
# when run on the desktop itself (desktopSsh 'local', or this PC's own name or IP, in northstar.config.json).
#
#   powershell -ExecutionPolicy Bypass -File scripts\deploy.ps1            # deploy everything
#   powershell -ExecutionPolicy Bypass -File scripts\deploy.ps1 -WebOnly   # just the page (no restart)
#   ... -Force      skip the safety checks below (uncommitted files, branch, busy, lock); use only in an emergency
#   ... -SkipTests  skip tests\run.ps1 fast (emergencies only)
#   ... -NoWait     refuse at once instead of waiting up to 10 minutes for running jobs to finish
#
# Safety rules (each one stopped a real problem):
#   - Only committed code on the live branch ships (northstar.config.json "liveBranch", default main).
#     Two assistants can share this folder; shipping uncommitted files shipped each other's half-done work.
#   - A lock file on the desktop (C:\Northstar\Engine\deploy.lock) stops two deploys at once.
#   - A gateway restart ends every running job (they live in its memory), so a deploy that restarts the
#     gateway waits until nothing is generating, answering, clipping or switching models.
#   - Live files (page, gateway, gw\, tools\ scripts, audio\ scripts) are backed up first. Keeps the 10 newest
#     backups plus the newest one of each of the last 5 weeks. C:\Northstar\Engine\DEPLOYED.txt says what is live.
#   - After copying, tests\smoke.ps1 runs. If it fails, the backup is put back (scripts\rollback.ps1).
#
# The page (desktop\web) is read fresh on every request, so page changes are live immediately.
# If gateway.ps1, llm-config.ps1 or gw\*.ps1 changed, the "Northstar Gateway" scheduled task is restarted.
param([switch]$WebOnly, [switch]$Force, [switch]$NoWait, [switch]$SkipTests)

$ErrorActionPreference = 'Stop'
$Northstar = . (Join-Path $PSScriptRoot 'northstar-config.ps1')   # northstar.config.json (your values; not in git)
$DesktopHost = $Northstar.desktopSsh                 # you@<desktop Tailscale IP or name>
$PublicUrl = "$($Northstar.publicUrl)".TrimEnd('/')
$LiveBranch = if ($Northstar.liveBranch) { [string]$Northstar.liveBranch } else { 'main' }
$Ssh = 'C:\Windows\System32\OpenSSH\ssh.exe'   # Windows OpenSSH (uses the ssh-agent key)
$Scp = 'C:\Windows\System32\OpenSSH\scp.exe'
$DR = $Northstar.desktopRoot   # the Northstar folder on the desktop (northstar.config.json desktopRoot, default C:\Northstar\Engine)
$Repo = Split-Path -Parent $PSScriptRoot
$Src = Join-Path $Repo 'desktop'

$Local = [bool]$Northstar.desktopLocal   # running on the desktop itself: same steps, no SSH
function Remote($script) {
    $ErrorActionPreference = 'Continue'   # an error line of the other computer is only text here: with 'Stop' it would end this script half way
    $enc = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes("`$ProgressPreference='SilentlyContinue'; $script"))
    if ($Local) { & powershell -NoProfile -EncodedCommand $enc 2>$null | Where-Object { $_ -notmatch '#< CLIXML|<Objs' }; return }
    & $Ssh -o BatchMode=yes -o ConnectTimeout=8 $DesktopHost "powershell -NoProfile -EncodedCommand $enc" 2>$null |
        Where-Object { $_ -notmatch '#< CLIXML|<Objs' }
}
# What the gateway is doing right now, or $null if it can't be reached.
function Busy-Reason {
    try { $s = Invoke-RestMethod -UseBasicParsing -TimeoutSec 10 "$PublicUrl/gw/status" } catch { return $null }
    $why = @()
    $busy = [int]$s.busy; if ($s.queue) { $busy -= [int]$s.waiting }   # what waits in the front door's list is still there after a restart
    if ($busy -gt 0) { $why += "$busy job(s) running" }
    if ([int]$s.answering -gt 0) { $why += 'a chat answer is being written' }
    if ($s.clip) { $why += 'a clip job is running' }
    if ($s.switching -and $s.switching.stage -notin 'done', 'error') { $why += "loading the $($s.switching.engine) engine" }
    return ($why -join ', ')
}

Write-Host "Deploying Northstar Studio to $(if ($Local) { "this PC ($DR)" } else { $DesktopHost }) ..."

# 1. Only committed code on the live branch.
$git = Get-Command git -ErrorAction SilentlyContinue
if (-not $git) {   # a portable Git (MinGit) that isn't on PATH
    $mg = Join-Path $env:LOCALAPPDATA 'Programs\MinGit\cmd\git.exe'
    if (Test-Path $mg) { Set-Alias git $mg -Scope Script; $git = Get-Command git -ErrorAction SilentlyContinue }
}
$commit = 'unknown'; $branch = 'unknown'; $dirty = ''
if ($git) {
    function Ask-Git { $ErrorActionPreference = 'Continue'; (& git -C $Repo @args 2>$null | Out-String).Trim() }   # '' in a folder that is no clone
    $branch = Ask-Git rev-parse --abbrev-ref HEAD
    $commit = Ask-Git rev-parse --short HEAD
    $dirty = Ask-Git status --porcelain desktop
    if ($dirty) {
        Write-Host '  uncommitted files under desktop\:'; $dirty -split "`n" | ForEach-Object { Write-Host "    $_" }
        if (-not $Force) { throw 'commit (or stash) these first; nothing deployed. Another assistant may be working in this folder.' }
        Write-Host '  -Force: deploying them anyway'
    }
    if ($branch -ne $LiveBranch) {
        if (-not $Force) { throw "this folder is on branch '$branch', the live branch is '$LiveBranch'. Merge into $LiveBranch first; nothing deployed." }
        Write-Host "  -Force: deploying branch $branch"
    }
} elseif (-not $Force) { throw 'git not found, so the commit check cannot run; use -Force to deploy anyway' }

# The Northstar launcher disconnects a laptop from Tailscale when the Northstar window closes: reconnect first.
# (Not on the desktop itself: its Tailscale is left alone.)
$Ts = 'C:\Program Files\Tailscale\tailscale.exe'
if (-not $Local -and (Test-Path $Ts) -and -not ((& $Ts status --json 2>$null) -match '"BackendState": "Running"')) {
    & $Ts up | Out-Null; Start-Sleep -Seconds 2; Write-Host '  connected Tailscale'
}

# 2. Fast tests (tests\run.ps1 fast): every script parses, page JavaScript check, md() fuzz, and the page against a
#    fake gateway at desktop and phone size. A broken gateway.ps1 takes the live site down. -SkipTests: emergencies only.
if ($SkipTests) { Write-Host '  -SkipTests: fast tests skipped' }
else {
    $out = & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $Repo 'tests\run.ps1') fast 2>&1
    $code = $LASTEXITCODE
    $out | Where-Object { "$_" -match '^== |FAIL|line \d+:' } | ForEach-Object { Write-Host "  $_" }
    if ($code) { throw 'the fast tests failed; nothing deployed (run tests\run.ps1 fast to see everything)' }
}

# 3. Will the gateway restart? Compare the local gateway files with the live ones.
$hashCmd = "Get-ChildItem $DR\gateway.ps1, $DR\llm-config.ps1, $DR\gw\*.ps1 -ErrorAction SilentlyContinue | ForEach-Object { `$_.Name + '=' + (Get-FileHash -LiteralPath `$_.FullName).Hash }"
$before = @(Remote $hashCmd | ForEach-Object { "$_".Trim() } | Where-Object { $_ } | Sort-Object)
$new = @(Get-ChildItem "$Src\gateway.ps1", "$Src\llm-config.ps1", "$Src\gw\*.ps1" | ForEach-Object { $_.Name + '=' + (Get-FileHash -LiteralPath $_.FullName).Hash })
$restart = -not $WebOnly -and [bool]@($new | Where-Object { $_ -notin $before }).Count   # by name: the two computers may list the files in another order
if ($restart) { Write-Host '  gateway files changed: the gateway will restart' }

# 4. Don't cut off running work.
if ($restart -and -not $Force) {
    $deadline = (Get-Date).AddMinutes($(if ($NoWait) { 0 } else { 10 }))
    while ($true) {
        $why = Busy-Reason
        if ($null -eq $why) { Write-Host '  could not read /gw/status (gateway down?): going ahead'; break }
        if (-not $why) { break }
        if ((Get-Date) -ge $deadline) { throw "Northstar is busy ($why). Try again later, or use -Force to cut it off; nothing deployed." }
        Write-Host "  waiting: $why"; Start-Sleep -Seconds 15
    }
}

# 5. Lock, so two deploys can't overlap. A lock older than 30 minutes is a leftover and is taken over.
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$me = "$env:COMPUTERNAME $stamp"
$lock = (Remote @"
`$f = '$DR\deploy.lock'
if ((Test-Path `$f) -and ((Get-Date) - (Get-Item `$f).LastWriteTime).TotalMinutes -lt 30) { 'LOCKED ' + (Get-Content `$f -Raw) }
else { Set-Content -Path `$f -Value '$me' -NoNewline; 'OK' }
"@ | Out-String).Trim()
if ($lock -ne 'OK') {
    if (-not $Force) { throw "another deploy is running ($($lock -replace '^LOCKED ', '')); nothing deployed" }
    Write-Host "  -Force: ignoring the deploy lock ($lock)"
    Remote "Set-Content -Path $DR\deploy.lock -Value '$me' -NoNewline" | Out-Null
}

$ok = $false
try {
    # 6. Back up the live files. Roll back = scripts\rollback.ps1 deploy-<stamp>.
    Remote @"
`$b = '$DR\archive\deploy-$stamp'
New-Item -ItemType Directory -Force $DR\web, $DR\audio, $DR\gw, $DR\tools, $DR\skills, "`$b\web", "`$b\gw", "`$b\tools", "`$b\audio", "`$b\skills" | Out-Null
Copy-Item $DR\*.ps1 `$b\ -ErrorAction SilentlyContinue
Copy-Item $DR\DEPLOYED.txt `$b\ -ErrorAction SilentlyContinue
Copy-Item $DR\web\* "`$b\web\" -ErrorAction SilentlyContinue
Copy-Item $DR\gw\* "`$b\gw\" -ErrorAction SilentlyContinue
Get-ChildItem $DR\tools -File | Where-Object { `$_.Extension -in '.ps1', '.js', '.py' } | Copy-Item -Destination "`$b\tools\" -ErrorAction SilentlyContinue
Get-ChildItem $DR\audio -File | Copy-Item -Destination "`$b\audio\" -ErrorAction SilentlyContinue
Get-ChildItem $DR\skills -File | Copy-Item -Destination "`$b\skills\" -ErrorAction SilentlyContinue
# Keep the 10 newest backups plus the newest of each of the last 5 weeks.
`$all = @(Get-ChildItem $DR\archive -Directory -Filter 'deploy-*' | Where-Object { `$_.Name -match '^deploy-\d{8}-\d{6}' } | Sort-Object Name -Descending)
`$keep = @{}; `$all | Select-Object -First 10 | ForEach-Object { `$keep[`$_.Name] = 1 }
`$cal = [Globalization.CultureInfo]::InvariantCulture.Calendar
`$all | Group-Object { `$d = [datetime]::ParseExact(`$_.Name.Substring(7, 8), 'yyyyMMdd', `$null); "`$(`$d.Year)-`$(`$cal.GetWeekOfYear(`$d, 'FirstFourDayWeek', 'Monday'))" } |
    Select-Object -First 5 | ForEach-Object { `$keep[`$_.Group[0].Name] = 1 }
`$all | Where-Object { -not `$keep[`$_.Name] } | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
"@ | Out-Null
    Write-Host "  backup of the live files: $DR\archive\deploy-$stamp"

    # 7. Copy. One zip and one scp instead of a new SSH connection per file.
    $stage = Join-Path $env:TEMP "northstar-deploy-$stamp"
    New-Item -ItemType Directory -Force "$stage\web" | Out-Null
    Get-ChildItem "$Src\web" -File | Copy-Item -Destination "$stage\web\"
    if (-not $WebOnly) {
        New-Item -ItemType Directory -Force "$stage\gw", "$stage\tools", "$stage\audio" | Out-Null
        foreach ($f in 'gateway.ps1', 'llm-config.ps1', 'mode.ps1') { Copy-Item "$Src\$f" "$stage\" }
        Get-ChildItem "$Src\gw" -File | Where-Object { $_.Extension -in '.ps1', '.json' } | Copy-Item -Destination "$stage\gw\"   # .json: picker-families.json
        Get-ChildItem "$Src\tools" -File | Where-Object { $_.Extension -in '.ps1', '.js', '.py' } | Copy-Item -Destination "$stage\tools\"
        if (Test-Path "$Src\audio") { Get-ChildItem "$Src\audio" -File | Copy-Item -Destination "$stage\audio\" }
        if (Test-Path "$Src\skills") { New-Item -ItemType Directory -Force "$stage\skills" | Out-Null; Get-ChildItem "$Src\skills" -File -Filter *.md | Copy-Item -Destination "$stage\skills\" }
    }
    $zip = "$stage.zip"; $staged = @(Get-ChildItem $stage -Recurse -File).Count
    Compress-Archive -Path "$stage\*" -DestinationPath $zip -Force
    if ($Local) { Copy-Item -LiteralPath $zip "$DR\archive\incoming-$stamp.zip" -Force }
    else {
        & $Scp -q -o BatchMode=yes $zip "${DesktopHost}:$($DR -replace '\\', '/')/archive/incoming-$stamp.zip"
        if ($LASTEXITCODE) { throw 'copy to the host computer failed; nothing changed on the live site' }
    }
    $placed = Remote @"
`$z = '$DR\archive\incoming-$stamp.zip'; `$x = '$DR\archive\incoming-$stamp'
Expand-Archive -LiteralPath `$z -DestinationPath `$x -Force
foreach (`$d in 'web', 'gw', 'tools', 'audio', 'skills') { if (Test-Path "`$x\`$d") { New-Item -ItemType Directory -Force "$DR\`$d" | Out-Null; Get-ChildItem "`$x\`$d" -File | Copy-Item -Destination "$DR\`$d\" -Force } }
Get-ChildItem `$x -File -Filter *.ps1 | Where-Object Name -ne 'gateway.ps1' | Copy-Item -Destination $DR\ -Force
if (Test-Path "`$x\gateway.ps1") { Copy-Item "`$x\gateway.ps1" $DR\ -Force }   # last: it needs the gw\ files above
`$all = @(Get-ChildItem `$x -Recurse -File)
`$not = @(`$all | Where-Object { `$t = '$DR' + `$_.FullName.Substring(`$x.Length); `$h = Get-FileHash -LiteralPath `$t -ErrorAction SilentlyContinue; -not `$h -or `$h.Hash -ne (Get-FileHash -LiteralPath `$_.FullName).Hash } | ForEach-Object { `$_.FullName.Substring(`$x.Length + 1) })
Remove-Item `$z, `$x -Recurse -Force -ErrorAction SilentlyContinue
if (`$not.Count) { "missing `$(`$not.Count) of `$(`$all.Count): `$((`$not | Select-Object -First 5) -join ', ')" } else { "placed `$(`$all.Count)" }
"@
    # Every file is looked at in its place: one that is open there, a full disk or a dropped connection must not end with "Done".
    $placed = ($placed | Out-String).Trim()
    if ($placed -ne "placed $staged" -or -not $staged) {
        Write-Host '  not everything arrived: rolling back'
        & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'rollback.ps1') "deploy-$stamp" -Yes | ForEach-Object { Write-Host "  $_" }
        throw "not every file could be put in place ($(if ($placed) { $placed } else { 'the host computer did not answer' })), so deploy-$stamp is back. Close what uses these files and deploy again."
    }
    Remove-Item $stage, $zip -Recurse -Force -ErrorAction SilentlyContinue
    Write-Host "  copied: $placed files, and every one is what was sent"
    if (-not $WebOnly) {
        $after = @(Remote $hashCmd | ForEach-Object { "$_".Trim() } | Where-Object { $_ } | Sort-Object)
        if ("$before" -ne "$after") {
            Write-Host '  gateway changed: restarting the Northstar Gateway task...'
            Remote @'
Stop-ScheduledTask -TaskName 'Northstar Gateway'
Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -like '*gateway.ps1*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
Start-Sleep -Seconds 2
for ($i = 0; $i -lt 440 -and (Get-NetTCPConnection -LocalPort 1240 -State Listen -ErrorAction SilentlyContinue); $i++) { Start-Sleep -Milliseconds 250 }   # the front door ends its engines first, and has the port until then
Start-ScheduledTask -TaskName 'Northstar Gateway'
for ($i = 0; $i -lt 30 -and -not (Get-NetTCPConnection -LocalPort 1240 -State Listen -ErrorAction SilentlyContinue); $i++) { Start-Sleep -Seconds 1 }
"  gateway listening: " + [bool](Get-NetTCPConnection -LocalPort 1240 -State Listen -ErrorAction SilentlyContinue)
'@ | ForEach-Object { Write-Host $_ }
        }
    }

    # 8. Record what is live.
    $mode = if ($WebOnly) { 'page only' } else { 'full' }
    $note = "commit $commit on $branch$(if ($dirty) { ' + UNCOMMITTED files' })`r`ndeployed $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss') from $env:COMPUTERNAME ($mode)`r`nbackup $DR\archive\deploy-$stamp"
    $enc = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($note))
    Remote "[IO.File]::WriteAllText('$DR\DEPLOYED.txt', [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('$enc')))" | Out-Null

    # 9. Smoke test; put the backup back if the live site is broken.
    $smoke = Join-Path $Repo 'tests\smoke.ps1'
    $passed = $false
    for ($try = 1; $try -le 3 -and -not $passed; $try++) {
        if ($try -gt 1) { Start-Sleep -Seconds 10 }
        & powershell -NoProfile -ExecutionPolicy Bypass -File $smoke -Base $PublicUrl | ForEach-Object { Write-Host "  $_" }
        $passed = ($LASTEXITCODE -eq 0)
    }
    if (-not $passed) {
        Write-Host '  smoke test FAILED: rolling back'
        & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'rollback.ps1') "deploy-$stamp" -Yes | ForEach-Object { Write-Host "  $_" }
        throw "the live site failed its smoke test after the deploy; rolled back to deploy-$stamp"
    }
    $ok = $true
} finally {
    Remote "if ((Test-Path $DR\deploy.lock) -and (Get-Content $DR\deploy.lock -Raw) -eq '$me') { Remove-Item $DR\deploy.lock -Force }" | Out-Null
}
if ($ok) { Write-Host "Done: $commit is live." }
