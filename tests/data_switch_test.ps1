# Your data into the front door's store and back with scripts\engine-room.ps1, as on a real computer, with made-up data: the trial,
# the move, changes on both sides, the way back and forward again. It registers the "Northstar Gateway" task and uses port 1240,
# so it runs only on GitHub's throwaway machine.
param([string]$Exe = $env:NORTHSTAR_TEST_DOOR)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { 'SKIP: registers the Northstar Gateway task, so it runs only on GitHub'; exit 3 }
$script:bad = 0
function Say($ok, $what, $got = '') { if ($ok) { "  ok   $what" } else { "  FAIL $what   $got"; $script:bad++ } }
$repo = Split-Path -Parent $PSScriptRoot; $dir = 'C:\ns-data'; $root = "$dir\Engine"; $u8 = New-Object Text.UTF8Encoding $false; $b = 'http://127.0.0.1:1240'
New-Item -ItemType Directory -Force $dir, "$dir\Chats\.trash", "$dir\Studio\2026-12", "$dir\Studio\.trash" | Out-Null; Copy-Item (Join-Path $repo 'desktop') $root -Recurse; Copy-Item $Exe "$root\northstar.exe"
Get-ChildItem "$root\config" -Filter *.json | Remove-Item
function Put($f, $t) { [IO.File]::WriteAllText($f, $t, $u8) }
Put "$root\config\paths.json" (@{ code = "$dir\Code"; studio = "$dir\Studio"; chats = "$dir\Chats" } | ConvertTo-Json)
$odd = [string][char]0x6F22 + [char]0xE9 + [char]::ConvertFromUtf32(0x1F600)
function Chat($id, $n) { return '{"id":"' + $id + '","title":"' + $odd + '","updated":' + $n + ',"messages":[' + ((1..3 | ForEach-Object { '{"id":"m' + $_ + '","role":"user","text":"' + $odd + " $id $_" + '"}' }) -join ',') + ',{"id":"p","role":"user","text":"","images":["data:image/png;base64,' + ('QUJD' * 2000) + '"]}],"mine":{"b":1.50,"a":null}}' }
foreach ($i in 1..60) { Put "$dir\Chats\c_made$('{0:d4}' -f $i).json" (Chat "c_made$('{0:d4}' -f $i)" $i) }
Put "$dir\Chats\c_broken001.json" '{"id":"c_bro'
Put "$dir\Chats\c_made0001.sync-conflict-20261212-101010-ABCDEFG.json" (Chat 'c_made0001' 1)   # what a sync program leaves: the same chat inside
Put "$dir\Chats\memory.json" '{"enabled":true,"auto":true,"items":[{"id":"m_0123456789ab","text":"Likes short answers","at":5,"from":"chat","topic":"prefs"}]}'
function Entry($i) { Put "$dir\Studio\2026-12\p$i.png" "image $i"; return '{"id":"j' + $i + '-0","kind":"image","file":"2026-12/p' + $i + '.png","thumb":"2026-12/p' + $i + '.png","prompt":"' + $odd + '","created":' + (1000 + $i) + '}' }
Put "$dir\Studio\gallery.jsonl" (((1..5 | ForEach-Object { Entry $_ }) -join "`r`n") + "`r`n")
$a = New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File $root\gateway.ps1"
Register-ScheduledTask -TaskName 'Northstar Gateway' -Action $a -Principal (New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType S4U -RunLevel Highest) | Out-Null
function Room([string[]]$x) { $ErrorActionPreference = 'Continue'; $o = (& powershell -NoProfile -ExecutionPolicy Bypass -File "$repo\scripts\engine-room.ps1" @x -Root $root 2>&1 | Out-String).Trim(); Write-Host "       $($x -join ' '): $(($o -replace '\s+', ' ') -replace '^(.{900}).*$', '$1 ...')"; return $o }
function Get-It($p, $at = $b) { $w = New-Object Net.WebClient; $w.Encoding = $u8; try { return $w.DownloadString("$at$p") } catch { return "error: $_" } finally { $w.Dispose() } }
function Post-It($p, $t, $at = $b) { $w = New-Object Net.WebClient; $w.Encoding = $u8; $w.Headers['Origin'] = $at; $w.Headers['Content-Type'] = 'application/json'; try { return $w.UploadString("$at$p", $t) } catch { return "error: $_" } finally { $w.Dispose() } }
function Files { @(Get-ChildItem "$dir\Chats", "$dir\Studio" -Recurse -File -Force | Sort-Object FullName | ForEach-Object { "$($_.FullName) $((Get-FileHash -LiteralPath $_.FullName).Hash)" }) -join "`n" }
function Ids { ([regex]'"id":"(j\d+)-0"').Matches((Get-It '/gw/gallery')) | ForEach-Object { $_.Groups[1].Value } }
try {
    $o = Room new; Say ($o -match 'The front door is in use') 'the front door runs' $o
    $before = Files
    $o = Room data-trial; Say ($o -match 'everything that can be read is the same' -and $o -match 'c_broken001' -and $o -match 'sync-conflict' -and (Files) -eq $before -and -not (Test-Path "$dir\Data\northstar.db")) 'the trial compares every item and changes nothing' $o
    $old = @{}; foreach ($p in '/gw/chats', '/gw/chats/c_made0007', '/gw/memory', '/gw/gallery') { $old[$p] = Get-It $p }
    $o = Room data-new; Say ($o -match 'Your data is in the store: 60 chats, 1 notes, 5 gallery items') 'the move' $o
    foreach ($p in $old.Keys) { $n = Get-It $p; $same = (ConvertTo-Json ($n | ConvertFrom-Json) -Depth 9) -eq (ConvertTo-Json ($old[$p] | ConvertFrom-Json) -Depth 9); Say $same "$p answers as before" "$($n.Substring(0, [Math]::Min(200, $n.Length))) / $($old[$p].Substring(0, [Math]::Min(200, $old[$p].Length)))" }
    Say (@(Get-ChildItem "$dir\Data\before\*\Chats\*.json").Count -eq 63) 'a full copy of the old files is there'
    $o = Room status; Say ($o -match 'your data: the front door''s store \(60 chats') 'status says so' $o

    # ---- days with the store: every kind of change, and a picture that the old gateway makes ----
    [void](Post-It '/gw/chats/save' (Chat 'c_new00001' 900)); [void](Post-It '/gw/chats/delete' '{"ids":["c_made0003"]}'); [void](Post-It '/gw/memory/add' '{"text":"From the store"}')
    [IO.File]::AppendAllText("$dir\Studio\gallery-new.jsonl", "$(Entry 6)`r`n", $u8)
    Say ((Ids) -join ' ' -eq 'j6 j5 j4 j3 j2 j1') 'a new picture is in the list at once' ((Ids) -join ' ')
    $r = Post-It '/gw/delete' '{"ids":["j2-0"]}'; Say ($r -match '"removed":1' -and (Test-Path "$dir\Studio\.trash\2026-12_p2.png")) 'a picture is deleted' $r
    $s = (Get-It '/gw/status' | ConvertFrom-Json).saved; Say ($s -eq 5) 'the old gateway counts the same pictures, so other devices notice' $s

    # ---- a slip of the hand in paths.json, which says where all of it is: it is mended before the store is opened ----
    $good = [IO.File]::ReadAllText("$root\config\paths.json"); Put "$root\config\paths.json" '{ "chats": "C:\ns-data\Chats" }'
    $o = Room new; $d = try { Get-It '/api/v1/data' | ConvertFrom-Json } catch { $null }
    Say ($d.chats -eq 60 -and [IO.File]::ReadAllText("$root\config\paths.json") -eq $good -and (Test-Path "$root\config\paths.json.broken-*") -and -not (Test-Path 'C:\Northstar\Data')) 'a slip in paths.json is mended at the start, and the data is there' $o

    # ---- the way back, while a file is in use: nothing is switched, and nothing is lost ----
    $held = [IO.File]::Open("$dir\Chats\c_made0008.json", 'Open', 'Read', 'None')
    $r = Post-It '/gw/chats/save' (Chat 'c_made0008' 890); Say ($r -match '"ok":true' -and (Get-It '/api/v1/data' | ConvertFrom-Json).behind -eq 1) 'a save counts while its old file is in use' $r
    $o = Room data-old; Say ($o -match 'nothing was switched' -and $o -match 'c_made0008' -and $o -match 'with your data in the store' -and (Get-It '/api/v1/data' | ConvertFrom-Json).behind -eq 1) 'the way back waits for it' $o
    $o = Room old; Say ($o -match 'nothing was switched' -and (Get-It '/api/v1/data') -notmatch '^error') 'and so does the gateway alone' $o
    $held.Dispose()

    # ---- the way back ----
    $o = Room data-old; $sec = if ($o -match 'again, ([\d.]+) seconds') { [double]$Matches[1] } else { 999 }
    Say ($sec -lt 60) "the way back takes less than a minute ($sec seconds)" $o
    Say ((Get-It '/api/v1/data') -match '^error') 'and the store is out of use'
    $c = (Get-It '/gw/chats' | ConvertFrom-Json).chats; Say ($c.Count -eq 60 -and $c[0].id -eq 'c_new00001' -and $c[0].title -ceq $odd -and -not ($c | Where-Object { $_.id -eq 'c_made0003' })) 'the old gateway has the new chat, and not the deleted one' "$($c.Count) $($c[0].id)"
    Say ((Get-It '/gw/chats/c_new00001' | ConvertFrom-Json).messages[3].images[0].Length -eq 8022) 'with its picture'
    Say ((Get-It '/gw/chats/c_made0008' | ConvertFrom-Json).updated -eq 890) 'and the change whose file was in use'
    Say ((Get-It '/gw/memory') -match 'From the store') 'and the new note'
    Say ((Ids) -join ' ' -eq 'j6 j5 j4 j3 j1' -and -not (Test-Path "$dir\Studio\gallery-new.jsonl")) 'and the gallery as it was' ((Ids) -join ' ')
    $r = Post-It '/gw/restore' '{"ids":["j2-0"]}'; Say ($r -match '"restored":1' -and (Ids) -contains 'j2') 'Undo works for what the store deleted' $r
    # Days with the old gateway.
    [void](Post-It '/gw/chats/save' (Chat 'c_old00001' 950)); [void](Post-It '/gw/chats/delete' '{"ids":["c_made0004"]}'); [void](Post-It '/gw/memory/add' '{"text":"From the old gateway"}'); [void](Post-It '/gw/delete' '{"ids":["j5-0"]}')

    # ---- forward again ----
    $o = Room data-new; Say ($o -match 'Your data is in the store: 60 chats, 3 notes, 5 gallery items') 'forward again, with all of it' $o
    Say (@(Get-ChildItem "$dir\Data\before" | Where-Object Name -match '^\d+$').Count -eq 2) 'with a full copy of its own'
    $c = (Get-It '/gw/chats' | ConvertFrom-Json).chats; Say ($c[0].id -eq 'c_old00001' -and -not ($c | Where-Object { $_.id -in 'c_made0003', 'c_made0004' })) 'the chats of both times' $c[0].id
    Say ((Ids) -join ' ' -eq 'j6 j4 j3 j2 j1') 'the pictures of both times' ((Ids) -join ' ')
    $d = Get-It '/api/v1/data' | ConvertFrom-Json; Say ($d.deleted -eq 3 -and $d.behind -eq 0) 'three things wait in Recently deleted' ($d | ConvertTo-Json -Compress)

    # ---- the gateway alone, without the front door ----
    $o = Room old; Say ($o -match 'gateway alone, [\d.]+ seconds') 'back to the gateway alone' $o
    $c = (Get-It '/gw/chats' | ConvertFrom-Json).chats; Say ($c.Count -eq 60 -and $c[0].id -eq 'c_old00001' -and (Get-It '/gw/memory') -match 'From the old gateway' -and (Ids) -join ' ' -eq 'j6 j4 j3 j2 j1') 'and it has everything' "$($c.Count) $((Ids) -join ' ')"

    # ---- the test copy with data of its own ----
    $before = Files
    $o = Room try, -Data; Say ($o -match 'The test copy runs' -and $o -match 'a copy of your data') 'a test copy gets a copy of the data' $o
    $t = 'http://127.0.0.1:1250'; [void](Post-It '/gw/chats/delete' '{"ids":["c_old00001"]}' $t); $r = Post-It '/gw/delete' '{"ids":["j1-0"]}' $t
    Say ($r -match '"removed":1' -and (Get-It '/gw/chats' $t) -notmatch 'c_old00001' -and (Files) -eq $before) 'what happens in it stays in it' $r
    [void](Room try-stop); Say (-not (Test-Path "$dir\Data-try") -and (Files) -eq $before) 'and nothing is left of it'
} finally {
    if ($bad) { foreach ($l in 'front-door.log', 'gateway.log') { "--- $l"; Get-Content "$root\logs\$l" -Tail 30 -ErrorAction SilentlyContinue } }
    Stop-ScheduledTask 'Northstar Gateway' -ErrorAction SilentlyContinue; Unregister-ScheduledTask 'Northstar Gateway' -Confirm:$false
}
if ($bad) { "$bad failed"; exit 1 }
'all passed'
