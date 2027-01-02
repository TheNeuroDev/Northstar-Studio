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
#   ... data-code              makes your recovery code. Do this one yourself, with pen and paper: it is shown once. It opens the store only
#                              together with a copy of the Data folder, kept on another disk
#   ... data-recover           opens the store with that code, on another computer or after Windows was reset
#
# The AI engines and what waits for the graphics card, once your data is in the store:
#   ... try -Data -Engines     the test copy runs engines of its own (Chat and Studio). Only while the live one has no model loaded
#   ... engines-new            the front door starts, watches and ends the engines, and keeps the waiting list
#   ... engines-old            the way back: mode.ps1 runs them as before. What still waits stays in the store for the next time
#
# Models and their downloads, once the front door runs the engines:
#   ... try -Data -Engines -Downloads   the test copy fetches and sets up models itself. They go into the real folders, and count
#   ... downloads-new          the front door finds, fetches, checks and sets up models. A restart only pauses a download
#   ... downloads-old          the way back: the old gateway does it. What was not finished stays where it is, for the next time
#
# The new look: one slim bar on top, with today's Studio and Code inside it. It counts at the next opening of the page, without a restart:
#   ... frame-try              everything stays as it is, and Manage offers the new look to each device ("Try the new look on this device")
#   ... frame-new              everyone gets it, and Manage has the way back for each device
#   ... frame-old              the way back for all
# The new Manage (features, models, updates, moving to another PC, uninstall), once all of the above is new. It counts at the next opening too:
#   ... manage-new             Manage is a page of the new look. Its own way back to today's Manage is at its end
#   ... manage-old             today's Manage again
#   ... setup-new              setup in the new look: its screens are parts of the new Settings
#   ... setup-old              today's setup again
# Every way back sets what builds on it back too (data-old, old: the engines; engines-old and those: the downloads; old: the new look). They first make a full copy of the old files, and read what is new in them before anything is written there.
# Whatever goes wrong on the way, Northstar is started again.
param([ValidateSet('status', 'get', 'try', 'try-stop', 'new', 'old', 'data-trial', 'data-new', 'data-old', 'data-code', 'data-recover', 'engines-new', 'engines-old', 'downloads-new', 'downloads-old', 'frame-try', 'frame-new', 'frame-old', 'manage-new', 'manage-old', 'setup-new', 'setup-old')][string]$Do = 'status', [string]$From = '', [string]$Branch = 'main', [string]$Root = '', [int]$Port = 1250, [switch]$Data, [switch]$Engines, [switch]$Downloads, [switch]$Force)
$ErrorActionPreference = 'Stop'
$Task = 'Northstar Gateway'; $Live = 'http://127.0.0.1:1240'
if (-not $Root) { $Root = try { (. (Join-Path $PSScriptRoot 'northstar-config.ps1')).desktopRoot } catch { 'C:\Northstar\Engine' } }
if (-not (Test-Path -LiteralPath "$Root\gateway.ps1")) { throw "$Root is not Northstar's Engine folder (-Root <folder>)" }
$Exe = "$Root\northstar.exe"; $Choice = "$Root\config\engine-room.json"; $Copy = "$Root\northstar-try.exe"

