# Which program answers on Northstar's port: the front door (northstar.exe, built from engine-room\) or the gateway alone.
# Run it on the computer that runs Northstar.
#
#   powershell -ExecutionPolicy Bypass -File scripts\engine-room.ps1            # which one is in use, and is it well
#   ... get [-From <folder>]   fetch northstar.exe from the newest build on main (needs gh, signed in), or from a folder
#   ... try                    a test copy beside the live one, on port 1250; nothing about the live one changes. try-stop ends it
#   ... new                    switch to the front door. It checks itself, and goes back by itself when something is wrong
#   ... old                    the way back: the gateway alone, as before. Restarts Northstar; it says how long that took
#   ... get -Branch <name>     a build of another branch, for trying it (with "try")
#
# Your data (chats, memory, settings, the gallery's list), once the front door is in use:
#   ... data-trial             tries the move into the front door's store and compares every item. Changes nothing
#   ... try -Data              the test copy gets a copy of your data of its own: change what you like in it (try-stop deletes it)
#   ... data-new               makes a full copy each time, moves your data into the store and uses it. The old files stay current beside it
#   ... data-old               the way back: the old gateway answers for your data again, with everything from the days in between.
#                              It switches nothing while an old file still lacks something
param([ValidateSet('status', 'get', 'try', 'try-stop', 'new', 'old', 'data-trial', 'data-new', 'data-old')][string]$Do = 'status', [string]$From = '', [string]$Branch = 'main', [string]$Root = '', [int]$Port = 1250, [switch]$Data, [switch]$Force)
$ErrorActionPreference = 'Stop'
$Task = 'Northstar Gateway'; $Live = 'http://127.0.0.1:1240'
if (-not $Root) { $Root = try { (. (Join-Path $PSScriptRoot 'northstar-config.ps1')).desktopRoot } catch { 'C:\Northstar\Engine' } }
if (-not (Test-Path -LiteralPath "$Root\gateway.ps1")) { throw "$Root is not Northstar's Engine folder (-Root <folder>)" }
$Exe = "$Root\northstar.exe"; $Choice = "$Root\config\engine-room.json"; $Copy = "$Root\northstar-try.exe"

function Ask($url, [int]$sec = 5) { try { return [string](Invoke-WebRequest -UseBasicParsing -Uri $url -TimeoutSec $sec).Content } catch { return $null } }
function Running-Door($base = $Live) { $v = Ask "$base/api/v1/version"; if ($v) { try { return ($v | ConvertFrom-Json) } catch {} }; return $null }
function Get-Choice($what) { try { return [string]([IO.File]::ReadAllText($Choice) | ConvertFrom-Json).$what } catch { return '' } }
function Set-Choice($word, $what = 'door') { $c = [ordered]@{ door = Get-Choice 'door'; data = Get-Choice 'data' }; $c[$what] = $word; foreach ($k in 'door', 'data') { if (-not $c[$k]) { $c[$k] = 'old' } }; [IO.File]::WriteAllText($Choice, (ConvertTo-Json $c), (New-Object Text.UTF8Encoding $false)) }
# The store's own word on what is in it, or $null when the old gateway answers for your data.
function Store { $d = Ask "$Live/api/v1/data" 20; if ($d) { try { return ($d | ConvertFrom-Json) } catch {} }; return $null }
function Copy-Folder { . "$Root\llm-config.ps1"; return "$((Get-NorthstarPaths).data)-try" }
function Test-Idle {
    $s = Ask "$Live/gw/status" 10; if (-not $s) { return }
    $s = $s | ConvertFrom-Json
    if (-not $Force -and ([int]$s.busy -gt 0 -or [int]$s.answering -gt 0 -or $s.clip -or ($s.switching -and $s.switching.stage -notin 'done', 'error'))) { throw 'Northstar is working on something, and a restart would end it. Try again later, or add -Force.' }
}
# Restarts Northstar and waits until $ok says it is there. Seconds from the stop to the first good answer, or $null.
function Restart-Northstar([scriptblock]$ok, [int]$sec = 120, [scriptblock]$between = $null) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    Stop-Northstar; Start-Sleep -Seconds 1
    if ($between) { & $between }
    Start-ScheduledTask -TaskName $Task; $wait = [Diagnostics.Stopwatch]::StartNew()
    while ($wait.Elapsed.TotalSeconds -lt $sec) { if (& $ok) { return [Math]::Round($sw.Elapsed.TotalSeconds, 1) }; Start-Sleep -Milliseconds 300 }
    return $null
}
function Stop-Northstar {
    Stop-ScheduledTask -TaskName $Task
    Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -like "*$Root\gateway.ps1*" } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    for ($i = 0; $i -lt 40 -and (Get-Process northstar -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $Exe }); $i++) { Start-Sleep -Milliseconds 250 }   # it ends with its parent
}
function Go-Old { Set-Choice 'old'; return Restart-Northstar { (Ask "$Live/gw/whoami") -and -not (Running-Door) } }
# Before the old gateway answers for your data again, the old files must have all of it. It runs while Northstar is stopped, so nothing
# is added meanwhile. $script:owed stays 1 when something could not be written: then nothing is switched (unless -Force).
function Finish-OldFiles {
    $script:owed = 0; if ((Get-Choice 'data') -ne 'new') { return }
    & $Exe data old-files --root $Root | Out-Host; if ($LASTEXITCODE) { $script:owed = 1 }
}
function Stop-WhenOwed { if ($script:owed -and -not $Force) { throw 'Some old files do not have your newest changes yet (see above), so nothing was switched and your data stays in the store. Close what uses them and try again. -Force switches all the same: those changes then wait in the store until data-new.' } }

