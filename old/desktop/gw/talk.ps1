# Talk mode (page: talk.js): hearing and the voice that answers, with Kokoro on the CPU as the fallback voice.
# Dot-sourced by gateway.ps1 (shares its variables and functions). Map: AGENTS.md "Code map".
#
# Hearing (Parakeet) and the Kokoro voice live in the CPU speech server (audio\speech_server.py, $Speech, port 8003),
# which is not a GPU engine: it starts when Talk opens (mode.ps1 speech) and keeps running whatever the GPU switches
# to. Your cloned voices need Chatterbox-Turbo in the GPU voice server ($Voice). Each sentence goes to Chatterbox
# when the voice asked for is one of yours and Chatterbox is loaded and free; otherwise, and when Chatterbox fails,
# it is spoken by Kokoro (config\talk.json "fallback": false turns that off). The answer says which voice spoke:
# engine 'chatterbox' or 'kokoro', and for Kokoro standing in, fallback = why (voice-off, voice-busy, voice-error).

$SpeechStart = @{ proc = $null; error = $null }
$TalkCfgCache = @{ at = [DateTime]::MinValue; value = $null }

# config\talk.json (example: desktop\config\talk.example.json), re-read at most every 10 s.
function Get-TalkCfg {
    if (((Get-Date) - $TalkCfgCache.at).TotalSeconds -lt 10 -and $TalkCfgCache.value) { return $TalkCfgCache.value }
    $c = @{ fallback = $true }
    $f = "$Root\config\talk.json"
    if (Test-Path -LiteralPath $f) {
        try { $d = $Json.DeserializeObject((Get-Content -Raw -LiteralPath $f)); if ($d -and $d.ContainsKey('fallback')) { $c.fallback = [bool]$d['fallback'] } } catch {}
    }
    $TalkCfgCache.value = $c; $TalkCfgCache.at = Get-Date
    return $c
}

# A Studio voice job holds Chatterbox (one sentence at a time, behind its lock) for as long as it runs.
function Voice-Busy { return [bool]@($Tasks.Values | Where-Object { $_.kind -eq 'voice' -and $_.status -eq 'running' }).Count }

# Which voice speaks one sentence. $want: '' (Chatterbox's built-in voice), a cloned voice's name, or 'kokoro:<id>'.
# (Never name a variable $voice in the gateway: PowerShell names ignore case, so it would hide $Voice, the voice
# server's address, from every function called below it.)
# Returns @{ engine = 'chatterbox'|'kokoro'|$null; voice; reason (why Kokoro stands in); error (when nothing can) }.
function Talk-PickVoice([string]$want, [bool]$gpuReady, [bool]$gpuBusy, [bool]$fallback, [bool]$cpuReady) {
    if ($want -like 'kokoro:*') {
        if ($cpuReady) { return @{ engine = 'kokoro'; voice = $want.Substring(7); reason = $null } }
        return @{ engine = $null; error = 'needs-speech' }
    }
    # Without the fallback, a busy Chatterbox still takes the sentence (it waits its turn), as before.
    if ($gpuReady -and (-not $gpuBusy -or -not $fallback)) { return @{ engine = 'chatterbox'; voice = $want; reason = $null } }
    $why = if ($gpuReady) { 'voice-busy' } else { 'voice-off' }
    if ($fallback -and $cpuReady) { return @{ engine = 'kokoro'; voice = ''; reason = $why } }   # '' = the fallback voice
    if (-not $gpuReady) { return @{ engine = $null; error = 'needs-voice-engine' } }
    return @{ engine = $null; error = 'needs-speech' }
}