# While the sign-in is on, Northstar leaves a key for its own scripts (new at each start): with it they may ask how it stands, and no more.
function Own-Word { $f = "$Root\secrets\program-key.txt"; if (Test-Path -LiteralPath $f) { try { return @{ 'X-Northstar-Program' = [IO.File]::ReadAllText($f).Trim() } } catch {} }; return @{} }
function Ask($url, [int]$sec = 5) { try { return [string](Invoke-WebRequest -UseBasicParsing -Uri $url -TimeoutSec $sec -Headers (Own-Word)).Content } catch { return $null } }
function Running-Door($base = $Live) { $v = Ask "$base/api/v1/version"; if ($v) { try { return ($v | ConvertFrom-Json) } catch {} }; return $null }
# The sign-in (Manage > Sign-in): the old gateway knows none, so there is no way back to it while that is on. The same look as in gw\door.ps1.
function Test-LoginOn { return [bool]((Test-Path -LiteralPath "$Root\secrets\login-in-use") -or (Test-Path -LiteralPath "$Root\secrets\login.json")) }
function Assert-NoLogin([string]$what) { if (Test-LoginOn) { throw "App lock is on, and $what. Nothing was changed. Turn it off first: Settings > App lock. If you can't sign in any more, stop Northstar and run: northstar.exe login off --root `"$Root`"" } }
function Get-Choice($what) { try { return [string]([IO.File]::ReadAllText($Choice) | ConvertFrom-Json).$what } catch { return '' } }
$Parts = 'door', 'data', 'engines', 'downloads', 'frame', 'manage', 'setup'   # each stands on those before it, so 'old' for one of them is 'old' for Manage and setup
function Set-Choice($word, $what = 'door') { $c = [ordered]@{}; foreach ($k in $Parts) { $c[$k] = Get-Choice $k; if (-not $c[$k]) { $c[$k] = 'old' } }; $c[$what] = $word; if ($word -eq 'old') { $c['setup'] = 'old'; if ($what -ne 'setup') { $c['manage'] = 'old' } }; [IO.File]::WriteAllText("$Choice.half", (ConvertTo-Json $c), (New-Object Text.UTF8Encoding $false)); Move-Item -LiteralPath "$Choice.half" $Choice -Force }
# The store's own word on what is in it, or $null when the old gateway answers for your data.
function Store { $d = Ask "$Live/api/v1/data" 20; if ($d) { try { return ($d | ConvertFrom-Json) } catch {} }; return $null }
# What the front door's engines are doing, or $null when mode.ps1 runs them.
function Room { $d = Ask "$Live/api/v1/engines"; if ($d) { try { return ($d | ConvertFrom-Json) } catch {} }; return $null }
# The front door's downloads that are not finished, or $null when the old gateway fetches models.
function Fetches { $d = Ask "$Live/api/v1/downloads" 20; if ($d) { try { return , @(@(($d | ConvertFrom-Json).list) | Where-Object { $_.state -notin 'done', 'stopped' }) } catch {} }; return $null }
# A way back leaves them unfinished: not without a word.
function Test-Fetches {
    $l = Fetches; if ($null -eq $l -and (Get-Choice 'downloads') -eq 'new') { return -1 }   # it doesn't answer: nobody knows
    $n = @($l | Where-Object { $_ -and $_.state -notin 'paused', 'failed' }).Count
    if ($n -and -not $Force) { throw "Northstar is downloading ($n $(if ($n -eq 1) { 'model' } else { 'models' })), and the old gateway can't go on with that. Wait for it, or add -Force: what has arrived stays for the next time." }
    return @($l | Where-Object { $_ }).Count
}
function Say-Fetches([int]$n) { if ($n -lt 0) { ' A download that was not finished stays where it is until the front door fetches models again.' } elseif ($n) { " $n unfinished $(if ($n -eq 1) { 'download stays' } else { 'downloads stay' }) where $(if ($n -eq 1) { 'it is' } else { 'they are' }) until the front door fetches models again." } }
# How many jobs wait in the store. The way back leaves them there.
function Count-Waiting { $d = Ask "$Live/api/v1/jobs" 20; if ($d) { try { return @(($d | ConvertFrom-Json).jobs).Count } catch {} }; return 0 }
function Say-Waiting([int]$n) { if ($n) { " $n $(if ($n -eq 1) { 'job waits' } else { 'jobs wait' }) in the store until the front door runs the engines again." } }
function Copy-Folder { . "$Root\llm-config.ps1"; return "$((Get-NorthstarPaths).data)-try" }
function Test-Idle {
    $s = Ask "$Live/gw/status" 10; if (-not $s) { return }
    $s = $s | ConvertFrom-Json
    if (-not $Force -and ([int]$s.busy -gt 0 -or [int]$s.answering -gt 0 -or [int]$s.downloads -gt 0 -or $s.clip -or ($s.switching -and $s.switching.stage -notin 'done', 'error'))) { throw 'Northstar is working on something, and a restart would end it. Try again later, or add -Force.' }
}
# Restarts Northstar and waits until $ok says it is there. Seconds from the stop to the first good answer, or $null.
function Restart-Northstar([scriptblock]$ok, [int]$sec = 120, [scriptblock]$between = $null) {
    $sw = [Diagnostics.Stopwatch]::StartNew(); $script:broke = ''
    try { Stop-Northstar; Start-Sleep -Seconds 1; if ($between) { & $between } } catch { $script:broke = "$($_.Exception.Message)" } finally { Start-ScheduledTask -TaskName $Task }
    $wait = [Diagnostics.Stopwatch]::StartNew()
    while ($wait.Elapsed.TotalSeconds -lt $sec) { if (& $ok) { return [Math]::Round($sw.Elapsed.TotalSeconds, 1) }; Start-Sleep -Milliseconds 300 }
    return $null
}
function Stop-Northstar {
    Stop-ScheduledTask -TaskName $Task
    Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -like "*$Root\gateway.ps1*" } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    for ($i = 0; $i -lt 40 -and (Get-Process northstar -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $Exe }); $i++) { Start-Sleep -Milliseconds 250 }   # it ends with its parent
    Get-Process northstar -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $Exe } | Stop-Process -Force -ErrorAction SilentlyContinue   # or it hangs: two must never write at once
}
# northstar.exe data ...: what it has to say goes to the screen. A line on its error output is no failure, its exit code is.
function Run-Data { $ErrorActionPreference = 'Continue'; & $Exe data @args --root $Root | Out-Host }
# Before the old gateway answers for your data again, the store and the old files get what the other has. It runs while Northstar is
# stopped, so nothing is added meanwhile. $owed: 0 = the old files have everything. 1 = something could not be read or written now.
# 2 = the store or the program can't be used at all: the old files are as the old gateway left them, and the store keeps what it has.
function Finish-OldFiles {
    $script:owed = 0; $script:why = ''; if ((Get-Choice 'data') -ne 'new') { return }
    $script:owed = 2
    if (-not (Test-Path -LiteralPath $Exe)) { $script:why = 'northstar.exe is missing, so the store can''t be read.'; return }
    try {
        Run-Data old-files; $c = $LASTEXITCODE
        if ($c -in 0, 1) { $script:owed = $c } elseif ($c -eq 3) { $script:why = 'The store can''t be used (see above).' } else { $script:why = "northstar.exe fell over (code $c), so the store can't be read." }
    } catch { $script:why = "northstar.exe does not run, so the store can't be read: $(("$($_.Exception.Message)" -split "`n")[0] -replace '\.?At .*$', '.')" }
}
function Go-Old { return Restart-Northstar { (Ask "$Live/gw/whoami") -and -not (Running-Door) } 120 { Finish-OldFiles; Set-Choice 'old' 'frame'; Set-Choice 'old' 'downloads'; Set-Choice 'old' 'engines'; Set-Choice 'old' } }
# What the old files may lack after a way back without the store.
function Left-Behind { if ($script:owed) { " $(if ($why) { $why } else { 'Not every old file could be brought up to date (see above).' }) Nothing was written over. If the store has something that the old files lack, it stays there until the store is used again (new, or data-new)." } }
function Say-Broken([string]$what) { if ($script:broke) { throw "$what did not work, so nothing was switched: $broke $(Who-Answers)" } }
function Who-Answers { if ((Running-Door).locked) { 'Northstar runs, and waits for your password: open it and type it there.' } elseif (Store) { 'Northstar runs as before, with your data in the store.' } elseif (Ask "$Live/gw/chats") { 'Northstar runs, and the old gateway answers for your data from the old files.' } else { "Northstar does not answer: see $Root\logs\front-door.log and gateway.log." } }

