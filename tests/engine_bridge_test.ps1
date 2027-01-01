# The gateway's side of the engine room (desktop\gw\engineroom.ps1) against the real northstar.exe with made-up engines: loading,
# holding the graphics card for Clip and 3D models, Voice Control, speech, and the Code agent's Studio jobs.
#   powershell -File tests\engine_bridge_test.ps1 -Exe <northstar.exe> -StandIn <stand_in.exe>     nothing live is touched
param([string]$Exe = $env:NORTHSTAR_TEST_DOOR, [string]$StandIn = $env:NORTHSTAR_TEST_STANDIN)
$ErrorActionPreference = 'Stop'
if (-not $Exe -or -not $StandIn) { 'SKIP: needs a built northstar.exe and stand_in.exe'; exit 3 }
. (Join-Path $PSScriptRoot 'stand_ins.ps1')
Add-Type -AssemblyName System.Net.Http, System.Web.Extensions
$Json = New-Object Web.Script.Serialization.JavaScriptSerializer; $Json.MaxJsonLength = [int]::MaxValue
$Utf8 = New-Object Text.UTF8Encoding $false; $repo = Split-Path -Parent $PSScriptRoot
$dir = Join-Path $env:TEMP "ns-bridge-$([guid]::NewGuid().ToString('N').Substring(0, 8))"; $Root = "$dir\Engine"
New-Item -ItemType Directory -Force "$Root\web", "$dir\Copy\Chats", "$dir\Copy\Studio", "$dir\Studio\.trash" | Out-Null; [IO.File]::WriteAllText("$Root\web\index.html", '<html></html>')
Put-StandIns $Root $StandIn
[IO.File]::WriteAllText("$Root\config\paths.json", (@{ code = "$dir\Code"; studio = "$dir\Studio"; chats = "$dir\Chats" } | ConvertTo-Json), $Utf8)
# What gateway.ps1 has by the time it loads gw\engineroom.ps1.
function JsonBody($obj) { return (New-Object System.Net.Http.StringContent($Json.Serialize($obj), $Utf8, 'application/json')) }
function Log($t) { "  log: $t" | Out-Host }
$Quick = New-Object System.Net.Http.HttpClient; $Quick.Timeout = [TimeSpan]::FromSeconds(2)
$Tasks = @{}; $EnergySync = @{ on = $true }; $SpeechStart = @{ error = $null }; $ReadyCache = @{}; $Code = 'http://127.0.0.1:1'
function Get-LlmCfg($r) { $r }; function Get-LlmSig($c) { "sig-$c" }; function Ping($u) { 0 }; function Code-Of($t) { if ($t.Status -eq 'RanToCompletion') { [int]$t.Result.StatusCode } else { 0 } }; function Get-OwnProcess($n) { @() }
function AgentJob-Fail($j, $m) { $j.stage = 'returning'; $j.error = $m }; function AgentJob-Done($j, $rels) { $j.files = $rels; $j.stage = 'returning' }
$script:bad = 0
function T($n, $c, $got = '') { if ($c) { "  ok   $n" } else { "  FAIL $n   $got"; $script:bad++ } }
function Until([scriptblock]$ok, [int]$sec = 20) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.Elapsed.TotalSeconds -lt $sec) { if (& $ok) { return $true }; Start-Sleep -Milliseconds 150 }; return $false }
$p = $null
try {
    $p = Start-Process $Exe -ArgumentList 'serve', '--root', "`"$Root`"", '--port', '0', '--beside', '1', '--engines', 'new', '--data', "`"$dir\Copy`"" -RedirectStandardOutput "$dir\out.txt" -WindowStyle Hidden -PassThru
    $log = "$Root\logs\front-door.log"
    T 'the program runs its engines' (Until { (Test-Path $log) -and (Get-Content $log -Raw) -match 'address is on port (\d+)' }) "$(Get-Content $log -ErrorAction SilentlyContinue)"
    [void]((Get-Content $log -Raw) -match 'address is on port (\d+)'); $inside = $Matches[1]
    $k = [IO.File]::ReadAllText("$Root\secrets\door-key.txt")
    $EngineRoom = "http://127.0.0.1:$inside/" + ([BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($Utf8.GetBytes("inside $k"))).Replace('-', '').ToLower())
    . "$repo\desktop\gw\engineroom.ps1"
    T 'nothing is loaded at first' ((Engine-Running).llm -eq $false -and -not (Engine-Ready 'llm'))
    T 'Clip gets no graphics card without its model' (-not (Inside-Hold 'clip' 'llm'))
    Start-Switch 'llm' $null; [void](Until { Tick-Switch; $script:Switch.stage -in 'done', 'error' }); T 'a switch to Chat' ($script:Switch.stage -eq 'done') "$($script:Switch.stage) $($script:Switch.error)"
    $InsideCache.at = [DateTime]::MinValue
    T 'and it is ready' ((Engine-Ready 'llm') -and (Engine-Running).llm -and (Get-LlmState).sig -eq 'sig-chat')
    T 'Clip holds the graphics card' (Inside-Hold 'clip' 'llm')
    $Tasks['a'] = @{ kind = 'clip'; status = 'running' }; Tick-Holds; Start-Sleep -Milliseconds 300; $InsideCache.at = [DateTime]::MinValue
    T 'as long as it works' (@((Inside-State)['holds']) -contains 'clip')
    $Tasks.Clear(); $HoldsAt.next = [DateTime]::MinValue; Tick-Holds; Start-Sleep -Milliseconds 300; $InsideCache.at = [DateTime]::MinValue
    T 'and no longer' (@((Inside-State)['holds']).Count -eq 0)
    $Tasks['d'] = @{ kind = 'model'; status = 'running' }; $HoldsAt.next = [DateTime]::MinValue; Tick-Holds
    T 'the computer stays awake for a download' (Until { "$(powercfg /requests)" -match 'northstar' } 5) "$(powercfg /requests)"
    $Tasks.Clear(); $HoldsAt.next = [DateTime]::MinValue; Tick-Holds; T 'and may sleep after it' (Until { "$(powercfg /requests)" -notmatch 'northstar' } 5)
    $r = $Quick.PostAsync("$Llm/v1/chat/completions", (JsonBody @{ stream = $false })).Result; T 'Voice Control reaches the model' ([int]$r.StatusCode -eq 200) ([int]$r.StatusCode)
    Start-Speech; T 'the speech server starts beside it' (Until { (Speech-State) -eq 'ready' }) (Speech-State); T 'and is ready' (Engine-Ready 'speech')
    foreach ($j in @{ mode = 'image'; image = @{ body = @{ prompt = 'x'; width = 64; height = 48; batch_count = 2; sample_params = @{ sample_steps = 4 } }; meta = @{ mode = 'create'; model = 'FAST' } }; profile = 'fast' }, @{ mode = 'voice'; prompt = 'hi'; opts = @{} }, @{ mode = 'music'; prompt = 'calm'; opts = @{} }) {
        $j.job = $null; $j.stage = 'running'; $j.nextPoll = [DateTime]::MinValue; $j.files = @()
        [void](Until { AgentJob-Inside $j; $j.nextPoll = [DateTime]::MinValue; $j.stage -ne 'running' } 40)
        T "the agent's $($j.mode)" ($j.stage -eq 'returning' -and -not $j.error -and @($j.files).Count -eq $(if ($j.mode -eq 'image') { 2 } else { 1 })) "$($j.stage) $(@($j.files).Count) files $($j.error)"
    }
    T 'a 3D model gets the graphics card empty' (Until { (Inside-Hold 'mesh' $null) -and (Inside-Free 'mesh' $false) })
    Start-Switch 'image' 'gone'; [void](Until { Tick-Switch; $script:Switch.next = [DateTime]::MinValue; $script:Switch.stage -in 'done', 'error' } 8); T 'a model that is not there is an error with a reason' ($script:Switch.stage -eq 'error' -and $script:Switch.error) $script:Switch.stage
    $w = [Net.WebRequest]::Create("$EngineRoom/state".Replace($EngineRoom.Split('/')[3], '0' * 64)); $code = try { $w.GetResponse().Dispose(); 200 } catch { [int]$_.Exception.InnerException.Response.StatusCode }
    T 'nobody else gets in without the word' ($code -in 401, 403, 404) $code
    $HoldsAt.next = [DateTime]::MinValue; Tick-Holds; T 'and gives it back' (Until { $InsideCache.at = [DateTime]::MinValue; @((Inside-State)['holds']).Count -eq 0 })
    # The agent's picture asked for twice, because no answer came the first time: one job.
    $j = @{ mode = 'image'; image = @{ body = @{ prompt = 'only one of these'; width = 64; height = 48; batch_count = 1; sample_params = @{ sample_steps = 4 } }; meta = @{ mode = 'create' } }; profile = 'fast'; job = $null; stage = 'running'; nextPoll = [DateTime]::MinValue; files = @() }
    AgentJob-Inside $j; $first = $j.job; $j.job = $null; $j.nextPoll = [DateTime]::MinValue; AgentJob-Inside $j
    T 'an ask without an answer is not a second job' ($first -and $j.job -eq $first) "$first $($j.job)"
    [void](Until { AgentJob-Inside $j; $j.nextPoll = [DateTime]::MinValue; $j.stage -ne 'running' } 40); T 'and is made' (@($j.files).Count -eq 1) $j.error
    # Code's model after it. A model that can't load is tried once, and the agent hears why.
    $starts = { @(Get-Content "$Root\llama.cpp\stand-in.log" -ErrorAction SilentlyContinue | Where-Object { $_ -match 'starts' }).Count }
    Set-StandIns $Root @{ refuse = 'CUDA error: out of memory' }; $n = & $starts
    Start-Switch 'code' $null; [void](Until { Tick-Switch; $script:Switch.stage -in 'done', 'error' }); T 'a model that can''t load is an error with its reason' ($script:Switch.stage -eq 'error' -and $script:Switch.error -match 'memory') "$($script:Switch.stage) $($script:Switch.error)"
    1..8 | ForEach-Object { Tick-Switch; Start-Sleep -Milliseconds 250 }; T 'after one try' ((& $starts) - $n -eq 1) ((& $starts) - $n)
    # The agent's job is stopped while Code's model waits to come back: nobody asks for it any more. (A load that has begun goes on: nothing is lost by it.)
    Set-StandIns $Root @{ load_ms = 60000 }; $wish = { $InsideCache.at = [DateTime]::MinValue; $w = (Inside-State)['wish']; if ($w) { [string]$w['engine'] } else { '' } }
    Start-Switch 'code' $null; Tick-Switch; $was = & $wish; Stop-Switch
    T 'what nobody waits for any more is not asked for' ($was -eq 'code' -and (Until { (& $wish) -eq '' } 5)) "$was, then $(& $wish)"
    # The power button while Code's model loads: it stays off, however often the gateway looks.
    Set-StandIns $Root @{ load_ms = 60000 }; Start-Switch 'code' $null; Tick-Switch; [void](Until { $InsideCache.at = [DateTime]::MinValue; (Inside-State)['stage'] -eq 'loading' })
    [void](Inside-Ask 'POST' '/free' @{ force = $true }); $n = & $starts; [void](Until { Tick-Switch; $script:Switch.stage -in 'done', 'error' } 10); $InsideCache.at = [DateTime]::MinValue
    T 'a card that was freed stays free' ($script:Switch.stage -eq 'error' -and (Inside-State)['stage'] -eq 'off' -and (& $starts) -eq $n) "$($script:Switch.stage) $((Inside-State)['stage'])"
    # A picture that Code's agent asked for just before: it waits for a press too, here and in the line.
    $fn = [Management.Automation.Language.Parser]::ParseFile("$repo\desktop\gw\agentjob.ps1", [ref]$null, [ref]$null).Find({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq 'Tick-AgentJob' }, $true)
    . ([scriptblock]::Create($fn.Extent.Text)); function Status { @{ busy = 0; answering = 0 } }; function AgentJob-Stage($j, $s) { $j.stage = $s }
    $AgentJobs = @(@{ stage = 'waiting'; idle = $true; nextPoll = [DateTime]::MinValue; wait = '' }); Tick-AgentJob
    T 'the agent''s job waits as well' ($AgentJobs[0].stage -eq 'waiting' -and $AgentJobs[0].wait -match 'freed on purpose') "$($AgentJobs[0].stage) $($AgentJobs[0].wait)"
    $j.job = $null; $j.ask_id = $null; $j.stage = 'running'; $j.nextPoll = [DateTime]::MinValue; AgentJob-Inside $j; Start-Sleep -Milliseconds 1500; $InsideCache.at = [DateTime]::MinValue
    T 'and starts nothing in the line' ($j.job -and (Inside-State)['stopped'] -and (Inside-State)['stage'] -eq 'off' -and (& $starts) -eq $n) "$($j.job) $((Inside-State)['stage']) $((Inside-State)['stopped'])"
    Set-StandIns $Root @{ load_ms = 200 }
    # OpenCode takes the call and says nothing: looking at it again must not hold up the gateway.
    $deaf = New-Object Net.Sockets.TcpListener([Net.IPAddress]::Loopback, 0); $deaf.Start(); $Code = "http://127.0.0.1:$($deaf.LocalEndpoint.Port)"; $ReadyCache.Clear(); [void](Engine-Ready 'ws')
    $t = [Diagnostics.Stopwatch]::StartNew(); 1..6 | ForEach-Object { [void](Engine-Ready 'ws'); Start-Sleep -Milliseconds 500 }; $deaf.Stop(); $Code = 'http://127.0.0.1:1'
    T 'a workspace that hangs holds nothing up' ($t.Elapsed.TotalMilliseconds -lt 4000) "$([int]$t.Elapsed.TotalMilliseconds) ms"
    # A crash: no engine is left behind.
    Start-Switch 'llm' $null; [void](Until { Tick-Switch; $script:Switch.stage -in 'done', 'error' })
    $mine = { @(Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith($Root) }) }
    T 'an engine runs' ((& $mine).Count -gt 0)
    Stop-Process -Id $p.Id -Force; T 'and ends with the program, however that ends' (Until { -not (& $mine).Count -and -not (Get-StandIns $dir).Count } 10) ((Get-StandIns $dir) -join '; ')
    # And when it ends in the very moment in which it starts one. An engine that was started but not let go yet would stay for good.
    $left = @()
    foreach ($n in 1..8) {
        Remove-Item $log; $p = Start-Process $Exe -ArgumentList 'serve', '--root', "`"$Root`"", '--port', '0', '--beside', '1', '--engines', 'new', '--data', "`"$dir\Copy`"" -RedirectStandardOutput "$dir\out.txt" -WindowStyle Hidden -PassThru
        if (-not (Until { (Test-Path $log) -and (Get-Content $log -Raw) -match 'address is on port (\d+)' })) { $left += 'it did not start'; break }
        [void]((Get-Content $log -Raw) -match 'address is on port (\d+)'); $EngineRoom = $EngineRoom -replace ':\d+/', ":$($Matches[1])/"; $InsideCache.at = [DateTime]::MinValue
        $script:Switch = $null; Start-Switch 'voice' $null; $t = [Diagnostics.Stopwatch]::StartNew()
        while (-not [Diagnostics.Process]::GetProcessesByName('python').Count -and $t.ElapsedMilliseconds -lt 10000) { if ($t.ElapsedMilliseconds % 200 -lt 5) { Tick-Switch } }
        $p.Kill(); $p.WaitForExit(); Start-Sleep -Milliseconds 300; $left += @(Get-StandIns $dir)
        Get-CimInstance Win32_Process -Filter "Name='python.exe'" | Where-Object { "$($_.ExecutablePath) $($_.CommandLine)" -like "*$dir*" } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
    }
    T 'also when it ends in the very moment it starts one (8 times)' (-not $left.Count) ($left -join '; ')
} finally {
    if ($p -and -not $p.HasExited) { Stop-Process -Id $p.Id -Force }
    if ($bad) { Get-Content "$Root\logs\front-door.log" -Tail 40 -ErrorAction SilentlyContinue }
    Start-Sleep -Milliseconds 500; Remove-Item -LiteralPath $dir -Recurse -Force -ErrorAction SilentlyContinue
}
if ($bad) { "$bad failed"; exit 1 }
'all passed'
