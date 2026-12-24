# Talk's voice choice and Kokoro fallback in the gateway (desktop\gw\talk.ps1), with stand-in voice and speech servers.
# No desktop, no GPU, no models.   powershell -File tests\talk_voice_test.ps1
# Checks: which voice speaks for each state (yours loaded and free, busy with a Studio job, not loaded, failing; a
# Kokoro voice picked; fallback off); a sentence your voice fails on is spoken by Kokoro with the reason; without the
# speech server nothing falls back; config\talk.json "fallback": false keeps a busy Chatterbox waiting its turn.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Net.Http
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
function Log($m) {}
function Free-Port { $l = New-Object Net.Sockets.TcpListener([Net.IPAddress]::Loopback, 0); $l.Start(); $p = $l.LocalEndpoint.Port; $l.Stop(); $p }

# What gateway.ps1 gives the module.
$Root = Join-Path ([IO.Path]::GetTempPath()) "ns-talk-test-$PID"
New-Item -ItemType Directory -Force "$Root\config" | Out-Null
# The gateway's JSON serializer (Windows PowerShell); on PowerShell 7 a stand-in with the same two methods.
try { Add-Type -AssemblyName System.Web.Extensions; $Json = New-Object Web.Script.Serialization.JavaScriptSerializer; $Json.MaxJsonLength = [int]::MaxValue }
catch {
    $Json = New-Object psobject
    $Json | Add-Member ScriptMethod Serialize { param($o) ConvertTo-Json $o -Depth 10 -Compress }
    $Json | Add-Member ScriptMethod DeserializeObject { param($s) ConvertFrom-Json $s -AsHashtable }
}
$Utf8 = New-Object Text.UTF8Encoding($false)
$Page = New-Object Net.Http.HttpClient; $Page.Timeout = [TimeSpan]::FromSeconds(10)
function JsonBody($obj) { New-Object Net.Http.StringContent($Json.Serialize($obj), $Utf8, 'application/json') }
$Tasks = @{}
$Ready = @{ voice = $true; speech = $true }
function Engine-Ready($e) { return [bool]$Ready[$e] }
function Port-Listening($u) { return $false }
$ReadyCache = @{}
# The page's answer, as Send/Send-Json would write it; Park finishes the wait at once (the loop's job in the gateway).
$Out = @{}
function Send($ctx, $code, [byte[]]$bytes, $type) { $Out.code = $code; $Out.body = $Json.DeserializeObject($Utf8.GetString($bytes)) }
function Send-Json($ctx, $code, $obj) { $Out.code = $code; $Out.body = $obj }
function Park($ctx, $task, [scriptblock]$then, $state, [int]$seconds) { $late = -not $task.Wait($seconds * 1000); & $then $ctx $task $state $late }

# Stand-in servers: each answers every request with what the test sets, and records what it was asked.
function Start-Stub {
    $port = Free-Port
    $st = [hashtable]::Synchronized(@{ code = 200; body = '{}'; got = (New-Object Collections.ArrayList) })
    $l = New-Object Net.HttpListener; $l.Prefixes.Add("http://127.0.0.1:$port/"); $l.Start()
    $ps = [powershell]::Create().AddScript({
        param($l, $st)
        while ($l.IsListening) {
            try { $c = $l.GetContext() } catch { break }
            $r = New-Object IO.StreamReader($c.Request.InputStream); [void]$st.got.Add(@($c.Request.Url.AbsolutePath, $r.ReadToEnd()))
            $b = [Text.Encoding]::UTF8.GetBytes([string]$st.body)
            $c.Response.StatusCode = $st.code; $c.Response.ContentType = 'application/json'
            $c.Response.OutputStream.Write($b, 0, $b.Length); $c.Response.Close()
        }
    }).AddArgument($l).AddArgument($st)
    $h = $ps.BeginInvoke()
    return @{ url = "http://127.0.0.1:$port"; st = $st; l = $l; ps = $ps }
}
$gpu = Start-Stub; $cpu = Start-Stub
$Voice = $gpu.url; $Speech = $cpu.url
$gpu.st.body = '{"wav":"R1BV","engine":"chatterbox"}'
$cpu.st.body = '{"wav":"Q1BV","engine":"kokoro","fallback":"from-stub"}'
. (Join-Path $PSScriptRoot '..\desktop\gw\talk.ps1')

# (Not $voice: PowerShell names ignore case, and a caller's $voice hides $Voice, the voice server's address.)
function Say($want) { $Out.Clear(); $gpu.st.got.Clear(); $cpu.st.got.Clear(); Talk-Say $null @{ text = 'Hello there.'; voice = $want } }
function Sent($stub) { if ($stub.st.got.Count) { return $Json.DeserializeObject($stub.st.got[0][1]) } }

