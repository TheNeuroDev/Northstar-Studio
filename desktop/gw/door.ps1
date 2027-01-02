# The front door (engine-room\ in the repo, northstar.exe here): the program that takes every request, checks who is asking,
# and hands the rest to this gateway. gateway.ps1 reads this file before anything else. config\engine-room.json says which
# one answers on port 1240: { "door": "new" } is the program; anything else, no file or no program is this gateway itself.
# "data": "new" beside it: chats, memory and the gallery's list come from the program's store. They count only with the door.
# Switch: scripts\engine-room.ps1 in the repo. The way back needs nothing but that one word and a restart.
#
#   gateway.ps1 (the scheduled task) -> northstar.exe on 1240 -> gateway.ps1 again, behind it on 1241
$BehindDoor = 0; $DoorKey = ''; $DoorWhy = ''
$EngineRoom = ''    # where the front door runs the engines (engine-room\src\engines), for this gateway alone: gw\engineroom.ps1 uses it. '' = mode.ps1 does
$DataNew = $false   # chats, memory and the gallery's list are the front door's (engine-room\src\data): it keeps the old files current
if ($env:NORTHSTAR_BEHIND_DOOR -match '^\d{1,5}$' -and $env:NORTHSTAR_DOOR_KEY -match '^[0-9a-f]{64}$') { $BehindDoor = [int]$env:NORTHSTAR_BEHIND_DOOR; $DoorKey = $env:NORTHSTAR_DOOR_KEY; $DataNew = $env:NORTHSTAR_DATA -eq 'new'; if ($env:NORTHSTAR_ENGINES -match '^http://127\.0\.0\.1:\d{1,5}/[0-9a-f]{64}$') { $EngineRoom = $env:NORTHSTAR_ENGINES } }
$env:NORTHSTAR_BEHIND_DOOR = $null; $env:NORTHSTAR_DOOR_KEY = $null; $env:NORTHSTAR_DATA = $null; $env:NORTHSTAR_ENGINES = $null   # not for the programs this gateway starts (Code's agent)
if (-not $EngineRoom) { $env:NORTHSTAR_MODEL_URL = $null; $env:NORTHSTAR_MODEL_KEY = $null }   # these are: it is how Code, Clip and 3D models reach the model

# A key that a test copy left behind (the computer was switched off meanwhile) opens nothing any more.
if (-not $BehindDoor) { Remove-Item -LiteralPath "$Root\secrets\door-key.txt" -Force -ErrorAction SilentlyContinue }

# Ends a program with everything it started. Through cmd: taskkill's "not found" (it ended by itself a moment ago) counts as an error
# in PowerShell when its output is redirected here, and at a start such an error ended the gateway.
function End-Tree([int]$id) { cmd.exe /c "taskkill /PID $id /T /F >nul 2>&1" }