switch ($Do) {
    'status' {
        $want = try { ([IO.File]::ReadAllText($Choice) | ConvertFrom-Json).door } catch { 'old' }; $on = Running-Door
        "chosen: $(if ($want -eq 'new') { 'the front door (new)' } else { 'the gateway alone (old)' })"
        "in use: $(if ($on) { "the front door $($on.version) ($($on.commit))" } elseif (Ask "$Live/gw/whoami") { 'the gateway alone' } else { 'nothing answers on port 1240' })"
        "your data: $(if ($s = Store) { "the front door's store ($($s.chats) chats, $($s.memory) notes, $($s.gallery) gallery items$(if ($s.behind) { ", $($s.behind) old files still to be written" }))" } else { 'the old files' })"
        foreach ($n in @($s.notices)) { if ($n) { "  $n" } }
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
            "$v is in place. It is used from the next start$(if (Running-Door) { ': run this again with "new" to start it now' } else { ' after "new"' })."
        } finally { if ($tmp) { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue } }
    }
    'try' {
        if (-not (Test-Path -LiteralPath $Exe)) { throw 'northstar.exe is not here yet: engine-room.ps1 get' }
        if (Running-Door) { throw 'the front door is already in use on port 1240, so there is nothing to try beside it' }
        if (Get-Process northstar-try -ErrorAction SilentlyContinue) { throw 'a test copy already runs: engine-room.ps1 try-stop' }
        Copy-Item -LiteralPath $Exe $Copy -Force   # its own name, so only the test copy is stopped later
        $more = @(); $where = 'It shows the same chats and pictures, and what you change in it counts.'
        if ($Data) {
            $to = Copy-Folder
            if (Test-Path -LiteralPath $to) { throw "$to is there already: engine-room.ps1 try-stop" }
            & $Copy data import --copy-to $to --root $Root; if ($LASTEXITCODE) { throw 'the copy of your data is not the same as the original: see above' }
            $more = '--data', "`"$to`""; $where = "It has a copy of your data ($to): what you change in it stays in it, and the real pictures are never moved."
        }
        $p = Start-Process $Copy -ArgumentList (@('serve', '--root', "`"$Root`"", '--port', $Port, '--beside', '1240') + $more) -WindowStyle Hidden -PassThru
        for ($i = 0; $i -lt 40 -and -not $p.HasExited -and -not (Ask "http://127.0.0.1:$Port/gw/status"); $i++) { Start-Sleep -Milliseconds 500 }
        if (-not (Ask "http://127.0.0.1:$Port/gw/status")) { if (-not $p.HasExited) { $p.Kill() }; throw "the test copy does not answer: see $Root\logs\front-door.log" }
        "The test copy runs: http://127.0.0.1:$Port (the live one stays on $Live). $where"
    }
    'try-stop' {
        Get-Process northstar-try -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep -Milliseconds 500
        Remove-Item -LiteralPath $Copy, "$Root\secrets\door-key.txt" -Force -ErrorAction SilentlyContinue
        $to = Copy-Folder; if (Test-Path -LiteralPath "$to\northstar.db") { Remove-Item -LiteralPath $to -Recurse -Force }   # only a folder that "try -Data" made
        'The test copy is gone.'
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
    'data-trial' {
        if (-not (Test-Path -LiteralPath $Exe)) { throw 'northstar.exe is not here yet: engine-room.ps1 get' }
        & $Exe data import --trial --root $Root; if ($LASTEXITCODE) { throw 'not everything is the same: see above. Nothing was changed.' }
    }
    'data-new' {
        if (-not (Running-Door)) { throw 'the front door has to be in use first: engine-room.ps1 new' }
        if (Store) { 'Your data is in the store already.'; break }
        Test-Idle; $script:moved = 1
        # While nothing runs, nothing changes: the full copy, the move and the comparison.
        $s = Restart-Northstar { Ask "$Live/gw/status" } 150 { & $Exe data import --root $Root | Out-Host; $script:moved = $LASTEXITCODE; if (-not $moved) { Set-Choice 'new' 'data' } }
        if ($moved) { throw 'not everything was the same, so your data stays where it is: see above.' }
        $d = Store
        if ($s -and $d) { "Your data is in the store: $($d.chats) chats, $($d.memory) notes, $($d.gallery) gallery items. Northstar was away for $s seconds. The way back: engine-room.ps1 data-old"; break }
        Set-Choice 'old' 'data'; $b = Restart-Northstar { Ask "$Live/gw/status" } 150
        throw "the store did not work here, so the old gateway answers for your data as before$(if (-not $b) { ', but that does not answer either' }). See $Root\logs\front-door.log."
    }
    'data-old' {
        Test-Idle
        $s = Restart-Northstar { (Ask "$Live/gw/chats") -and (($script:owed -and -not $Force) -or -not (Store)) } 150 { Finish-OldFiles; if (-not $script:owed -or $Force) { Set-Choice 'old' 'data' } }
        Stop-WhenOwed
        if (-not $s) { throw "Northstar does not answer: see $Root\logs\front-door.log and gateway.log" }
        "The old gateway answers for your data again, $s seconds after the restart began. Everything from the days in between is in the old files."
    }
    'old' {
        Test-Idle
        $s = Restart-Northstar { (Ask "$Live/gw/whoami") -and (($script:owed -and -not $Force) -or -not (Running-Door)) } 120 { Finish-OldFiles; if (-not $script:owed -or $Force) { Set-Choice 'old' } }
        Stop-WhenOwed
        if (-not $s) { throw "the gateway does not answer: see $Root\logs\gateway.log" }
        "Northstar is back to the gateway alone, $s seconds after the restart began."
    }
}
