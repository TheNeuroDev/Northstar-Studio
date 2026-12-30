# Which program answers on Northstar's port: the front door (northstar.exe, built from engine-room\) or the gateway alone.
# Run it on the computer that runs Northstar.
#
#   powershell -ExecutionPolicy Bypass -File scripts\engine-room.ps1            # which one is in use, and is it well
#   ... get [-From <folder>]   fetch northstar.exe from the newest build on main (needs gh, signed in), or from a folder
#   ... try                    a test copy beside the live one, on port 1250; nothing about the live one changes. try-stop ends it
#   ... new                    switch to the front door. It checks itself, and goes back by itself when something is wrong
#   ... old                    the way back: the gateway alone, as before. Restarts Northstar; it says how long that took
#   ... get -Branch <name>     a build of another branch, for trying it (with "try")
param([ValidateSet('status', 'get', 'try', 'try-stop', 'new', 'old')][string]$Do = 'status', [string]$From = '', [string]$Branch = 'main', [string]$Root = '', [int]$Port = 1250, [switch]$Force)
$ErrorActionPreference = 'Stop'
$Task = 'Northstar Gateway'; $Live = 'http://127.0.0.1:1240'
if (-not $Root) { $Root = try { (. (Join-Path $PSScriptRoot 'northstar-config.ps1')).desktopRoot } catch { 'C:\Northstar\Engine' } }
if (-not (Test-Path -LiteralPath "$Root\gateway.ps1")) { throw "$Root is not Northstar's Engine folder (-Root <folder>)" }
$Exe = "$Root\northstar.exe"; $Choice = "$Root\config\engine-room.json"; $Copy = "$Root\northstar-try.exe"

function Ask($url, [int]$sec = 5) { try { return [string](Invoke-WebRequest -UseBasicParsing -Uri $url -TimeoutSec $sec).Content } catch { return $null } }
function Running-Door($base = $Live) { $v = Ask "$base/api/v1/version"; if ($v) { try { return ($v | ConvertFrom-Json) } catch {} }; return $null }
function Set-Choice($word) { [IO.File]::WriteAllText($Choice, (ConvertTo-Json @{ door = $word }), (New-Object Text.UTF8Encoding $false)) }
function Test-Idle {
    $s = Ask "$Live/gw/status" 10; if (-not $s) { return }
    $s = $s | ConvertFrom-Json
    if (-not $Force -and ([int]$s.busy -gt 0 -or [int]$s.answering -gt 0 -or $s.clip -or ($s.switching -and $s.switching.stage -notin 'done', 'error'))) { throw 'Northstar is working on something, and a restart would end it. Try again later, or add -Force.' }
}
# Restarts Northstar and waits until $ok says it is there. Seconds from the stop to the first good answer, or $null.
function Restart-Northstar([scriptblock]$ok, [int]$sec = 120) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    Stop-ScheduledTask -TaskName $Task
    Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -like "*$Root\gateway.ps1*" } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    Start-Sleep -Seconds 1; Start-ScheduledTask -TaskName $Task
    while ($sw.Elapsed.TotalSeconds -lt $sec) { if (& $ok) { return [Math]::Round($sw.Elapsed.TotalSeconds, 1) }; Start-Sleep -Milliseconds 300 }
    return $null
}
function Go-Old { Set-Choice 'old'; return Restart-Northstar { (Ask "$Live/gw/whoami") -and -not (Running-Door) } }

