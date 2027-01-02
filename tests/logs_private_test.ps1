# The logs hold no text of yours: no chats, prompts, lyrics or answers, also when something goes wrong. A planted sentence goes the ways
# that used to end in a log; it must be in none, and what helps to find the fault still is.
# No desktop, no engines.   powershell -File tests\logs_private_test.ps1
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Web.Extensions
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
$desk = Join-Path $PSScriptRoot '..\desktop'
function Take($file, [string[]]$names) {
    $e = $null; $ast = [Management.Automation.Language.Parser]::ParseFile((Resolve-Path (Join-Path $desk $file)).ProviderPath, [ref]$null, [ref]$e)
    (@($ast.FindAll({ $args[0] -is [Management.Automation.Language.FunctionDefinitionAst] -and $names -contains $args[0].Name }, $true)) | ForEach-Object { $_.Extent.Text }) -join "`n"
}
$tmp = Join-Path $env:TEMP "ns-logs-$([guid]::NewGuid().ToString('N').Substring(0, 8))"; $LogDir = "$tmp\logs"; $Root = $tmp
New-Item -ItemType Directory -Force $LogDir, "$tmp\search" | Out-Null
$Utf8 = New-Object Text.UTF8Encoding($false); $Json = New-Object Web.Script.Serialization.JavaScriptSerializer
. ([scriptblock]::Create((Take 'gateway.ps1' 'Log', 'Log-Text')))
. ([scriptblock]::Create((Take 'gw\tasks.ps1' 'Error-Kind', 'Fail-Task', 'Http-Error', 'Fail-Http')))
. ([scriptblock]::Create((Take 'gw\http.ps1' 'Read-Json')))
. ([scriptblock]::Create((Take 'gw\health.ps1' 'Prune-Logs')))
. ([scriptblock]::Create((Take 'gw\llmstream.ps1' 'Chat-Log', 'Handle-Debug')))
function Energy-Close {}; function Notify {}; function Send-Json {}; function Caller { 'local' }
$ChatLogFile = "$LogDir\chat-debug.log"
$P = 'my secret PLANTED sentence'
function Said { $t = ''; foreach ($f in Get-ChildItem $LogDir -File) { $t += [IO.File]::ReadAllText($f.FullName); Remove-Item $f.FullName }; $t }
function New-T { @{ id = 't1'; kind = 'music'; status = 'running'; error = ''; finished = $null; agent = $null } }
function Answer($code, $body) { New-Object PSObject -Property @{ StatusCode = $code; Content = (New-Object PSObject -Property @{ b = $body } | Add-Member ScriptMethod ReadAsStringAsync { New-Object PSObject -Property @{ Result = $this.b } } -PassThru) } }
try {
    # A chat file that was cut off: .NET's own error holds the whole of it.
    $raw = ''; try { [void]$Json.DeserializeObject("{""id"":""c_1"",""messages"":[{""text"":""$P""}") } catch { $raw = "$_"; Log "bad chat file c_1.json: $_" }
    $t = Said; Check 'Windows itself repeats the text (else this test proves nothing)' ($raw -match 'PLANTED'); Check 'a damaged chat file: its name and not its words' ($t -match 'c_1\.json' -and $t -notmatch 'PLANTED'); "       $($t.Trim())"
    try { [void]$Json.DeserializeObject("PLANTED") } catch { Log "x: $_" }; Check 'a file that is no JSON at all' ((Said) -notmatch 'PLANTED')
    try { [void][int]$P } catch { Log "x: $_" }; $t = Said; Check 'a text where a number belongs' ($t -match 'x: ' -and $t -notmatch 'PLANTED'); "       $($t.Trim())"
    Log "one`r`ntwo`t$('z' * 2000)"; $t = Said; Check 'one line each, and never a long one' (@($t.Trim() -split "`n").Count -eq 1 -and $t.Length -lt 450)
    Log 'refused POST /gw/rate: unknown host name'; Check 'an ordinary line stays as it is' ((Said) -match 'refused POST /gw/rate: unknown host name')
    # A request that is no JSON.
    function Read-Body { , $Utf8.GetBytes("{""prompt"":""$P""") }
    $why = ''; try { [void](Read-Json $null) } catch { $why = "$_"; Log "error on POST /gw/x: $_" }
    Check 'a broken request: the answer and the log say only that' ($why -eq 'The request was not valid JSON.' -and (Said) -notmatch 'PLANTED')
    # An engine that repeats what it was asked for.
    $T1 = New-T; Fail-Http $T1 (Answer 422 "{""detail"":[{""msg"":""field required"",""input"":{""lyrics"":""$P""}}]}"); $t = Said
    Check 'an engine''s answer: the page has it, the log has the number' ($T1.error -match 'PLANTED' -and $t -match 'music' -and $t -match 'HTTP 422' -and $t -notmatch 'PLANTED'); "       $($t.Trim())"
    $T1 = New-T; $r = "Traceback: prompt=$P`ntorch.OutOfMemoryError: CUDA out of memory"; Fail-Task $T1 "music generation failed: $r" "music generation failed: $(Error-Kind $r)"; $t = Said
    Check 'a song that failed: the kind of error' ($t -match 'out of memory' -and $t -notmatch 'PLANTED' -and $T1.error -match 'PLANTED')
    $T1 = New-T; Fail-Task $T1 'The import took too long.'; Check 'Northstar''s own sentences are logged whole' ((Said) -match 'The import took too long\.')
    # The page's own lines.
    $ctx = @{ Request = @{ ContentLength64 = 10 } }; function Read-Json { @{ lines = @('opened 812 ms view=chat touch=False', "error (7): $P") } }; Handle-Debug $ctx; $t = Said
    Check 'the page''s lines: how long it took stays, a repeated text goes' ($t -match 'page opened 812 ms view=chat' -and $t -notmatch 'PLANTED')
    # Logs of single jobs go after a week.
    foreach ($f in 'clip-old.log', 'cad-old.log', 'mesh-old.log', 'music-server.log', 'clip-setup.log', 'gateway.log', 'llama-server.log') { Set-Content "$LogDir\$f" 'x'; (Get-Item "$LogDir\$f").LastWriteTime = (Get-Date).AddDays(-8) }; Set-Content "$LogDir\clip-new.log" 'x'
    Prune-Logs; Check 'a job''s log goes after a week, the others stay' ((@(Get-ChildItem $LogDir -Name) | Sort-Object) -join ' ' -eq 'clip-new.log clip-setup.log gateway.log llama-server.log')
    # The chat engine puts the end of an answer it couldn't read, pieces of a prompt or a broken request into its own log, and no switch of its
    # own leaves only those out. A stand-in says such lines through the command line that starts the real one.
    $root = $tmp; $logs = $LogDir; . ([scriptblock]::Create((Take 'mode.ps1' 'Start-Detached', 'Quiet-Llm')))
    [IO.File]::WriteAllText("$tmp\said.txt", (@('0.00.035.064 I srv    load_model: loading model ''C:\models\a.gguf''', '0.00.090.578 W srv    load_model: cache_reuse is not supported by this context, it will be disabled',
        '0.01.000.001 E ggml_backend_cuda_buffer_type_alloc_buffer: failed to allocate CUDA0 buffer of size 99', '0.01.000.002 E srv    load_model: failed to load model, ''C:\models\a.gguf''', "0.01.000.003 E srv         start: couldn't bind HTTP server socket, hostname: 127.0.0.1, port: 8099",
        'D:\a\ggml\src\ggml.c:12: GGML_ASSERT(n > 0) failed', 'error: invalid argument: --nonsense', "12.34.000.001 I slot print_timing: id  0 | task 7 | n_tokens = 12",
        "0.02.000.001 W common_chat_peg_parse: unparsed peg-native output: $P", "$P, the second line", '', "0.02.000.002 E srv    operator(): got exception: {""error"":""$P""}", "0.02.000.003 W slot update_slots: id  0 | task 7 | $P",
        "0.02.000.004 E common_sampler_init: error initializing grammar sampler for grammar:", $P, "0.02.000.005 D srv  params_from_: request: $P", "GGML_ASSERT: $P", "error: $P", '0.03.000.001 I srv  update_slots: all slots are idle') -join "`r`n") + "`r`n")
    Start-Detached (Quiet-Llm "cmd.exe /c `"type `"$tmp\said.txt`" 1>&2`"") "$LogDir\llama-server.log"; $f = "$LogDir\llama-server.log"
    for ($i = 0; $i -lt 50; $i++) { Start-Sleep -Milliseconds 200; try { [IO.File]::Open($f, 'Open', 'ReadWrite', 'None').Dispose(); if ((Get-Item $f).Length) { break } } catch {} }; $t = Said
    Check 'the chat engine''s log: nothing of an answer, a prompt or a request, and free once the engine has ended' ($i -lt 50 -and $t -notmatch 'PLANTED')
    foreach ($w in 'loading model', 'cache_reuse is not supported', 'failed to allocate CUDA0', 'failed to load model', "couldn't bind HTTP", 'GGML_ASSERT\(n > 0\) failed', 'invalid argument: --nonsense', 'print_timing') { Check "... and it still says: $w" ($t -match $w) }
    # An engine that dies while it loads: its last error is in the gateway's log too, where Manage looks for what went wrong.
    . ([scriptblock]::Create((Take 'gw\engines.ps1' 'Tick-Switch', 'Llm-Why'))); . ([scriptblock]::Create((Take 'gw\health.ps1' 'Tail-Lines')))
    function Engine-Ready { $false }; function Model-Names { @{ engine = 'llama' } }; $EngineTimeout = @{ llm = 300 }
    Start-Detached (Quiet-Llm "cmd.exe /c `"(echo 0.00.000.001 I srv  llama_server: initializing ...& echo 0.00.000.002 E srv    load_model: failed to load model, 'a.gguf'& echo 0.00.000.003 I srv    operator: cleaning up) 1>&2`"") $f
    for ($i = 0; $i -lt 50 -and -not ((Test-Path $f) -and (Get-Item $f).Length); $i++) { Start-Sleep -Milliseconds 200 }
    $script:Switch = @{ engine = 'llm'; profile = ''; stage = 'wait'; started = (Get-Date).AddSeconds(-301); error = $null }; Tick-Switch; $t = [IO.File]::ReadAllText("$LogDir\gateway.log"); [void](Said)
    Check 'a chat engine that dies while it loads: why is in the gateway''s log' ($script:Switch.stage -eq 'error' -and $t -match "switch failed: the llm engine did not start in time .*: srv +load_model: failed to load model, 'a\.gguf'"); "       $($t.Trim())"
    # What the engines are started with, and every place that hands an engine's words on.
    $mode = [IO.File]::ReadAllText((Join-Path $desk 'mode.ps1')); Check 'Music is started without its prompts and lyrics in the log' ($mode -match 'LOGURU_LEVEL=WARNING&& set LOGURU_DIAGNOSE=NO&& `"\$AceDir\\\.venv\\Scripts\\python\.exe`" -u -c `"from acestep')
    Check 'the chat engine is started that way' ($mode -match 'Start-Detached \(Quiet-Llm ')
    Check 'Code''s own log takes errors only' ($mode -match "\`$plain\['OPENCODE_LOG_LEVEL'\] = 'ERROR'")
    $bad = @(Select-String -Path (Join-Path $desk 'gw\*.ps1'), (Join-Path $desk 'gateway.ps1') -Pattern 'Fail-Task \$t .*(Http-Error|\$item\[|\$s\[.error|\$d\[.error|\$tail)' | Where-Object { $_.Line -notmatch 'Error-Kind' }); Check 'no place hands an engine''s words to the log' (-not $bad.Count); $bad | ForEach-Object { "       $($_.Filename):$($_.LineNumber)" }
    $bad = @(Select-String -Path (Join-Path $desk 'gw\*.ps1'), (Join-Path $desk 'gateway.ps1') -Pattern '\bLog ".*PathAndQuery'); Check 'no address with what stands behind its question mark' (-not $bad.Count)
} finally { Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue }
"$(if ($fails) { "$fails failed" } else { 'all ok' })"; exit $fails
