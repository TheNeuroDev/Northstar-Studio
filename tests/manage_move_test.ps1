# "Transfer to another PC" on Windows: the real program makes the file, also with a name in it that isn't English, and refuses without a
# password. Nothing else opens it, and a second Northstar takes it in with the password. What it does in all other cases: engine-room\tests\manage_move.rs.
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
$word = 'a long enough one'; $out = '{"code":true,"password":"' + $word + '"}'
# Opened with its password, as the page does it.
function Look($pc, $path) { [void](Ask $pc '/api/v1/manage/move/look' (@{ path = $path } | ConvertTo-Json -Compress)); $l = Until-Over $pc; if ($l.state -ne 'password') { return $l }; [void](Ask $pc '/api/v1/manage/move/look' (@{ password = $word } | ConvertTo-Json -Compress)); return (Until-Over $pc) }
function Until-Over($pc) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.Elapsed.TotalSeconds -lt 60) { $j = (Ask $pc '/api/v1/manage/move').job; if ($j -and $j.state -ne 'running') { return $j }; Start-Sleep -Milliseconds 100 }; throw 'it never ends' }
try {
    $a = Start-Pc 'A'; $e = [string][char]0xe9; $picture = "b$e $([char]0x6f22).png"
    [void](Ask $a '/gw/chats/save' '{"id":"c_windows01","title":"One","updated":5,"messages":[{"id":"a","role":"user","text":"hello"}]}')
    Put "$($a.home)\Code\my game\$($e)t$e.txt" 'one'; Put "$($a.home)\Studio\2026-12\$picture" 'made up'
    Put "$($a.home)\Studio\gallery.jsonl" ((@{ id = 'j_1-0'; kind = 'image'; file = "2026-12/$picture"; created = 1000 } | ConvertTo-Json -Compress) + "`r`n")
    $no = try { [void](Ask $a '/api/v1/manage/move/out' '{"code":true}'); 200 } catch { $x = $_.Exception; while ($x.InnerException) { $x = $x.InnerException }; [int]$x.Response.StatusCode }
    Say ($no -eq 400 -and -not (Get-ChildItem -LiteralPath "$($a.home)\Downloads")) 'without a password there is no file' $no
    [void](Ask $a '/api/v1/manage/move/out' $out); $j = Until-Over $a
    Say ($j.state -eq 'done' -and $j.path -like "$($a.home)\Downloads\Northstar *.northstar") 'the file is made, in Downloads' ($j | ConvertTo-Json -Compress)
    $zip = "$dir\file.zip"; Copy-Item -LiteralPath $j.path $zip; $opens = try { Expand-Archive -LiteralPath $zip -DestinationPath "$dir\open" -ErrorAction Stop; $true } catch { $false }
    $raw = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($j.path))
    Say (-not $opens -and $raw.StartsWith('NSLOCK') -and -not $raw.Contains('hello') -and -not $raw.Contains('c_windows01')) 'and nothing in it can be read without the password'
    $b = Start-Pc 'B'
    $k = Look $b $j.path
    Say ($k.state -eq 'looked') 'another Northstar looks into it' ($k | ConvertTo-Json -Compress -Depth 5)
    [void](Ask $b '/api/v1/manage/move/in' '{}'); $k = Until-Over $b
    Say ($k.state -eq 'done' -and (Ask $b '/gw/chats/c_windows01').title -eq 'One' -and (Test-Path -LiteralPath "$($b.home)\Studio\2026-12\$picture") -and (Test-Path -LiteralPath "$($b.home)\Code\my game\$($e)t$e.txt")) 'and takes it in' ($k | ConvertTo-Json -Compress -Depth 5)
    # The same file where Windows has a hand on it: another program reads it meanwhile.
    $hand = [IO.File]::Open($j.path, 'Open', 'Read', 'Read')
    try { $k = Look $b $j.path } finally { $hand.Dispose() }
    Say ($k.state -eq 'looked' -and @($k.parts | Where-Object { $_.new + $_.beside }).Count -eq 0) 'once more: nothing in it is new' ($k | ConvertTo-Json -Compress -Depth 5)
    # Windows lets a program keep a file to itself. The rest is made all the same, it says that one is missing, and the next time it is there.
    $shut = "$($a.home)\Code\my game\shut.db"; Put $shut 'one more'; $hand = [IO.File]::Open($shut, 'Open', 'ReadWrite', 'None')
    try { [void](Ask $a '/api/v1/manage/move/out' $out); $j = Until-Over $a } finally { $hand.Dispose() }
    Say ($j.state -eq 'done' -and "$($j.left)" -match '^1 file could not be read') 'a file that is open elsewhere: the rest is made, and it says so' ($j | ConvertTo-Json -Compress -Depth 5)
    $k = Look $b $j.path; Say ($k.state -eq 'looked') 'and that file can be used' ($k | ConvertTo-Json -Compress -Depth 5)
    [void](Ask $a '/api/v1/manage/move/out' $out); $j = Until-Over $a; $k = Look $b $j.path; if ($k.state -eq 'looked') { [void](Ask $b '/api/v1/manage/move/in' '{}'); $k = Until-Over $b }
    $new = "$($b.home)\Code\my game-from-another-PC\shut.db"; Say ($k.state -eq 'done' -and (Test-Path -LiteralPath $new) -and [IO.File]::ReadAllText($new) -eq 'one more' -and -not (Test-Path -LiteralPath "$($b.home)\Code\my game\shut.db")) 'closed again it comes along, beside the project that is there already' ($k | ConvertTo-Json -Compress -Depth 5)
} catch { Say $false 'ran to its end' "$_ $($_.ScriptStackTrace)" }
finally {
    Remove-Item Env:\NORTHSTAR_TEST_DOWNLOADS -ErrorAction SilentlyContinue
    foreach ($p in $script:runs) { try { $p.Kill(); [void]$p.WaitForExit(5000) } catch {} }
    Start-Sleep -Milliseconds 300; Remove-Item -LiteralPath $dir -Recurse -Force -ErrorAction SilentlyContinue
}
if ($script:bad) { "$($script:bad) failed"; exit 1 }; 'all ok'; exit 0
