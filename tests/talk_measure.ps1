# Talk mode on this PC: does it fit, and how fast is it? USES THE GPU: loads Talk (the voice engine, then the Chat
# model beside it), measures, then puts back the engine that was loaded before. A few minutes. Run it only when
# nobody is using Northstar and no deploy is running.
#   powershell -ExecutionPolicy Bypass -File tests\talk_measure.ps1 [-Base https://your-host] [-Voice "a saved voice"]
# Prints: VRAM used with both models loaded (nvidia-smi, when run on the host PC), how long one sentence of speech
# takes (cold and warm) in your voice (Chatterbox, GPU) and in Kokoro (CPU), how long speech-to-text takes for that
# sentence played back, whether it heard it right, that Kokoro stands in while a Studio voice job holds Chatterbox,
# and how fast the Chat model answers beside the voice, alone and while Kokoro speaks (both use the CPU).
# Nothing is saved to a chat; the Studio voice job it starts is cancelled at once, so nothing is saved to the archive.
param([string]$Base = $(if ($env:NORTHSTAR_URL) { $env:NORTHSTAR_URL.TrimEnd('/') } else { (. (Join-Path $PSScriptRoot '..\scripts\northstar-config.ps1')).publicUrl.TrimEnd('/') }),
      [string]$Voice = '')
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Net.Http   # Windows PowerShell 5.1 does not load it by itself
$fail = 0
function Check($ok, $what) { Write-Host ("{0} {1}" -f $(if ($ok) { 'ok  ' } else { 'FAIL' }), $what); if (-not $ok) { $script:fail++ } }
function Get($p) { Invoke-RestMethod -UseBasicParsing -TimeoutSec 30 "$Base$p" }
function Post($p, $o, $sec = 60) { Invoke-RestMethod -UseBasicParsing -TimeoutSec $sec -Method Post -ContentType 'application/json' -Headers @{ Origin = $Base } -Body ($o | ConvertTo-Json -Depth 6 -Compress) "$Base$p" }
function Ms([scriptblock]$b) { $sw = [Diagnostics.Stopwatch]::StartNew(); $r = & $b; return @{ ms = [int]$sw.ElapsedMilliseconds; r = $r } }
function Gpu {
    try { $q = & nvidia-smi --query-gpu=name,memory.used,memory.total --format=csv,noheader,nounits 2>$null | Select-Object -First 1 } catch { return $null }
    if (-not $q) { return $null }
    $f = $q -split ',\s*'; return @{ name = $f[0]; used = [int]$f[1]; total = [int]$f[2] }
}

$st = Get '/gw/status'
if ($st.busy -gt 0 -or $st.answering -gt 0 -or ($st.switching -and $st.switching.stage -notin 'done', 'error')) { Write-Host 'Northstar is busy (a job, an answer or a switch). Try again when it is idle.'; exit 1 }
if ($st.installed -and ($st.installed.voice -eq $false -or $st.installed.speech -eq $false)) { Write-Host 'Talk is not fully installed: run tools\setup-audio.ps1 on your computer.'; exit 1 }
$before = @{ engine = $st.engine; profile = $st.profile }
Write-Host "Loaded before: $($st.engine)$(if ($st.profile) { " ($($st.profile))" })"

# 1. Load Talk.
$t = Ms { Post '/gw/use' @{ engine = 'talk'; profile = ''; force = $false } }
$end = (Get-Date).AddSeconds(600); $ready = $false
while ((Get-Date) -lt $end) {
    $s = Get '/gw/status'
    if ($s.switching -and $s.switching.stage -eq 'error') { Write-Host "  switch error: $($s.switching.error)"; break }
    if ($s.talk_ready -and $s.engine -eq 'llm' -and -not ($s.switching -and $s.switching.stage -notin 'done', 'error')) { $ready = $true; break }
    Start-Sleep -Seconds 3
}
Check $ready 'Talk loads: the voice engine and the Chat model run together'
if (-not $ready) { Write-Host 'See logs\voice-server.log and logs\llama-server.log on the host computer.'; exit 1 }
$end = (Get-Date).AddSeconds(90)
while ((Get-Date) -lt $end -and (Get '/gw/status').speech -ne 'ready') { Start-Sleep -Seconds 1 }
Check ((Get '/gw/status').speech -eq 'ready') 'the CPU speech server (hearing + Kokoro) is up beside it'
if ((Get '/gw/status').speech -ne 'ready') { Write-Host 'See logs\speech-server.log on the host computer.'; exit 1 }
$g = Gpu
if ($g) { Write-Host ("  GPU {0}: {1:N1} of {2:N1} GB used with both loaded ({3:N1} GB free)" -f $g.name, ($g.used / 1024), ($g.total / 1024), (($g.total - $g.used) / 1024)) }
else { Write-Host '  VRAM: run this on the host computer (nvidia-smi) to see it' }

# 2. Speech: one 15-word sentence, cold then warm.
$line = 'The quick brown fox jumps over the lazy dog while the sun sets behind the hills.'
$cold = Ms { Post '/gw/talk/say' @{ text = $line; voice = $Voice } }
Check ([bool]$cold.r.wav) "speech works (first sentence: $($cold.ms) ms for $($cold.r.seconds) s of audio)"
$warm = @(1..3 | ForEach-Object { (Ms { Post '/gw/talk/say' @{ text = $line; voice = $Voice } }).ms })
$avg = [int](($warm | Measure-Object -Average).Average)
Write-Host "  warm: $($warm -join ', ') ms (average $avg ms) for one sentence$(if ($Voice) { " in the voice '$Voice'" })"
Check ($cold.r.engine -eq 'chatterbox') "your voice speaks it, not the fallback (engine: $($cold.r.engine))"