function Get-DoorChoice {
    try { if ((([IO.File]::ReadAllText("$Root\config\engine-room.json")) | ConvertFrom-Json).door -eq 'new') { return 'new' } } catch {}
    return 'old'
}
# Is Northstar's sign-in on (engine-room\src\login\keep.rs)? This gateway knows no sign-in, so then only the front door may answer.
function Test-LoginOn { return [bool]((Test-Path -LiteralPath "$Root\secrets\login-in-use") -or (Test-Path -LiteralPath "$Root\secrets\login.json")) }
# For some seconds one fixed page for whoever opens Northstar, and nothing else, at this computer's own address only. Nothing of yours is in it.
function Show-Closed([int]$port, [int]$sec) {
    $page = '<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><meta http-equiv="refresh" content="10"><title>Northstar could not start</title>' +
        '<body style="margin:0;padding:12vh 20px;background:#07070a;color:#f4f1ec;font:1rem/1.5 system-ui,sans-serif;text-align:center"><h1 style="font-size:1.5rem">Northstar could not start</h1>' +
        '<p>Your sign-in is on, so nothing opens in its place. Northstar tries again by itself.</p><p>If this stays, restart the computer that Northstar runs on.</p></body></html>'
    $b = [Text.Encoding]::ASCII.GetBytes("HTTP/1.1 503 Service Unavailable`r`nContent-Type: text/html; charset=utf-8`r`nContent-Length: $($page.Length)`r`nCache-Control: no-store`r`nX-Content-Type-Options: nosniff`r`nX-Frame-Options: DENY`r`nConnection: close`r`n`r`n$page")
    $until = [DateTime]::UtcNow.AddSeconds($sec); $l = $null; $buf = New-Object byte[] 8192
    try {
        $l = New-Object Net.Sockets.TcpListener -ArgumentList @([Net.IPAddress]::Loopback, $port)
        $l.Start()
        while ([DateTime]::UtcNow -lt $until) {
            if (-not $l.Pending()) { Start-Sleep -Milliseconds 50; continue }
            $c = $l.AcceptTcpClient()
            try { $c.ReceiveTimeout = 500; $c.SendTimeout = 500; $s = $c.GetStream(); try { [void]$s.Read($buf, 0, $buf.Length) } catch {}; $s.Write($b, 0, $b.Length); $s.Flush() } catch {} finally { $c.Close() }
        }
    } catch {} finally { if ($l) { $l.Stop() } }
    $left = ($until - [DateTime]::UtcNow).TotalMilliseconds; if ($left -gt 0) { Start-Sleep -Milliseconds ([int]$left) }   # the port is not free yet
}
# Runs the program and waits for it. Comes back only when this gateway has to answer by itself after all: the program could
# not start (75) or fell over. 0: it was asked to stop, so this ends too. While the sign-in is on it never comes back: it tries
# again and again, whatever config\engine-room.json says, or everything would be open to whoever makes the program fall over.
function Enter-Door([int]$port) {
    if ($BehindDoor -or ((Get-DoorChoice) -ne 'new' -and -not (Test-LoginOn))) { return }
    $exe = "$Root\northstar.exe"
    for ($n = 1; ; $n++) {
        $script:DoorWhy = ''; $begun = [DateTime]::UtcNow
        if (-not (Test-Path -LiteralPath $exe)) { $script:DoorWhy = 'northstar.exe is missing' }
        else {
            $code = $null; $keep = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
            try { & $exe serve --root $Root --port $port --parent $PID 2>&1 | Out-Null; $code = $LASTEXITCODE } catch { $script:DoorWhy = "$($_.Exception.Message)" } finally { $ErrorActionPreference = $keep }
            if ($code -eq 0) { exit 0 }
            if (-not $script:DoorWhy) { $script:DoorWhy = if ($code -eq 75) { 'it could not start (logs\front-door.log says why)' } else { "it stopped with code $code (logs\front-door.log)" } }
        }
        $closed = Test-LoginOn   # asked now: it may have been turned on or off while the program ran
        try { New-Item -ItemType Directory -Force "$Root\logs" | Out-Null; Add-Content -LiteralPath "$Root\logs\gateway.log" -Value "$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss') front door failed: $script:DoorWhy. $(if ($closed) { 'The sign-in is on, so nothing answers in its place. It is tried again.' } else { 'Going on the old way.' })" -Encoding UTF8 } catch {}
        if (-not $closed) { return }
        if (([DateTime]::UtcNow - $begun).TotalSeconds -gt 120) { $n = 1 }
        Show-Closed $port ([Math]::Min(60, 5 * $n))
    }
}

# What the front door says about a request: who asks, and from which tailnet account. $null: it didn't come through the door.
# The door's word counts only with the key it made at its start. A test copy of the door (northstar.exe serve --beside 1240)
# stands beside a gateway that already runs, so it leaves its key in secrets\door-key.txt, which the agent's user can't read.
$DoorFile = @{ at = [datetime]::MinValue; key = '' }
function Get-DoorWord($req) {
    $k = [string]$req.Headers['X-Northstar-Door']
    if (-not $k) { return $null }
    $want = $DoorKey
    if (-not $want) {
        $f = "$Root\secrets\door-key.txt"
        $t = if (Test-Path -LiteralPath $f) { (Get-Item -LiteralPath $f).LastWriteTimeUtc } else { [datetime]::MinValue }
        if ($t -ne $DoorFile.at) { $DoorFile.at = $t; $DoorFile.key = ''; if ($t -ne [datetime]::MinValue) { try { $DoorFile.key = [IO.File]::ReadAllText($f).Trim() } catch {} } }
        $want = $DoorFile.key
    }
    if ($want.Length -ne 64 -or $k -cne $want) { return $null }
    return @{ who = [string]$req.Headers['X-Northstar-Caller']; login = [string]$req.Headers['X-Northstar-Login'] }
}
