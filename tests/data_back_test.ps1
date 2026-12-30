# The way back (scripts\engine-room.ps1 data-old, and old) from every state it can start in, on a real Windows with the real task:
#   the front door   runs / was stopped / fell over in the middle of a save, and the old gateway went on alone
#   the store        fine / held by another program / damaged / not there (its drive is off)
#   the program      there / gone (a virus scanner) / no program any more
#   an old file      held by another program
# In every one of them both sides have something new in the same chat. However it ends: Northstar answers, nothing newer was written
# over, and what the script says is true. It registers the "Northstar Gateway" task, so it runs only on GitHub's throwaway machine.
param([string]$Exe = $env:NORTHSTAR_TEST_DOOR)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { 'SKIP: registers the Northstar Gateway task, so it runs only on GitHub'; exit 3 }
$script:bad = 0; $script:table = @()
$repo = Split-Path -Parent $PSScriptRoot; $dir = 'C:\ns-back'; $root = "$dir\Engine"; $base = "$dir\base"; $u8 = New-Object Text.UTF8Encoding $false; $b = 'http://127.0.0.1:1240'
New-Item -ItemType Directory -Force $dir, "$dir\Chats\.trash", "$dir\Studio\2026-12", "$dir\Studio\.trash", "$dir\gone" | Out-Null; Copy-Item (Join-Path $repo 'desktop') $root -Recurse; Copy-Item $Exe "$root\northstar.exe"
Get-ChildItem "$root\config" -Filter *.json | Remove-Item
function Put($f, $t) { [IO.File]::WriteAllText($f, $t, $u8) }
function Read-It($f) { try { return [IO.File]::ReadAllText($f) } catch { return '' } }
Put "$root\config\paths.json" (@{ code = "$dir\Code"; studio = "$dir\Studio"; chats = "$dir\Chats" } | ConvertTo-Json)
function Chat($id, [string[]]$say) { $n = 0; return '{"id":"' + $id + '","title":"' + $id + '","updated":5,"messages":[' + (($say | ForEach-Object { $n++; '{"id":"' + ($_ -replace '\W', '') + $n + '","role":"user","text":"' + $_ + '"}' }) -join ',') + ']}' }
foreach ($i in 1..6) { Put "$dir\Chats\c_made000$i.json" (Chat "c_made000$i" 'one', 'two') }
Put "$dir\Chats\memory.json" '{"enabled":true,"auto":true,"items":[{"id":"m_0123456789ab","text":"Likes short answers","at":5,"from":"chat","topic":"prefs"}]}'
Put "$dir\Studio\2026-12\p1.png" 'image 1'; Put "$dir\Studio\gallery.jsonl" ('{"id":"j1-0","kind":"image","file":"2026-12/p1.png","thumb":"2026-12/p1.png","prompt":"x","created":1001}' + "`r`n")
$a = New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File $root\gateway.ps1"
Register-ScheduledTask -TaskName 'Northstar Gateway' -Action $a -Principal (New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType S4U -RunLevel Highest) | Out-Null
function Room([string]$x) { $ErrorActionPreference = 'Continue'; return (& powershell -NoProfile -ExecutionPolicy Bypass -File "$repo\scripts\engine-room.ps1" $x -Root $root 2>&1 | Out-String).Trim() -replace '\s+', ' ' }
function Get-It($p) { $w = New-Object Net.WebClient; $w.Encoding = $u8; try { return $w.DownloadString("$b$p") } catch { return "error: $_" } finally { $w.Dispose() } }
function Post-It($p, $t) { $w = New-Object Net.WebClient; $w.Encoding = $u8; $w.Headers['Origin'] = $b; $w.Headers['Content-Type'] = 'application/json'; try { return $w.UploadString("$b$p", $t) } catch { return "error: $_" } finally { $w.Dispose() } }
function Wait-For([scriptblock]$ok, $what, $sec = 60) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.Elapsed.TotalSeconds -lt $sec) { if (& $ok) { return }; Start-Sleep -Milliseconds 200 }; throw "waited $sec s for $what" }
function Stop-All {
    Stop-ScheduledTask 'Northstar Gateway' -ErrorAction SilentlyContinue
    Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -like "*$root\gateway.ps1*" } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    Get-Process northstar* -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Wait-For { -not (Get-Process northstar* -ErrorAction SilentlyContinue) } 'the program to end'
}
function Mirror($from, $to) { robocopy $from $to /MIR /R:20 /W:1 /NFL /NDL /NJH /NJS /NP | Out-Null; if ($LASTEXITCODE -ge 8) { throw "robocopy $from ($LASTEXITCODE)" } }
$parts = 'Chats', 'Studio', 'Data', 'Engine\config'
# Does something to the store as soon as the front door lets go of it: holds it, damages it, or takes it away. Until the file "done" is there.
$meddle = @'
param($what, $data, $done, $to)
while ($true) {
    try {
        if ($what -eq 'away') { [IO.Directory]::Move($data, $to); break }
        $f = [IO.File]::Open("$data\northstar.db", 'Open', 'ReadWrite', 'None')
        if ($what -eq 'damaged') { $x = New-Object byte[] $f.Length; $f.Write($x, 0, $x.Length); $f.Dispose(); foreach ($e in 'wal', 'shm') { [IO.File]::Delete("$data\northstar.db-$e") }; break }
        [IO.File]::WriteAllText("$done.has", 'x'); while (-not [IO.File]::Exists($done)) { Start-Sleep -Milliseconds 50 }; $f.Dispose(); exit 0
    } catch { Start-Sleep -Milliseconds 20 }
}
[IO.File]::WriteAllText("$done.has", 'x')
'@
Put "$dir\meddle.ps1" $meddle
$script:n = 0
function Try-It($door, $trouble, $cmd) {
    $script:n++; $name = "$cmd | front door $door | $trouble"; $wrong = @(); $done = "$dir\gone\done-$n"; $held = $null; $helper = $null
    try {
        Stop-All
        foreach ($p in $parts) { Mirror "$base\$p" "$dir\$p" }
        Copy-Item $Exe "$root\northstar.exe" -Force
        Start-ScheduledTask 'Northstar Gateway'; Wait-For { (Get-It '/api/v1/data') -notmatch '^error' } 'the store'
        # Saved in the store, and its old file could not be written: another program had it.
        $h = [IO.File]::Open("$dir\Chats\c_made0002.json", 'Open', 'Read', 'None')
        $r = Post-It '/gw/chats/save' (Chat 'c_made0002' 'one', 'two', 'FROM-THE-STORE'); if ($r -notmatch '"ok":true') { $wrong += "the save: $r" }
        if ($door -eq 'fell over') { Get-Process northstar | Stop-Process -Force } elseif ($door -eq 'stopped') { Stop-All }
        $h.Dispose()
        # Then something newer came into the old file: from the old gateway alone, or from another program.
        $new = Chat 'c_made0002' 'one', 'two', 'NEWER'
        if ($door -eq 'fell over') { Wait-For { (Get-It '/gw/whoami') -notmatch '^error' -and (Get-It '/api/v1/version') -match '^error' } 'the old gateway alone'; $r = Post-It '/gw/chats/save' $new; if ($r -notmatch '"ok":true') { $wrong += "the old gateway's save: $r" }; [void](Post-It '/gw/memory/add' '{"text":"NEWER-NOTE"}') }
        else { Put "$dir\Chats\c_made0002.json" $new; Put "$dir\Chats\memory.json" (Read-It "$dir\Chats\memory.json").Replace('"items":[', '"items":[{"id":"m_bbbbbbbbbbbb","text":"NEWER-NOTE","at":6,"from":"chat","topic":"prefs"},') }
        switch ($trouble) {
            'nothing wrong' {}
            'an old file is held' { $held = [IO.File]::Open("$dir\Chats\c_made0003.json", 'Open', 'Read', 'None') }
            'no program' { Move-Item "$root\northstar.exe" "$dir\gone\northstar-$n.exe" }
            'a broken program' { Move-Item "$root\northstar.exe" "$dir\gone\northstar-$n.exe"; Put "$root\northstar.exe" 'not a program' }
            default { $w = @{ 'the store is held' = 'held'; 'the store is damaged' = 'damaged'; 'the store is not there' = 'away' }[$trouble]
                $helper = Start-Process powershell -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "$dir\meddle.ps1", $w, "$dir\Data", $done, "$dir\gone\Data-$n" -WindowStyle Hidden -PassThru
                if ($door -ne 'runs') { Wait-For { Test-Path "$done.has" } 'the trouble' } }
        }
        $o = Room $cmd

        # ---- what has to be true, whatever happened ----
        $who = Get-It '/gw/whoami'; if ($who -match '^error') { $wrong += 'NORTHSTAR DOES NOT ANSWER' }
        $door2 = (Get-It '/api/v1/version') -notmatch '^error'; $store = (Get-It '/api/v1/data') -notmatch '^error'
        $file = Read-It "$dir\Chats\c_made0002.json"; if ($file -notmatch 'NEWER') { $wrong += 'THE NEWER CHAT WAS WRITTEN OVER' }
        if ((Read-It "$dir\Chats\memory.json") -notmatch 'NEWER-NOTE') { $wrong += 'THE NEWER NOTE WAS WRITTEN OVER' }
        if ((Get-It '/gw/chats/c_made0002') -notmatch 'NEWER') { $wrong += 'the page does not get the newer chat' }
        foreach ($i in 1, 4, 5, 6) { if ((Read-It "$dir\Chats\c_made000$i.json") -cne (Read-It "$base\Chats\c_made000$i.json")) { $wrong += "c_made000$i changed" } }
        if ((Read-It "$dir\Studio\gallery.jsonl") -notmatch 'j1-0') { $wrong += 'the gallery lost its entry' }
        $said = if ($o -match 'nothing was switched') { 'stays' } elseif ($o -match 'answers for your data again|back to the gateway alone') { 'went back' } else { 'unclear' }
        if ($o -match 'with your data in the store' -and -not $store) { $wrong += 'it says the store is in use, and it is not' }
        if ($o -match 'old gateway answers for your data' -and $store) { $wrong += 'it says the old gateway answers, and the store does' }
        # ---- what is meant to happen ----
        $cant = $trouble -in 'the store is held', 'the store is not there', 'no program', 'a broken program'
        $want = if ($trouble -eq 'an old file is held' -or ($cant -and $cmd -eq 'data-old')) { 'stays' } else { 'went back' }
        if ($said -ne $want) { $wrong += "$said, should be: $want" }
        $choice = Read-It "$root\config\engine-room.json" | ConvertFrom-Json; $word = if ($cmd -eq 'old') { $choice.door } else { $choice.data }
        if ($word -ne $(if ($want -eq 'stays') { 'new' } else { 'old' })) { $wrong += "engine-room.json says $word" }
        if ($want -eq 'went back' -and ($store -or ($cmd -eq 'old' -and $door2))) { $wrong += 'the front door still answers' }
        $all = (Get-ChildItem "$dir\Chats" -Filter c_*.json | ForEach-Object { Read-It $_.FullName }) -join "`n"
        if ($trouble -eq 'nothing wrong' -and $all -notmatch 'FROM-THE-STORE') { $wrong += 'what only the store had is not in the old files' }
        if ($trouble -eq 'the store is damaged' -and -not ($o -match 'was damaged' -and $o -match 'Keep this file: C:\\ns-back\\Data\\northstar\.damaged-\d+\.db' -and $o -match 'may be only in it' -and (Test-Path "$dir\Data\northstar.damaged-*.db"))) { $wrong += 'it does not say that the store was damaged' }
        if ($cant -and $o -notmatch 'can''t be used|can''t be read') { $wrong += 'it does not say why' }
        if ($cant -and $cmd -eq 'old' -and $o -notmatch 'it stays there until the store is used again') { $wrong += 'it does not say what may be missing' }
        if ($trouble -notin 'an old file is held', 'no program', 'a broken program') { $c = Get-ChildItem "$dir\Data\before" -Filter '*-way-back' | Sort-Object Name | Select-Object -Last 1; if (-not $c -or (Read-It "$($c.FullName)\Chats\c_made0002.json") -notmatch 'NEWER') { $wrong += 'no full copy from before' } }
        # ---- and once the trouble is over, what only the store had is there too ----
        if ($cant -or $trouble -eq 'an old file is held') {
            Put $done 'x'; if ($held) { $held.Dispose(); $held = $null }; if ($helper) { [void]$helper.WaitForExit(5000) }
            Stop-All
            if ($trouble -eq 'the store is not there') { [IO.Directory]::Move("$dir\Data", "$dir\gone\Data-empty-$n"); [IO.Directory]::Move("$dir\gone\Data-$n", "$dir\Data") }
            Copy-Item $Exe "$root\northstar.exe" -Force
            $t = (& "$root\northstar.exe" data old-files --root $root | Out-String); if ($LASTEXITCODE) { $wrong += "afterwards: $t" }
            $all = (Get-ChildItem "$dir\Chats" -Filter c_*.json | ForEach-Object { Read-It $_.FullName }) -join "`n"
            if ($all -notmatch 'FROM-THE-STORE' -or $all -notmatch 'NEWER') { $wrong += 'afterwards one side is missing' }
        }
        $script:table += "$cmd | $door | $trouble | $said | $(if ($wrong) { 'WRONG' } else { 'right' })"
        if ($wrong) { "  FAIL $name   $($wrong -join '; ')"; "       $o"; $script:bad++ } else { "  ok   $name -> $said"; if ($door -eq 'fell over') { "       $o" } }
    } catch { "  FAIL $name   $($wrong -join '; ') $_ (line $($_.InvocationInfo.ScriptLineNumber))"; "       $o"; $script:bad++; $script:table += "$cmd | $door | $trouble | ? | WRONG" }
    finally { Put $done 'x'; if ($held) { $held.Dispose() }; if ($h) { $h.Dispose() }; if ($helper -and -not $helper.HasExited) { $helper.Kill() } }
}
try {
    $o = Room new; if ($o -notmatch 'The front door is in use') { throw $o }
    $o = Room data-new; if ($o -notmatch 'Your data is in the store: 6 chats') { throw $o }
    Stop-All
    foreach ($p in $parts) { Mirror "$dir\$p" "$base\$p" }
    foreach ($cmd in 'data-old', 'old') { foreach ($trouble in 'nothing wrong', 'an old file is held', 'the store is held', 'the store is damaged', 'the store is not there', 'no program', 'a broken program') { foreach ($door in 'runs', 'stopped', 'fell over') { Try-It $door $trouble $cmd } } }
    ''; 'way back | front door | trouble | what it did | right?'; $table
} catch { "  FAIL $_"; $script:bad++ } finally {
    if ($bad) { foreach ($l in 'front-door.log', 'gateway.log') { "--- $l"; Get-Content "$root\logs\$l" -Tail 40 -ErrorAction SilentlyContinue } }
    try { Stop-All } catch {}; Unregister-ScheduledTask 'Northstar Gateway' -Confirm:$false
}
if ($bad) { "$bad failed"; exit 1 }
"all $n passed"