switch ($Do) {
    'status' {
        $want = try { ([IO.File]::ReadAllText($Choice) | ConvertFrom-Json).door } catch { 'old' }; $on = Running-Door
        "chosen: $(if ($want -eq 'new') { 'the front door (new)' } else { 'the gateway alone (old)' })"
        "in use: $(if ($on) { "the front door $($on.version) ($($on.commit))" } elseif (Ask "$Live/gw/whoami") { 'the gateway alone' } else { 'nothing answers on port 1240' })"
        "northstar.exe: $(if (Test-Path -LiteralPath $Exe) { & $Exe version } else { 'not here yet (engine-room.ps1 get)' })"
        if ($want -eq 'new' -and -not $on) { "why: $(Get-Content "$Root\logs\gateway.log" -Tail 300 -ErrorAction SilentlyContinue | Where-Object { $_ -match 'front door failed' } | Select-Object -Last 1)" }
    }
    'get' {
        $tmp = ''
        try {
            if (-not $From) {
                if (-not (Get-Command gh -ErrorAction SilentlyContinue)) { throw "This needs GitHub's own tool, gh, signed in. Without it: open the newest green ""Engine room"" run on GitHub, download northstar-Windows, unpack it, and run this again with -From <that folder>." }
                Push-Location (Split-Path -Parent $PSScriptRoot)
                try {
                    $run = @(gh run list --workflow engine-room.yml --branch $Branch --status success --limit 1 --json databaseId, headSha | ConvertFrom-Json | ForEach-Object { $_ })[0]
                    if (-not $run) { throw "no finished build of $Branch on GitHub yet" }
                    $tmp = Join-Path $env:TEMP "northstar-get-$([guid]::NewGuid().ToString('N').Substring(0, 8))"; New-Item -ItemType Directory -Path $tmp | Out-Null
                    gh run download $run.databaseId --name northstar-Windows --dir $tmp; if ($LASTEXITCODE) { throw 'the download failed' }
                    $From = $tmp
                } finally { Pop-Location }
            }
            $new = Join-Path $From 'northstar.exe'; $sums = Join-Path $From 'SHA256SUMS.txt'
            if (-not (Test-Path -LiteralPath $new) -or -not (Test-Path -LiteralPath $sums)) { throw "$From holds no northstar.exe with its SHA256SUMS.txt" }
            $want = ([IO.File]::ReadAllText($sums) -split '\s')[0].TrimStart('\'); if ((Get-FileHash -LiteralPath $new).Hash -ne $want) { throw 'the file is not what GitHub built (its checksum differs)' }
            $v = & $new version; if ($LASTEXITCODE -or "$v" -notmatch '^northstar ') { throw 'it does not run on this computer' }
            # Windows lets a program that runs be renamed, not replaced.
            Remove-Item "$Root\northstar.old*.exe" -Force -ErrorAction SilentlyContinue
            if (Test-Path -LiteralPath $Exe) { Rename-Item -LiteralPath $Exe "northstar.old-$(Get-Date -Format 'yyyyMMddHHmmss').exe" }
            Copy-Item -LiteralPath $new $Exe
            if (Test-Path -LiteralPath "$From\THIRD-PARTY-NOTICES.md") { Copy-Item -LiteralPath "$From\THIRD-PARTY-NOTICES.md" $Root -Force }   # the licenses of what is in it
            "$v is in place. It is used from the next start$(if (Running-Door) { ': run this again with "new" to start it now' } else { ' after "new"' })."
        } finally { if ($tmp) { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue } }
    }
    'try' {
        if (-not (Test-Path -LiteralPath $Exe)) { throw 'northstar.exe is not here yet: engine-room.ps1 get' }
        if (Running-Door) { throw 'the front door is already in use on port 1240, so there is nothing to try beside it' }
        if (Get-Process northstar-try -ErrorAction SilentlyContinue) { throw 'a test copy already runs: engine-room.ps1 try-stop' }
        Copy-Item -LiteralPath $Exe $Copy -Force   # its own name, so only the test copy is stopped later
        $p = Start-Process $Copy -ArgumentList 'serve', '--root', "`"$Root`"", '--port', $Port, '--beside', '1240' -WindowStyle Hidden -PassThru
        for ($i = 0; $i -lt 40 -and -not $p.HasExited -and -not (Ask "http://127.0.0.1:$Port/gw/status"); $i++) { Start-Sleep -Milliseconds 500 }
        if (-not (Ask "http://127.0.0.1:$Port/gw/status")) { if (-not $p.HasExited) { $p.Kill() }; throw "the test copy does not answer: see $Root\logs\front-door.log" }
        "The test copy runs: http://127.0.0.1:$Port (the live one stays on $Live). It shows the same chats and pictures, and what you change in it counts."
    }
    'try-stop' {
        Get-Process northstar-try -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep -Milliseconds 500
        Remove-Item -LiteralPath $Copy, "$Root\secrets\door-key.txt" -Force -ErrorAction SilentlyContinue; 'The test copy is gone.'
    }
    'new' {
        if (-not (Test-Path -LiteralPath $Exe)) { throw 'northstar.exe is not here yet: engine-room.ps1 get' }
        Test-Idle; Set-Choice 'new'
        $s = Restart-Northstar { Ask "$Live/gw/status" } 150   # whichever of the two answers first: the front door waits until all is there
        # The same few looks as after a deploy: the page, its settings, who is asking.
        $page = Ask "$Live/" 15; $who = Ask "$Live/gw/whoami"
        if ($s -and (Running-Door) -and $page -match 'window\.NORTHSTAR_UI = ' -and $who -match '"who":"owner"') { "The front door is in use, $s seconds after the restart began. The way back: engine-room.ps1 old"; break }
        $b = Go-Old
        throw "the front door did not work here, so Northstar went back to the gateway alone$(if ($b) { " ($b seconds)" } else { ', but that does not answer either' }). See $Root\logs\front-door.log and gateway.log."
    }
    'old' {
        Test-Idle; $s = Go-Old
        if (-not $s) { throw "the gateway does not answer: see $Root\logs\gateway.log" }
        "Northstar is back to the gateway alone, $s seconds after the restart began."
    }
}
