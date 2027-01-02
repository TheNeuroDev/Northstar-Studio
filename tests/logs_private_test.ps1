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
    # What the engines are started with, and every place that hands an engine's words on.
    $mode = [IO.File]::ReadAllText((Join-Path $desk 'mode.ps1')); Check 'Music is started without its prompts and lyrics in the log' ($mode -match 'LOGURU_LEVEL=WARNING&& set LOGURU_DIAGNOSE=NO&& `"\$AceDir\\\.venv\\Scripts\\python\.exe`" -u -c `"from acestep')
    Check 'Code''s own log takes errors only' ($mode -match "\`$plain\['OPENCODE_LOG_LEVEL'\] = 'ERROR'")
    $bad = @(Select-String -Path (Join-Path $desk 'gw\*.ps1'), (Join-Path $desk 'gateway.ps1') -Pattern 'Fail-Task \$t .*(Http-Error|\$item\[|\$s\[.error|\$d\[.error|\$tail)' | Where-Object { $_.Line -notmatch 'Error-Kind' }); Check 'no place hands an engine''s words to the log' (-not $bad.Count); $bad | ForEach-Object { "       $($_.Filename):$($_.LineNumber)" }
    $bad = @(Select-String -Path (Join-Path $desk 'gw\*.ps1'), (Join-Path $desk 'gateway.ps1') -Pattern '\bLog ".*PathAndQuery'); Check 'no address with what stands behind its question mark' (-not $bad.Count)
} finally { Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue }
"$(if ($fails) { "$fails failed" } else { 'all ok' })"; exit $fails