switch ($Do) {
    'status' {
        $want = try { ([IO.File]::ReadAllText($Choice) | ConvertFrom-Json).door } catch { 'old' }; $on = Running-Door
        "chosen: $(if ($want -eq 'new') { 'the front door (new)' } else { 'the gateway alone (old)' })"
        "in use: $(if ($on) { "the front door $($on.version) ($($on.commit))" } elseif (Ask "$Live/gw/whoami") { 'the gateway alone' } else { 'nothing answers on port 1240' })"
        "your data: $(if ($s = Store) { "the front door's store ($($s.chats) chats, $($s.memory) notes, $($s.gallery) gallery items$(if ($s.behind) { ", $($s.behind) old files still to be written" }))" } else { 'the old files' })"
        "the AI engines: $(if ($e = Room) { "the front door runs them ($(if ($e.loaded) { "$($e.loaded.engine) is loaded" } else { 'nothing is loaded' }), $(Count-Waiting) in the waiting list)" } else { 'mode.ps1 runs them, as before' })"
        "models: $(if ($null -ne ($f = Fetches)) { "the front door finds and fetches them ($($f.Count) unfinished $(if ($f.Count -eq 1) { 'download' } else { 'downloads' }))" } else { 'the old gateway finds and fetches them' })"
        "the page: $(switch ($(if ($on) { Get-Choice 'frame' } else { 'old' })) { 'new' { 'the new look' } 'try' { "today's look, and Settings offers the new one to each device" } default { "today's look" } })"
        "Settings: $(if ($on -and (Ask "$Live/api/v1/manage")) { 'a page of the new look' } else { "today's" })"
        "setup: $(if ($on -and (Get-Choice 'setup') -eq 'new' -and (Ask "$Live/api/v1/manage")) { 'the new look' } else { "today's" })"
        foreach ($n in @($s.notices)) { if ($n) { "  $n" } }
        if ($s -and $s.recovery -ne 'checked') { "  You have no recovery code that was checked. Make one with pen and paper: engine-room.ps1 data-code" }
        if ($on.store) { "  The store isn't used: $($on.store)" }
        if (Test-Path -LiteralPath $Exe) { & $Exe data locks --root $Root | ForEach-Object { "  $_" } }
        "the sign-in: $(if (Test-LoginOn) { 'on. The ways back (old, data-old) and a test copy need it off' } else { 'off' })"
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
        Assert-NoLogin 'a test copy would be a second door without it'
        if (-not (Test-Path -LiteralPath $Exe)) { throw 'northstar.exe is not here yet: engine-room.ps1 get' }
        if (Running-Door) { throw 'the front door is already in use on port 1240, so there is nothing to try beside it' }
        if (Get-Process northstar-try -ErrorAction SilentlyContinue) { throw 'a test copy already runs: engine-room.ps1 try-stop' }
        if ($Engines) {   # said before anything is copied
            if (-not $Data) { throw 'the waiting list needs a store: engine-room.ps1 try -Data -Engines' }
            $st = Ask "$Live/gw/status" 10 | ConvertFrom-Json; if ($st.engine -ne 'off' -or $st.llm) { throw 'a model is loaded in the live Northstar, and the graphics card holds one: free it there first (the power button)' }
        }
        Copy-Item -LiteralPath $Exe $Copy -Force   # its own name, so only the test copy is stopped later
        $more = @(); $where = 'It shows the same chats and pictures, and what you change in it counts.'
        if ($Data) {
            $to = Copy-Folder
            if (Test-Path -LiteralPath $to) { throw "$to is there already: engine-room.ps1 try-stop" }
            & $Copy data import --copy-to $to --root $Root; if ($LASTEXITCODE) { throw 'the copy of your data is not the same as the original: see above' }
            $more = '--data', "`"$to`""; $where = "It has a copy of your data ($to): what you change in it stays in it, and the real pictures are never moved."
        }
        if ($Engines) {
            $more += '--engines', 'new'; $where += ' Chat, pictures, songs and speech use engines of its own: leave the live one alone until try-stop.'
        }
        if ($Downloads) {
            if (-not $Engines) { throw 'fetching models needs the rest: engine-room.ps1 try -Data -Engines -Downloads' }
            $more += '--downloads', 'new'; $where += ' A model that it fetches is a real one, in the real folder, and Chat or Studio can use it from then on.'
        }
        $p = Start-Process $Copy -ArgumentList (@('serve', '--root', "`"$Root`"", '--port', $Port, '--beside', '1240') + $more) -WindowStyle Hidden -PassThru
        for ($i = 0; $i -lt 40 -and -not $p.HasExited -and -not (Ask "http://127.0.0.1:$Port/gw/status"); $i++) { Start-Sleep -Milliseconds 500 }
        if (-not (Ask "http://127.0.0.1:$Port/gw/status")) { if (-not $p.HasExited) { $p.Kill() }; throw "the test copy does not answer: see $Root\logs\front-door.log" }
        "The test copy runs: http://127.0.0.1:$Port (the live one stays on $Live). $where"
    }
    'try-stop' {
        Get-Process northstar-try -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep -Milliseconds 500   # its engines end with it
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
        if (Test-LoginOn) { throw "the front door does not answer as it should. Your sign-in is on, so Northstar doesn't go back to the gateway alone: it would be open to everybody. $(Who-Answers) See $Root\logs\front-door.log and gateway.log." }
        $b = Go-Old
        throw "the front door did not work here, so Northstar went back to the gateway alone$(if ($b) { " ($b seconds)" } else { ', but that does not answer either' }).$(Left-Behind) See $Root\logs\front-door.log and gateway.log."
    }
    'data-trial' {
        if (-not (Test-Path -LiteralPath $Exe)) { throw 'northstar.exe is not here yet: engine-room.ps1 get' }
        Run-Data import --trial; if ($LASTEXITCODE) { throw 'not everything is the same: see above. Nothing was changed.' }
    }
    'data-new' {
        if (-not (Running-Door)) { throw 'the front door has to be in use first: engine-room.ps1 new' }
        if (Store) { 'Your data is in the store already.'; break }
        Test-Idle; $script:moved = 1
        # While nothing runs, nothing changes: the full copy, the move and the comparison.
        $s = Restart-Northstar { Ask "$Live/gw/status" } 150 { Run-Data import; $script:moved = $LASTEXITCODE; if (-not $moved) { Set-Choice 'new' 'data' } }
        Say-Broken 'The move'
        if ($moved) { throw "not everything was the same, so your data stays where it is: see above. $(Who-Answers)" }
        $d = Store
        if ($s -and $d) { "Your data is in the store: $($d.chats) chats, $($d.memory) notes, $($d.gallery) gallery items. Northstar was away for $s seconds. The way back: engine-room.ps1 data-old"; if ($d.recovery -ne 'checked') { 'One step is left, and only you can do it, with pen and paper: engine-room.ps1 data-code (your recovery code; keep a copy of the Data folder on another disk too, without the folder "before" in it)' }; break }
        $b = Restart-Northstar { Ask "$Live/gw/status" } 150 { Finish-OldFiles; Set-Choice 'old' 'data' }
        throw "the store did not work here, so the old gateway answers for your data as before$(if (-not $b) { ', but that does not answer either' }).$(Left-Behind) See $Root\logs\front-door.log."
    }
    'engines-new' {
        if (-not (Running-Door)) { throw 'the front door has to be in use first: engine-room.ps1 new' }
        if (-not (Store)) { throw 'your data has to be in the store first (the waiting list is in it): engine-room.ps1 data-new' }
        if (Room) { 'The front door runs the engines already.'; break }
        Test-Idle
        $s = Restart-Northstar { Ask "$Live/gw/status" } 150 { Set-Choice 'new' 'engines' }
        Say-Broken 'The switch'
        if ($s -and (Room)) { "The front door runs the AI engines. Northstar was away for $s seconds.$(Say-Waiting (Count-Waiting)) The way back: engine-room.ps1 engines-old"; break }
        $why = @((Store).notices | Where-Object { $_ -match 'engines the old way' })[0]
        $b = Restart-Northstar { Ask "$Live/gw/status" } 150 { Set-Choice 'old' 'engines' }
        throw "the engines could not be run from the front door here, so mode.ps1 runs them as before$(if (-not $b) { ', but Northstar does not answer' }). $why See $Root\logs\front-door.log."
    }
    'engines-old' {
        if (-not (Room) -and (Get-Choice 'engines') -ne 'new') { 'mode.ps1 runs the engines already.'; break }
        Test-Idle; $f = Test-Fetches; $n = Count-Waiting
        $s = Restart-Northstar { (Ask "$Live/gw/status") -and -not (Room) } 150 { Set-Choice 'old' 'downloads'; Set-Choice 'old' 'engines' }
        Say-Broken 'The way back'
        if (-not $s) { throw "Northstar does not answer: see $Root\logs\front-door.log and gateway.log" }
        "mode.ps1 runs the AI engines again, $s seconds after the restart began.$(Say-Waiting $n)$(Say-Fetches $f)"
    }
    'downloads-new' {
        if (-not (Room)) { throw 'the front door has to run the engines first (it sets a new model up for them): engine-room.ps1 engines-new' }
        if ($null -ne (Fetches)) { 'The front door fetches models already.'; break }
        Test-Idle
        $s = Restart-Northstar { Ask "$Live/gw/status" } 150 { Set-Choice 'new' 'downloads' }
        Say-Broken 'The switch'
        $f = Fetches
        if ($s -and $null -ne $f) { "The front door finds and fetches models. Northstar was away for $s seconds.$(if ($f.Count) { " $($f.Count) from before $(if ($f.Count -eq 1) { 'is' } else { 'are' }) on the list." }) The way back: engine-room.ps1 downloads-old"; break }
        $why = [string](Get-Content "$Root\logs\front-door.log" -Tail 300 -ErrorAction SilentlyContinue | Where-Object { $_ -match "models can't be fetched" } | Select-Object -Last 1)
        $b = Restart-Northstar { Ask "$Live/gw/status" } 150 { Set-Choice 'old' 'downloads' }
        throw "models could not be fetched from the front door here, so the old gateway does it as before$(if (-not $b) { ', but Northstar does not answer' }). $why See $Root\logs\front-door.log."
    }
    'downloads-old' {
        if ($null -eq (Fetches) -and (Get-Choice 'downloads') -ne 'new') { 'The old gateway fetches models already.'; break }
        Test-Idle; $f = Test-Fetches
        $s = Restart-Northstar { (Ask "$Live/gw/status") -and $null -eq (Fetches) } 150 { Set-Choice 'old' 'downloads' }
        Say-Broken 'The way back'
        if (-not $s) { throw "Northstar does not answer: see $Root\logs\front-door.log and gateway.log" }
        "The old gateway finds and fetches models again, $s seconds after the restart began.$(Say-Fetches $f)"
    }
    'manage-new' {
        if (-not (Running-Door)) { throw 'the front door has to be in use first: engine-room.ps1 new' }
        foreach ($k in @(@('data', 'your data has to be in the store'), @('engines', 'the front door has to run the engines'), @('downloads', 'the front door has to fetch the models'))) { if ((Get-Choice $k[0]) -ne 'new') { throw "$($k[1]) first: engine-room.ps1 $($k[0])-new" } }
        if ((Get-Choice 'frame') -notin 'new', 'try') { throw 'the new look has to be on first: engine-room.ps1 frame-new' }
        Set-Choice 'new' 'manage'
        if (-not (Ask "$Live/api/v1/manage" 15)) { Set-Choice 'old' 'manage'; throw "Settings did not answer, so today's stays. Is northstar.exe older than the page? (engine-room.ps1 get, then new)" }
        'The new Settings page is on. Open Northstar again to see it. The way back: engine-room.ps1 manage-old, or at the end of the page itself.'
    }
    'manage-old' { Set-Choice 'old' 'manage'; "Today's Settings page is back. Open Northstar again to see it." }
    'setup-new' {
        if (-not (Ask "$Live/api/v1/manage")) { throw 'setup shows parts of the new Settings, so that has to be on first: engine-room.ps1 manage-new' }
        if (-not (Test-Path -LiteralPath "$Root\web\setup-new.js")) { throw "$Root\web has no setup-new.js yet: update Northstar first" }
        Set-Choice 'new' 'setup'
        'Setup in the new look is on: a PC that is not set up yet opens with it. The way back: engine-room.ps1 setup-old'
    }
    'setup-old' { Set-Choice 'old' 'setup'; "Today's setup is back." }
    { $_ -like 'frame-*' } {
        $w = $Do.Substring(6)
        if ($w -ne 'old') {
            if (-not (Running-Door)) { throw 'the front door shows the new look, so it has to be in use first: engine-room.ps1 new' }
            if (-not (Test-Path -LiteralPath "$Root\web\frame.html")) { throw "$Root\web has no frame.html yet: update Northstar first" }
        }
        Set-Choice $w 'frame'
        # The page is asked for as a device would that never chose: does it say what was just set?
        if ($w -ne 'old') {
            $page = Ask "$Live/" 15
            if ($page -notmatch "data-frame=`"$w`"" -or ($w -eq 'new' -and $page -notmatch 'id="sections"')) { Set-Choice 'old' 'frame'; throw "the page did not come as it should, so today's look stays. Is northstar.exe older than the page? (engine-room.ps1 get, then new)" }
        }
        switch ($w) {
            'new' { 'The new look is on. Open Northstar again to see it. The way back: engine-room.ps1 frame-old, or for one device: Settings > Appearance.' }
            'try' { 'Today''s look stays. On the device that should try the new one: open Northstar again, Settings > Try the new look on this device.' }
            default { 'Today''s look is back for every device. Open Northstar again to see it.' }
        }
    }
    'data-old' {
        Assert-NoLogin 'the old files can be read without it'
        Test-Idle; $f = Test-Fetches; $script:owed = 1; $n = Count-Waiting
        $s = Restart-Northstar { (Ask "$Live/gw/chats") -and (($script:owed -and -not $Force) -or -not (Store)) } 150 { Finish-OldFiles; if (-not $script:owed -or $Force) { Set-Choice 'old' 'downloads'; Set-Choice 'old' 'engines'; Set-Choice 'old' 'data' } }
        Say-Broken 'The way back'
        if ($owed -and -not $Force) {
            if ($owed -eq 2) { throw "Nothing was switched, and nothing was written over. $why $(Who-Answers) To run without the front door until that is mended: engine-room.ps1 old" }
            throw "Nothing was switched, and nothing was written over: not everything could be read or written now (see above). $(Who-Answers) Close what uses those files and try again."
        }
        if (-not $s) { throw "Northstar does not answer: see $Root\logs\front-door.log and gateway.log" }
        "The old gateway answers for your data again, $s seconds after the restart began.$(Left-Behind)$(Say-Waiting $n)$(Say-Fetches $f)"
    }
    'data-code' { & $Exe data recovery-code --root $Root; if ($LASTEXITCODE) { exit 1 } }
    'data-recover' {
        & $Exe data recover --root $Root; if ($LASTEXITCODE) { exit 1 }
        if ((Get-Choice 'data') -eq 'new' -and -not (Store)) { Test-Idle; $s = Restart-Northstar { Ask "$Live/gw/status" } 150; Who-Answers }
    }
    'old' {
        Assert-NoLogin 'the gateway alone would let everybody in without it'
        # Without the store or the program this still works: it is what's left when nothing else does.
        Test-Idle; $f = Test-Fetches; $script:owed = 1
        $s = Restart-Northstar { (Ask "$Live/gw/whoami") -and (($script:owed -eq 1 -and -not $Force) -or -not (Running-Door)) } 120 { Finish-OldFiles; if ($script:owed -ne 1 -or $Force) { Set-Choice 'old' 'frame'; Set-Choice 'old' 'downloads'; Set-Choice 'old' 'engines'; Set-Choice 'old' } }
        Say-Broken 'The way back'
        if ($owed -eq 1 -and -not $Force) { throw "Nothing was switched, and nothing was written over: not everything could be read or written now (see above). $(Who-Answers) Close what uses those files and try again." }
        if (-not $s) { throw "the gateway does not answer: see $Root\logs\gateway.log" }
        "Northstar is back to the gateway alone, $s seconds after the restart began.$(Left-Behind)$(Say-Fetches $f)"
    }
}