function Talk-Say($ctx, $data) {
    $text = $data['text']; $want = $data['voice']
    if ($text -isnot [string] -or -not $text.Trim() -or $text.Length -gt 600) { Send-Json $ctx 400 @{ error = 'say one sentence (up to 600 characters)' }; return }
    if ($null -ne $want -and $want -isnot [string]) { Send-Json $ctx 400 @{ error = 'voice must be a name' }; return }
    $cfg = Get-TalkCfg
    $p = Talk-PickVoice ([string]$want) (Engine-Ready 'voice') (Voice-Busy) $cfg.fallback (Engine-Ready 'speech')
    if (-not $p.engine) { Send-Json $ctx 409 @{ error = $p.error }; return }
    if ($p.engine -eq 'kokoro') { Talk-SayCpu $ctx $text.Trim() $p.voice $p.reason; return }
    $task = $null
    try { $task = $Page.PostAsync("$Voice/tts", (JsonBody @{ text = $text.Trim(); voice = $p.voice })) } catch {}
    if (-not $task) { Talk-SayGpuDone $ctx $null @{ text = $text.Trim(); fallback = $cfg.fallback } $true; return }
    Park $ctx $task ${function:Talk-SayGpuDone} @{ text = $text.Trim(); fallback = $cfg.fallback } 40
}
# Chatterbox answered (or not): pass its answer on, or let Kokoro say the sentence when it failed.
function Talk-SayGpuDone($ctx, $task, $st, $late) {
    $r = if (-not $late -and $task -and $task.Status -eq 'RanToCompletion') { $task.Result } else { $null }
    if ($r -and $r.IsSuccessStatusCode) { Send $ctx ([int]$r.StatusCode) ($r.Content.ReadAsByteArrayAsync().Result) 'application/json; charset=utf-8'; return }
    $why = if ($r) { "HTTP $([int]$r.StatusCode)" } elseif ($late) { 'no answer in time' } else { 'not reachable' }
    if ($st.fallback -and (Engine-Ready 'speech')) {
        Log "talk: Chatterbox failed ($why); Kokoro says the sentence"
        Talk-SayCpu $ctx $st.text '' 'voice-error'; return
    }
    if ($r) { Send $ctx ([int]$r.StatusCode) ($r.Content.ReadAsByteArrayAsync().Result) 'application/json; charset=utf-8'; return }
    Send-Json $ctx 503 @{ error = 'The voice engine did not answer.'; engine = 'off' }
}
function Talk-SayCpu($ctx, [string]$text, [string]$speaker, $reason) {
    Talk-Speech $ctx "$Speech/tts" @{ text = $text; voice = $speaker; fallback = $reason }
}
# One request to the speech server, answered on the page's behalf when it completes ($obj $null = GET).
function Talk-Speech($ctx, $url, $obj) {
    $task = $null
    try { $task = if ($null -eq $obj) { $Page.GetAsync($url) } else { $Page.PostAsync($url, (JsonBody $obj)) } } catch {}
    if (-not $task) { Send-Json $ctx 503 @{ error = 'The speech server is not running.' }; return }
    Park $ctx $task ${function:Talk-SpeechDone} $null 40
}
function Talk-SpeechDone($ctx, $task, $st, $late) {
    if ($late -or $task.Status -ne 'RanToCompletion' -or -not $task.Result) { Send-Json $ctx 503 @{ error = 'The speech server did not answer.' }; return }
    $r = $task.Result
    Send $ctx ([int]$r.StatusCode) ($r.Content.ReadAsByteArrayAsync().Result) 'application/json; charset=utf-8'
}

# Start the CPU speech server if it isn't up (mode.ps1 speech, in the background; the page watches /gw/status speech).
function Start-Speech {
    if ((Engine-Ready 'speech') -or (Port-Listening $Speech)) { return }
    $s = $SpeechStart
    if ($s.proc -and -not $s.proc.HasExited) { return }
    $out = Join-Path $env:TEMP 'northstar-mode-speech.txt'
    $s.error = $null
    $s.proc = Start-Process -FilePath 'powershell.exe' -WindowStyle Hidden -PassThru -RedirectStandardOutput $out `
        -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "$Root\mode.ps1", 'speech')
    $s.out = $out
    $ReadyCache.Remove('speech')
    Log 'talk: starting the speech server'
}
# For /gw/status: off | starting | ready | error (speech_error says why).
function Speech-State {
    if (Engine-Ready 'speech') { return 'ready' }
    $s = $SpeechStart
    if ($s.proc) {
        if (-not $s.proc.HasExited) { return 'starting' }
        if ($null -eq $s.error) {
            $txt = (Get-Content $s.out -ErrorAction SilentlyContinue | Out-String).Trim()
            $s.error = if ($txt -match '(?m)^ok') { '' } else { $(if ($txt) { $txt -replace '^error:\s*', '' } else { 'the speech server did not start' }) }
        }
        if ($s.error) { return 'error' }
        if (Port-Listening $Speech) { return 'starting' }   # listening, models still loading
    } elseif (Port-Listening $Speech) { return 'starting' }
    return 'off'
}
