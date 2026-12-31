# "Move to another PC" on Windows: the real program makes the file, and what every Windows has opens it (Expand-Archive), also with a name
# that isn't English. Then a second Northstar takes it in. What it does in all other cases: engine-room\tests\manage_move.rs.
# -Exe is a debug build: only that one can be told where Downloads is. No service, no task, a port that is free.
param([string]$Exe = $env:NORTHSTAR_TEST_DEBUG, [string]$StandIn = $env:NORTHSTAR_TEST_STANDIN)
$ErrorActionPreference = 'Stop'
if (-not $Exe -or -not (Test-Path -LiteralPath $Exe)) { 'SKIP: needs a debug build of northstar.exe (-Exe)'; exit 3 }
. (Join-Path $PSScriptRoot 'stand_ins.ps1')
$script:bad = 0; $u8 = New-Object Text.UTF8Encoding $false; $dir = Join-Path $env:TEMP "ns-move-$PID"; $script:runs = @()
function Say($ok, $what, $got = '') { if ($ok) { "  ok   $what" } else { "  FAIL $what   $got"; $script:bad++ } }
function Put($path, $text) { New-Item -ItemType Directory -Force -Path (Split-Path $path) | Out-Null; [IO.File]::WriteAllText($path, $text, $u8) }
# A Northstar of its own, beside no gateway.
function Start-Pc($name) {
    $h = "$dir\$name"; $root = "$h\Engine"
    New-Item -ItemType Directory -Force "$h\Copy\Chats", "$h\Copy\Studio", "$h\Studio\.trash", "$h\Code", "$h\Downloads", "$root\config" | Out-Null
    if ($StandIn) { Put-StandIns $root $StandIn }
    Put "$root\web\index.html" '<html></html>'; Put "$root\config\engine-room.json" '{"manage":"new","frame":"new"}'
    $env:NORTHSTAR_TEST_DOWNLOADS = "$h\Downloads"
    $i = New-Object Diagnostics.ProcessStartInfo $Exe, "serve --root `"$root`" --port 0 --beside 1 --engines new --downloads new --data `"$h\Copy`""
    $i.UseShellExecute = $false; $i.RedirectStandardOutput = $true; $i.CreateNoWindow = $true
    $p = [Diagnostics.Process]::Start($i); $script:runs += $p; $line = $p.StandardOutput.ReadLine()
    if ($line -notmatch 'listening on (\d+)') { throw "it did not start: $line" }
    return @{ home = $h; url = "http://127.0.0.1:$($Matches[1])" }
}
function Ask($pc, $path, $body = $null) {
    $w = New-Object Net.WebClient; $w.Encoding = $u8; $w.Headers['Origin'] = $pc.url; $w.Headers['Content-Type'] = 'application/json'
    try { if ($null -eq $body) { return $w.DownloadString("$($pc.url)$path") | ConvertFrom-Json } else { return $w.UploadString("$($pc.url)$path", $body) | ConvertFrom-Json } } finally { $w.Dispose() }
}
function Until-Over($pc) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.Elapsed.TotalSeconds -lt 60) { $j = (Ask $pc '/api/v1/manage/move').job; if ($j -and $j.state -ne 'running') { return $j }; Start-Sleep -Milliseconds 100 }; throw 'it never ends' }
try {
    $a = Start-Pc 'A'; $e = [string][char]0xe9; $picture = "b$e $([char]0x6f22).png"
    [void](Ask $a '/gw/chats/save' '{"id":"c_windows01","title":"One","updated":5,"messages":[{"id":"a","role":"user","text":"hello"}]}')
    Put "$($a.home)\Code\my game\$($e)t$e.txt" 'one'; Put "$($a.home)\Studio\2026-12\$picture" 'made up'
    Put "$($a.home)\Studio\gallery.jsonl" ((@{ id = 'j_1-0'; kind = 'image'; file = "2026-12/$picture"; created = 1000 } | ConvertTo-Json -Compress) + "`r`n")
    [void](Ask $a '/api/v1/manage/move/out' '{"code":true}'); $j = Until-Over $a
    Say ($j.state -eq 'done' -and $j.path -like "$($a.home)\Downloads\Northstar *.northstar") 'the file is made, in Downloads' ($j | ConvertTo-Json -Compress)
    # Windows' own way to open a ZIP file: by its ending.
    $zip = "$dir\file.zip"; Copy-Item -LiteralPath $j.path $zip; Expand-Archive -LiteralPath $zip -DestinationPath "$dir\open"
    Say (([IO.File]::ReadAllText("$dir\open\chats\c_windows01.json") | ConvertFrom-Json).chat.messages[0].text -eq 'hello') 'Expand-Archive opens it, and a chat in it can be read'
    Say ((Test-Path -LiteralPath "$dir\open\gallery\files\2026-12\$picture") -and [IO.File]::ReadAllText("$dir\open\code\my game\$($e)t$e.txt") -eq 'one') 'names that are not English come out right' ((Get-ChildItem "$dir\open" -Recurse -File | ForEach-Object { $_.Name }) -join ', ')
    $l = [IO.File]::ReadAllText("$dir\open\manifest.json") | ConvertFrom-Json; $off = @($l.files | Where-Object { (Get-FileHash -LiteralPath "$dir\open\$($_.path -replace '/', '\')").Hash -ne $_.sha256 })
    Say ($l.files.Count -ge 6 -and $off.Count -eq 0) 'every file is what its list says' ($off | ConvertTo-Json -Compress)
    $b = Start-Pc 'B'
    [void](Ask $b '/api/v1/manage/move/look' (@{ path = $j.path } | ConvertTo-Json -Compress)); $k = Until-Over $b
    Say ($k.state -eq 'looked') 'another Northstar looks into it' ($k | ConvertTo-Json -Compress -Depth 5)
    [void](Ask $b '/api/v1/manage/move/in' '{}'); $k = Until-Over $b
    Say ($k.state -eq 'done' -and (Ask $b '/gw/chats/c_windows01').title -eq 'One' -and (Test-Path -LiteralPath "$($b.home)\Studio\2026-12\$picture") -and (Test-Path -LiteralPath "$($b.home)\Code\my game\$($e)t$e.txt")) 'and takes it in' ($k | ConvertTo-Json -Compress -Depth 5)
    # The same file where Windows has a hand on it: another program reads it meanwhile.
    $hand = [IO.File]::Open($j.path, 'Open', 'Read', 'Read')
    try { [void](Ask $b '/api/v1/manage/move/look' (@{ path = $j.path } | ConvertTo-Json -Compress)); $k = Until-Over $b } finally { $hand.Dispose() }
    Say ($k.state -eq 'looked' -and @($k.parts | Where-Object { $_.new + $_.beside }).Count -eq 0) 'once more: nothing in it is new' ($k | ConvertTo-Json -Compress -Depth 5)
    # Windows lets a program keep a file to itself. The rest is made all the same, it says that one is missing, and the next time it is there.
    $shut = "$($a.home)\Code\my game\shut.db"; Put $shut 'one more'; $hand = [IO.File]::Open($shut, 'Open', 'ReadWrite', 'None')
    try { [void](Ask $a '/api/v1/manage/move/out' '{"code":true}'); $j = Until-Over $a } finally { $hand.Dispose() }
    Say ($j.state -eq 'done' -and "$($j.left)" -match '^1 file could not be read') 'a file that is open elsewhere: the rest is made, and it says so' ($j | ConvertTo-Json -Compress -Depth 5)
    [void](Ask $b '/api/v1/manage/move/look' (@{ path = $j.path } | ConvertTo-Json -Compress)); $k = Until-Over $b; Say ($k.state -eq 'looked') 'and that file can be used' ($k | ConvertTo-Json -Compress -Depth 5)
    [void](Ask $a '/api/v1/manage/move/out' '{"code":true}'); $j = Until-Over $a; [void](Ask $b '/api/v1/manage/move/look' (@{ path = $j.path } | ConvertTo-Json -Compress)); $k = Until-Over $b; if ($k.state -eq 'looked') { [void](Ask $b '/api/v1/manage/move/in' '{}'); $k = Until-Over $b }
    $new = "$($b.home)\Code\my game-from-another-PC\shut.db"; Say ($k.state -eq 'done' -and (Test-Path -LiteralPath $new) -and [IO.File]::ReadAllText($new) -eq 'one more' -and -not (Test-Path -LiteralPath "$($b.home)\Code\my game\shut.db")) 'closed again it comes along, beside the project that is there already' ($k | ConvertTo-Json -Compress -Depth 5)
} catch { Say $false 'ran to its end' "$_ $($_.ScriptStackTrace)" }
finally {
    Remove-Item Env:\NORTHSTAR_TEST_DOWNLOADS -ErrorAction SilentlyContinue
    foreach ($p in $script:runs) { try { $p.Kill(); [void]$p.WaitForExit(5000) } catch {} }
    Start-Sleep -Milliseconds 300; Remove-Item -LiteralPath $dir -Recurse -Force -ErrorAction SilentlyContinue
}
if ($script:bad) { "$($script:bad) failed"; exit 1 }; 'all ok'; exit 0