# 2b. Kokoro on the CPU, the same sentence.
$kc = Ms { Post '/gw/talk/say' @{ text = $line; voice = 'kokoro:af_heart' } }
$kw = @(1..3 | ForEach-Object { (Ms { Post '/gw/talk/say' @{ text = $line; voice = 'kokoro:af_heart' } }).ms })
$kavg = [int](($kw | Measure-Object -Average).Average)
Check ($kc.r.engine -eq 'kokoro' -and [bool]$kc.r.wav) ("Kokoro speaks it on the CPU: first {0} ms, then {1} ms (average {2} ms for {3} s of audio, {4:N2} s per second of speech)" -f $kc.ms, ($kw -join ', '), $kavg, $kc.r.seconds, ($kavg / 1000 / [Math]::Max(0.1, [double]$kc.r.seconds)))

# 3. Speech-to-text: the sentence it just spoke, played back.
$stt = Ms { Post '/gw/talk/stt' @{ wav = $cold.r.wav } }
$heard = [string]$stt.r.text
$words = @(($line.ToLower() -replace '[^a-z ]', '') -split ' ' | Where-Object { $_ })
$got = @(($heard.ToLower() -replace '[^a-z ]', '') -split ' ' | Where-Object { $_ })
$hit = @($words | Where-Object { $got -contains $_ }).Count
Check ($hit -ge [int]($words.Count * 0.8)) "speech-to-text heard $hit of $($words.Count) words in $($stt.ms) ms (server: $($stt.r.ms) ms): `"$heard`""

# 3b. The fallback: while a Studio voice job holds Chatterbox, Talk's sentence is spoken by Kokoro instead of waiting.
$job = Post '/gw/voice/tts' @{ text = ('This is a Talk fallback test, cancelled before it finishes. ' * 12); voice = $Voice }
Start-Sleep -Milliseconds 500
$fb = Ms { Post '/gw/talk/say' @{ text = 'Kokoro answers while your voice is busy.'; voice = $Voice } }
try { $null = Post '/gw/task/cancel' @{ task = $job.task } } catch { Write-Host "  could not cancel the Studio voice job: $($_.Exception.Message)" }
Check ($fb.r.engine -eq 'kokoro' -and $fb.r.fallback -eq 'voice-busy') "a Studio voice job holds your voice: Kokoro answers in $($fb.ms) ms (engine $($fb.r.engine), why: $($fb.r.fallback))"
Start-Sleep -Seconds 2

# 4. The Chat model beside the voice: a short answer, with its speed, alone and while Kokoro speaks (CPU shared).
$ask = @{ model = 'northstar-chat'; max_tokens = 60; temperature = 0.3; chat_template_kwargs = @{ enable_thinking = $false }
          messages = @(@{ role = 'user'; content = 'In two short sentences, why is the sky blue?' }) }
$c = Ms { Post '/llm/v1/chat/completions' $ask 120 }
$tps = if ($c.r.timings -and $c.r.timings.predicted_per_second) { [int]$c.r.timings.predicted_per_second } else { 0 }
Check ([bool]$c.r.choices) "the Chat model answers beside the voice ($($c.ms) ms for a short answer$(if ($tps) { ", $tps tokens/s" }))"
$hc = New-Object Net.Http.HttpClient; $hc.DefaultRequestHeaders.Add('Origin', $Base)
$long = 'Kokoro keeps the processor busy for a while with this longer passage, so the Chat model has to share it. ' * 3
$bg = $hc.PostAsync("$Base/gw/talk/say", (New-Object Net.Http.StringContent((@{ text = $long; voice = 'kokoro:af_heart' } | ConvertTo-Json -Compress), [Text.Encoding]::UTF8, 'application/json')))
$c2 = Ms { Post '/llm/v1/chat/completions' $ask 120 }
[void]$bg.Wait(60000)
$tps2 = if ($c2.r.timings -and $c2.r.timings.predicted_per_second) { [int]$c2.r.timings.predicted_per_second } else { 0 }
Write-Host "  while Kokoro speaks: $($c2.ms) ms$(if ($tps2) { ", $tps2 tokens/s" })$(if ($tps -and $tps2) { (' ({0:N0}% of the speed alone)' -f (100 * $tps2 / $tps)) })"
$g2 = Gpu
if ($g2) { Write-Host ("  GPU after the answer: {0:N1} GB used" -f ($g2.used / 1024)) }

Write-Host ''
Write-Host ("Estimate for one spoken turn: about {0:N1} s from letting go to the first word (speech-to-text + first sentence of the answer + its speech)." -f (($stt.ms + [Math]::Min($c.ms, 1500) + $avg) / 1000))

# 5. Put back what was loaded.
if ($before.engine -in 'image', 'voice', 'music', 'code') {
    try { $null = Post '/gw/use' @{ engine = $before.engine; profile = [string]$before.profile; force = $true }; Write-Host "Loading $($before.engine) again (as before)." } catch { Write-Host "Could not load $($before.engine) again: $($_.Exception.Message)" }
} elseif ($before.engine -eq 'off') {
    try { $null = Post '/gw/unload' @{ force = $false }; Write-Host 'Unloading again (nothing was loaded before).' } catch {}
} else { Write-Host 'Chat stays loaded, with the voice beside it.' }
if ($fail) { Write-Host "$fail check(s) failed"; exit 1 }
Write-Host 'all ok'
