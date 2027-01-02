# The AI engines over to the front door and back with scripts\engine-room.ps1, as on a real computer, with made-up engines: the way
# back starts from every state in the table (northstar/part-3/states.md, "The switch"). After each one today's gateway answers, no
# engine of ours is left, a program of somebody else's with the same name still runs, and no job is lost or made twice.
# It registers the "Northstar Gateway" task and uses port 1240, so it runs only on GitHub's throwaway machine.
param([string]$Exe = $env:NORTHSTAR_TEST_DOOR, [string]$StandIn = $env:NORTHSTAR_TEST_STANDIN)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { 'SKIP: registers the Northstar Gateway task, so it runs only on GitHub'; exit 3 }
. (Join-Path $PSScriptRoot 'stand_ins.ps1')
$script:bad = 0; $script:n = 0
function Say($ok, $what, $got = '') { if ($ok) { "  ok   $what" } else { "  FAIL $what   $got"; $script:bad++ } }
$repo = Split-Path -Parent $PSScriptRoot; $dir = 'C:\ns-engines'; $root = "$dir\Engine"; $u8 = New-Object Text.UTF8Encoding $false; $b = 'http://127.0.0.1:1240'
New-Item -ItemType Directory -Force $dir, "$dir\Chats\.trash", "$dir\Studio\.trash", "$dir\other" | Out-Null; Copy-Item (Join-Path $repo 'desktop') $root -Recurse; Copy-Item $Exe "$root\northstar.exe"
Get-ChildItem "$root\config" -Filter *.json | Remove-Item
function Put($f, $t) { [IO.File]::WriteAllText($f, $t, $u8) }
Put-StandIns $root $StandIn
Put "$root\config\paths.json" (@{ code = "$dir\Code"; studio = "$dir\Studio"; chats = "$dir\Chats" } | ConvertTo-Json)
Put "$dir\Chats\c_made0001.json" '{"id":"c_made0001","title":"One","updated":5,"messages":[{"id":"a","role":"user","text":"hello"}]}'
$a = New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File $root\gateway.ps1"
Register-ScheduledTask -TaskName 'Northstar Gateway' -Action $a -Principal (New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType S4U -RunLevel Highest) | Out-Null
function Room([string[]]$x) { $ErrorActionPreference = 'Continue'; $o = (& powershell -NoProfile -ExecutionPolicy Bypass -File "$repo\scripts\engine-room.ps1" @x -Root $root 2>&1 | Out-String).Trim() -replace '\s+', ' '; Write-Host "       $($x -join ' '): $o"; return $o }
function Get-It($p) { $w = New-Object Net.WebClient; $w.Encoding = $u8; try { return $w.DownloadString("$b$p") } catch { return "error: $_" } finally { $w.Dispose() } }
function Post-It($p, $t, $h = @{}) { $w = New-Object Net.WebClient; $w.Encoding = $u8; $w.Headers['Origin'] = $b; $w.Headers['Content-Type'] = 'application/json'; foreach ($k in $h.Keys) { $w.Headers[$k] = $h[$k] }; try { return $w.UploadString("$b$p", $t) } catch { return "error: $_" } finally { $w.Dispose() } }
function State { try { return Get-It '/api/v1/engines' | ConvertFrom-Json } catch { return $null } }
function Until([scriptblock]$ok, [int]$sec = 40) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.Elapsed.TotalSeconds -lt $sec) { if (& $ok) { return $true }; Start-Sleep -Milliseconds 200 }; return $false }
# Every engine of ours that runs, whoever started it. The gateway and the front door are not in these folders.
function Ours { @(Get-Process | Where-Object { $p = $_.Path; $p -and @('llama.cpp', 'sd', 'audio', 'tools' | Where-Object { $p.StartsWith("$root\$_\", 'OrdinalIgnoreCase') }).Count }) }
function Ask-Picture($say) { $script:n++; $id = "j_picture{0:d4}" -f $script:n; $r = Post-It '/sdcpp/v1/img_gen' ('{"prompt":"' + $say + '","width":64,"height":48,"seed":' + $script:n + ',"batch_count":1,"sample_params":{"sample_steps":4}}') @{ 'X-Northstar-Ask' = $id; 'X-Northstar-Meta' = '{"profile":"fast","mode":"create"}' }; if ($r -notmatch $id) { throw "the picture was refused: $r" }; return $id }
function In-Gallery($id) { @(([regex]"`"id`":`"$id-0`"").Matches((Get-It '/gw/gallery'))).Count }
function Finished($id) { try { return (Get-It "/sdcpp/v1/jobs/$id" | ConvertFrom-Json).status -eq 'completed' } catch { return $false } }
function Voice-Gone($when) { $v = { @(Get-StandIns "$dir\") -match 'voice_server' }; Say (Until { -not (& $v).Count } 10) "the voice engine is gone $when" ((& $v) -join '; ') }
function Make-Sure($name) {
    $st = Get-It '/gw/status'; $s = try { $st | ConvertFrom-Json } catch { $null }
    Say ($s -and -not $s.queue -and $s.engine -eq 'off') "$name today's gateway answers" "$((Get-StandIns '') -join '; ') $st"
    Say (Until { -not (Ours).Count } 10) "$name no engine of ours is left" ((Ours).Path -join ', ')
    Say (-not $other.HasExited) "$name somebody else's llama-server still runs"
    Say ((Get-It '/gw/chats') -match 'c_made0001') "$name the chats are there"
}
Copy-Item $StandIn "$dir\other\llama-server.exe"; $other = Start-Process "$dir\other\llama-server.exe" -ArgumentList '-m', 'x', '--port', '18099' -WindowStyle Hidden -PassThru
try {
    Say (-not (Get-StandIns 'voice_server').Count) 'no test before this one left a voice engine behind' ((Get-StandIns 'voice_server') -join '; ')
    $o = Room new; Say ($o -match 'The front door is in use') 'the front door runs' $o
    $o = Room engines-new; Say ($o -match 'your data has to be in the store first') 'the engines need the store' $o
    $o = Room data-new; Say ($o -match 'Your data is in the store') 'the data moves' $o
    Put "$root\config\northstar.json" '{"llmEngine":"magnitude","magnitude":{"chat":"x"}}'   # from the time of the other engine: nobody has to change it first

    # ---- over, while an engine of the old way is loaded ----
    Set-StandIns $root @{ load_ms = 300; job_ms = 300 }
    $r = Post-It '/gw/use' '{"engine":"llm","profile":""}'; $was = Until { try { (Get-It '/gw/status' | ConvertFrom-Json).ready } catch { $false } } 90
    Say ($was -and (Ours).Count) 'mode.ps1 has the Chat model loaded' $r; $pids = @((Ours).Id)
    $o = Room engines-new; Say ($o -match 'The front door runs the AI engines') 'the switch' $o
    Say (-not @(Ours | Where-Object { $_.Id -in $pids }).Count) 'the old engine was ended first, so there are never two'; Say (-not $other.HasExited) 'and somebody else''s was left alone'
    $o = Room status; Say ($o -match 'the AI engines: the front door runs them') 'status says so' $o
    $s = Get-It '/gw/status' | ConvertFrom-Json; Say ($s.queue -and $s.engine -eq 'off' -and $s.installed.fast -ne $false) 'the page hears of the waiting list'
    $id = Ask-Picture 'the first'; Say ((Until { Finished $id }) -and (In-Gallery $id) -eq 1 -and @(Get-ChildItem "$dir\Studio\20*" -Recurse -Filter *.png).Count -eq 1) 'a picture is made and kept' (Get-It "/sdcpp/v1/jobs/$id")
    $r = Post-It '/gw/voice/tts' '{"text":"Hello"}'; $sp = ($r | ConvertFrom-Json).task; Say (Until { (Get-It "/gw/task/$sp") -match '"status":"done"' }) 'speech' (Get-It "/gw/task/$sp")
    $r = Post-It '/gw/llm/start?id=s_testtest01' '{"stream":true,"messages":[{"role":"user","content":"hi"}]}' @{ 'X-Northstar-Chat' = 'c_made0001' }; Say (Until { (Get-It '/gw/llm/stream/s_testtest01?from=0&c=p1') -match 'finish_reason|DONE' }) 'an answer in Chat, after its model was loaded by itself' "$r $(Get-It '/gw/llm/stream/s_testtest01?from=0&c=p1')"
    # The new Chat: on without a restart, an answer, and today's Chat has it after the way back.
    $o = Room chat-new; Say ($o -match 'part of the new look') 'the new Chat needs the new look' $o; [void](Room frame-new)
    $o = Room chat-new; Say ($o -match 'The new Chat is on' -and (Get-It '/') -match 'data-chat="new"') 'chat-new' $o
    $o = Room status; Say ($o -match 'Chat: the new one') 'status says so' $o
    $r = Post-It '/api/v1/chat/send' '{"chat":"c_made0009","ask":"a_made00000001","text":"hello there"}'; Say (Until { (Get-It '/gw/chats/c_made0009') -match 'word4' }) 'an answer that no page waits for' "$r $(Get-It '/gw/chats/c_made0009')"
    $o = Room frame-old; Say ($o -match 'back for every device' -and (Get-It '/api/v1/chat/list') -match '^error' -and (Get-It '/') -notmatch 'data-chat') 'the way back of the new look takes the new Chat with it' $o
    [void](Room frame-new); [void](Room chat-new); $o = Room chat-old; Say ($o -match 'Chat is back' -and (Get-It '/gw/chats/c_made0009') -match 'word4' -and (Get-It '/') -notmatch 'data-chat') 'chat-old: today''s Chat, with what was said' $o
    [void](Room chat-new)
    Voice-Gone 'after that'
    $set = [IO.File]::ReadAllText("$root\config\northstar.json"); Say ((Get-It '/gw/status' | ConvertFrom-Json).note -match 'no longer part of Northstar.*Made up' -and $set -notmatch 'llmEngine') 'an old engine setting has moved to llama.cpp by itself, and the page says so' $set
    Say ((Post-It '/gw/models/note' '{}') -match '"ok":true' -and -not (Get-It '/gw/status' | ConvertFrom-Json).note) 'until its OK'

    # ---- the switch file says "new", but it can't run them at this start: Chat and pictures still work, and nobody has to switch back ----
    $broken = [ordered]@{
        'the engines can''t start' = @{ go = { Move-Item "$root\secrets\model-key.txt" "$dir\other\model-key.txt"; New-Item -ItemType Directory "$root\secrets\model-key.txt" | Out-Null }; back = { Remove-Item "$root\secrets\model-key.txt"; Move-Item "$dir\other\model-key.txt" "$root\secrets\model-key.txt" } }
        'the store can''t be used' = @{ go = { Move-Item "$dir\Data" "$dir\other\Data" }; back = { Remove-Item "$dir\Data" -Recurse -Force -ErrorAction SilentlyContinue; Move-Item "$dir\other\Data" "$dir\Data" } }
    }
    function Start-Again([scriptblock]$between) {
        Stop-ScheduledTask 'Northstar Gateway'; [void](Until { -not (Get-Process northstar -ErrorAction SilentlyContinue) }); Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -like "*$root\gateway.ps1*" } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
        . $between; Start-ScheduledTask 'Northstar Gateway'; [void](Until { (Get-It '/gw/whoami') -notmatch '^error' } 90)
    }
    foreach ($name in $broken.Keys) {
        "`n$name"; Start-Again $broken[$name].go
        Say (-not (State) -and (Get-Process northstar -ErrorAction SilentlyContinue)) "${name}: the front door is there and runs none"
        foreach ($e in @('llm', ''), @('image', 'fast')) {
            $r = Post-It '/gw/use' ('{"engine":"' + $e[0] + '","profile":"' + $e[1] + '","force":true}'); $ok = Until { try { $s = Get-It '/gw/status' | ConvertFrom-Json; $s.ready -and $s.engine -eq $e[0] } catch { $false } } 90
            Say $ok "${name}: $($e[0]) works all the same" "$r $(Get-It '/gw/status')"
        }
        Start-Again $broken[$name].back; Say ([bool](State)) "${name}: mended, and the next start is the new way again" (Get-Content "$root\logs\front-door.log" -Tail 5 | Out-String)
        Voice-Gone "($name)"
    }

    # ---- the way back from every state ----
    $states = [ordered]@{
        'nothing loaded' = { [void](Post-It '/gw/unload' '{"force":true}'); [void](Until { (State).stage -eq 'off' }) }
        'loading'        = { Set-StandIns $root @{ load_ms = 60000 }; [void](Post-It '/gw/use' '{"engine":"llm"}'); [void](Until { (State).stage -eq 'loading' -and (Ours).Count }) }
        'ready'          = { [void](Post-It '/gw/use' '{"engine":"image","profile":"fast"}'); [void](Until { (State).stage -eq 'ready' }) }
        'a load that failed' = { Set-StandIns $root @{ refuse = 'CUDA error: out of memory' }; [void](Post-It '/gw/use' '{"engine":"llm"}'); [void](Until { (State).trouble }) }
        'a job runs, another waits' = { Set-StandIns $root @{ job_ms = 60000 }; $script:job = Ask-Picture 'cut off'; $script:job2 = Ask-Picture 'behind it'; [void](Until { (State).working }) }
        'an answer is being written' = { Set-StandIns $root @{ words = 600; word_ms = 100 }; [void](Post-It '/gw/llm/start?id=s_testtest02' '{"stream":true,"messages":[{"role":"user","content":"hi"}]}'); [void](Until { (State).answering -gt 0 }) }
        'the program crashed' = { Set-StandIns $root @{ job_ms = 60000 }; $script:job = Ask-Picture 'cut off by a crash'; [void](Until { (State).working }); Get-Process northstar | Stop-Process -Force; [void](Until { (Get-It '/gw/whoami') -notmatch '^error' }) }
        'the program is gone' = { [void](Post-It '/gw/use' '{"engine":"image","profile":"fast"}'); [void](Until { (State).stage -eq 'ready' }); Move-Item "$root\northstar.exe" "$dir\other\northstar.away" }
        'the old cost list is locked' = { New-Item -ItemType Directory -Force "$root\energy" | Out-Null; Put "$root\energy\ledger.json" '{"v":1,"items":{},"days":{"2026-12-01":{"wh":7,"idle":0,"jobs":7,"image":7}}}'; $script:held = [IO.File]::Open("$root\energy\ledger.json", 'Open', 'Read', 'None') }
    }
    foreach ($name in $states.Keys) {
        "`n$name"; $script:job = ''; $script:job2 = ''; $script:held = $null
        if (-not (State)) { $o = Room engines-new; Say ($o -match 'The front door runs the AI engines') "$name (forward again)" $o }
        . $states[$name]
        if ($name -in 'loading', 'a job runs, another waits', 'an answer is being written') { $o = Room engines-old; Say ($o -match 'working on something' -and (State)) 'refused while something is being made' $o; $o = Room engines-old, -Force } else { $o = Room engines-old }
        Say ($o -match 'mode.ps1 runs the AI engines again') 'the way back' $o
        Make-Sure $name
        if ($script:held) { $script:held.Dispose(); Start-Sleep -Seconds 65; Say ([IO.File]::ReadAllText("$root\energy\ledger.json") -match '"image":7[,}.]') 'and the cost list still has what it had' ([IO.File]::ReadAllText("$root\energy\ledger.json")) }
        if ($name -eq 'the program is gone') { Move-Item "$dir\other\northstar.away" "$root\northstar.exe"; $o = Room new; Say ($o -match 'The front door is in use') 'and with the program back, the front door too' $o }
        Set-StandIns $root @{ load_ms = 200; job_ms = 300 }
        if ($script:job) {
            if ($name -like 'a job*') { Say ($o -match '2 jobs wait in the store') 'it says what waits' $o }
            $o = Room engines-new; foreach ($j in $script:job, $script:job2) { if ($j) { Say ((Until { Finished $j }) -and (In-Gallery $j) -eq 1) "$j is made once, after all" (Get-It "/sdcpp/v1/jobs/$j") } }
        }
    }

    # ---- both ways back at once, with something loaded, and a switch file that can't be read ----
    if (-not (State)) { [void](Room engines-new) }
    [void](Post-It '/gw/use' '{"engine":"image","profile":"fast"}'); [void](Until { (State).stage -eq 'ready' })
    $o = Room data-old; Say ($o -match 'The old gateway answers for your data again') 'the data goes back, and the engines with it' $o; Make-Sure 'data-old'
    Say ((Get-It '/') -notmatch 'data-chat' -and [IO.File]::ReadAllText("$root\config\engine-room.json") -match '"chat":\s*"old"') 'and the new Chat too'
    [void](Room data-new); [void](Room engines-new); [void](Post-It '/gw/use' '{"engine":"image","profile":"fast"}'); [void](Until { (State).stage -eq 'ready' })
    $o = Room old; Say ($o -match 'gateway alone, [\d.]+ seconds') 'the gateway alone' $o; Make-Sure 'old'
    Say ([IO.File]::ReadAllText("$root\config\engine-room.json") -notmatch '"(door|engines|frame|chat)":\s*"new"') 'nothing is left on new' ([IO.File]::ReadAllText("$root\config\engine-room.json"))
    [void](Room new); [void](Room data-new); [void](Room engines-new); [void](Post-It '/gw/use' '{"engine":"image","profile":"fast"}'); [void](Until { (State).stage -eq 'ready' })
    Put "$root\config\engine-room.json" '{ "door": "ne'; Stop-ScheduledTask 'Northstar Gateway'; [void](Until { -not (Get-Process northstar -ErrorAction SilentlyContinue) }); Start-ScheduledTask 'Northstar Gateway'
    [void](Until { (Get-It '/gw/whoami') -notmatch '^error' } 60); Make-Sure 'a broken switch file'
} finally {
    if ($bad) { foreach ($l in 'front-door.log', 'gateway.log') { "--- $l"; Get-Content "$root\logs\$l" -Tail 60 -ErrorAction SilentlyContinue } }
    Stop-ScheduledTask 'Northstar Gateway' -ErrorAction SilentlyContinue; Unregister-ScheduledTask 'Northstar Gateway' -Confirm:$false
    if (-not $other.HasExited) { $other.Kill() }
}
if ($bad) { "$bad failed"; exit 1 }
'all passed'