try {
    "Choosing the voice (Talk-PickVoice)"
    $p = Talk-PickVoice 'Me' $true $false $true $true;   Check 'your voice, loaded and free: Chatterbox' ($p.engine -eq 'chatterbox' -and $p.voice -eq 'Me')
    $p = Talk-PickVoice 'Me' $true $true $true $true;    Check 'your voice busy with a Studio job: Kokoro, voice-busy' ($p.engine -eq 'kokoro' -and $p.reason -eq 'voice-busy' -and $p.voice -eq '')
    $p = Talk-PickVoice '' $false $false $true $true;    Check 'your voice not loaded: Kokoro, voice-off' ($p.engine -eq 'kokoro' -and $p.reason -eq 'voice-off')
    $p = Talk-PickVoice 'kokoro:bm_george' $true $false $true $true; Check 'a Kokoro voice picked: Kokoro by name, no reason' ($p.engine -eq 'kokoro' -and $p.voice -eq 'bm_george' -and -not $p.reason)
    $p = Talk-PickVoice 'kokoro:bm_george' $true $false $true $false; Check 'a Kokoro voice without the speech server: needs-speech' (-not $p.engine -and $p.error -eq 'needs-speech')
    $p = Talk-PickVoice 'Me' $true $true $false $true;   Check 'fallback off, your voice busy: Chatterbox waits its turn' ($p.engine -eq 'chatterbox')
    $p = Talk-PickVoice 'Me' $false $false $false $true; Check 'fallback off, your voice not loaded: needs-voice-engine' (-not $p.engine -and $p.error -eq 'needs-voice-engine')
    $p = Talk-PickVoice 'Me' $false $false $true $false; Check 'nothing to speak with: needs-voice-engine' (-not $p.engine -and $p.error -eq 'needs-voice-engine')

    "Speaking a sentence (Talk-Say through stand-in servers)"
    Say 'Me'
    Check 'your voice free: Chatterbox speaks, Kokoro is not asked' ($Out.code -eq 200 -and $Out.body['engine'] -eq 'chatterbox' -and (Sent $gpu)['voice'] -eq 'Me' -and $cpu.st.got.Count -eq 0)
    $Tasks['t1'] = @{ kind = 'voice'; status = 'running' }
    Say 'Me'
    Check 'a Studio voice job runs: Kokoro speaks, Chatterbox is not asked' ($Out.code -eq 200 -and $gpu.st.got.Count -eq 0 -and (Sent $cpu)['fallback'] -eq 'voice-busy' -and (Sent $cpu)['voice'] -eq '')
    $Tasks.Clear()
    $gpu.st.code = 500; $gpu.st.body = '{"error":"CUDA out of memory"}'
    Say 'Me'
    Check 'Chatterbox fails: the same sentence is spoken by Kokoro, reason voice-error' ($Out.code -eq 200 -and $gpu.st.got.Count -eq 1 -and (Sent $cpu)['fallback'] -eq 'voice-error' -and (Sent $cpu)['text'] -eq 'Hello there.')
    $Ready.speech = $false
    Say 'Me'
    Check 'Chatterbox fails and no speech server: its own error reaches the page' ($Out.code -eq 500 -and $Out.body['error'] -match 'CUDA')
    $Ready.speech = $true; $gpu.st.code = 200; $gpu.st.body = '{"wav":"R1BV","engine":"chatterbox"}'
    $Ready.voice = $false
    Say ''
    Check 'your voice not loaded: Kokoro speaks, reason voice-off' ($Out.code -eq 200 -and (Sent $cpu)['fallback'] -eq 'voice-off')
    Say 'kokoro:af_bella'
    Check 'a Kokoro voice picked: sent by name, no reason' ((Sent $cpu)['voice'] -eq 'af_bella' -and -not (Sent $cpu)['fallback'])
    Set-Content "$Root\config\talk.json" '{ "fallback": false }'; $TalkCfgCache.at = [DateTime]::MinValue
    Say 'Me'
    Check 'fallback off and your voice not loaded: 409, nothing spoken' ($Out.code -eq 409 -and $Out.body['error'] -eq 'needs-voice-engine' -and $cpu.st.got.Count -eq 0)
    $Ready.voice = $true; $gpu.st.code = 500
    Say 'Me'
    Check 'fallback off and Chatterbox fails: its error, Kokoro not asked' ($Out.code -eq 500 -and $cpu.st.got.Count -eq 0)
    Remove-Item "$Root\config\talk.json"; $TalkCfgCache.at = [DateTime]::MinValue
    $Out.Clear(); Talk-Say $null @{ text = ('x' * 601) }; Check 'a too-long sentence: 400' ($Out.code -eq 400)
    $Out.Clear(); Talk-Say $null @{ text = 'Hi.'; voice = 5 }; Check 'a voice that is not a name: 400' ($Out.code -eq 400)
} finally {
    foreach ($s in $gpu, $cpu) { try { $s.l.Stop(); $s.ps.Dispose() } catch {} }
    Remove-Item $Root -Recurse -Force -ErrorAction SilentlyContinue
}
if ($fails) { "$fails failed"; exit 1 } else { 'all ok' }
