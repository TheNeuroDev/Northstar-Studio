# Background tasks (upscale, voice, music) and pending image jobs.
# Dot-sourced by gateway.ps1 at this point (shares its variables and functions). Map: AGENTS.md "Code map".

# ---------------- background tasks (upscale, voice, music) ----------------
# Image/video jobs and tasks still running, as plain values (the JSON serializer chokes on PowerShell-wrapped ones).
function Running-Work {
    $out = New-Object System.Collections.ArrayList
    foreach ($id in @($Pending.Keys)) {
        $p = $Pending[$id]; if ([string]$p.status -in 'completed', 'failed', 'cancelled') { continue }
        $rq = $p.request; $sp = if ($rq -and $rq['sample_params']) { $rq['sample_params']['sample_steps'] } else { $null }
        $body = @{ prompt = [string]$rq['prompt']; width = [int]$rq['width']; height = [int]$rq['height']; seed = [string]$rq['seed']; sample_params = @{ sample_steps = [string]$sp } }
        [void]$out.Add(@{ id = [string]$id; kind = [string]$p.gen; mode = [string]$(if ($p.meta) { $p.meta['mode'] }); title = [string]$rq['prompt']; body = $body })
    }
    foreach ($t in @($Tasks.Values)) {
        if ($t.status -ne 'running' -or $t.kind -in 'import', 'model') { continue }
        $title = switch ($t.kind) { 'voice' { $t.text } 'music' { $t.prompt } 'clip' { $t.prompt } 'cad' { $t.prompt } 'upscale' { if ($t.source) { $t.source['prompt'] } } }
        $title = [string]$title; if ($title.Length -gt 140) { $title = $title.Substring(0, 140) }
        [void]$out.Add(@{ id = [string]$t.id; kind = [string]$t.kind; mode = ''; title = $title })
    }
    return ,$out.ToArray()
}
# How many jobs hold or wait for the GPU: pictures and videos (queued ones too), upscales, speech, songs, clips. Another engine
# would stop them, so /gw/use asks first. Not downloads and imports (no GPU), nor a CAD part (the Chat model's own ask covers it).
# $engine: the one running now. Pictures and videos count only while it is the image engine: once that was stopped or crashed they are
# lost, but stay in $Pending for up to an hour (Poll-Pending), and nothing should wait for them.
function Gpu-Jobs([string]$engine) {
    $n = if ($engine -eq 'image') { @($Pending.Values | Where-Object { [string]$_.status -notin 'completed', 'failed', 'cancelled' }).Count } else { 0 }
    return $n + @($Tasks.Values | Where-Object { $_.status -eq 'running' -and $_.kind -in 'upscale', 'voice', 'music', 'clip' }).Count
}
function New-Task($kind, $extra) {
    $t = @{ id = (NewId $kind); kind = $kind; status = 'running'; stage = 'starting'; started = Get-Date
            http = $null; entry = $null; error = $null; nextPoll = [DateTime]::MinValue
            cts = (New-Object System.Threading.CancellationTokenSource) }   # Cancel aborts the task's engine request
    foreach ($k in $extra.Keys) { $t[$k] = $extra[$k] }
    $Tasks[$t.id] = $t
    return $t
}
# Cancel (upscale, voice, music): stop waiting at once and drop the result. The engines have no way to stop a
# render midway, so a song may keep the GPU busy until ACE-Step finishes it; nothing is saved either way.
# The GPU power button (unload) is the hard stop.
function Cancel-Task($t) {
    $t.status = 'cancelled'; $t.error = 'Cancelled.'; $t.finished = Get-Date
    try { $t.cts.Cancel() } catch {}
    Log "task $($t.id) cancelled ($($t.kind), stage $($t.stage))"; Energy-Close "task:$($t.id)" 'cancelled' $null
}
# An engine's own words can repeat what it was asked for. The page shows them; the log gets only the kind of error.
function Error-Kind($said) {
    $k = [regex]::Matches([string]$said, '\bHTTP \d{3}\b|\b[A-Z][A-Za-z]{2,40}(?:Error|Exception)\b|(?i:out of memory|\bnot enough (?:free )?space\b|\bno space left\b|\btimed out\b)')
    if ($k.Count) { return $k[$k.Count - 1].Value }
    return 'the page showed the reason'
}
# $log: what the log says instead, when $msg holds an engine's own words (Error-Kind).
function Fail-Task($t, $msg, $log = $msg) {
    $t.status = 'failed'; $t.error = [string]$msg; $t.finished = Get-Date; Log "task $($t.id) ($($t.kind)) failed: $log"; Energy-Close "task:$($t.id)" 'failed' $null
    if ($t.kind -notin 'import', 'model' -and -not $t.agent) { [void](Notify 'studio' "Studio $($t.kind) failed" $msg 'studio') }
}
function Done-Task($t, $entry) {
    $t.status = 'done'; $t.entry = $entry; $t.finished = Get-Date; Log "task $($t.id) done"
    if ($t.kind -ne 'import' -and $entry -and $entry['id']) { Energy-Close "task:$($t.id)" 'done' @([string]$entry['id']) }
    if ($t.kind -ne 'import' -and -not $t.agent) { [void](Notify 'studio' "Studio $($t.kind) finished" $(if ($entry) { [string]$entry['prompt'] }) 'archive') }
}
function Http-Error($r) {
    $body = $r.Content.ReadAsStringAsync().Result
    try { $d = $Json.DeserializeObject($body); if ($d['error']) { return [string]$d['error'] } } catch {}
    return "HTTP $([int]$r.StatusCode) $body"
}
function Fail-Http($t, $r, $what = '') { $e = Http-Error $r; Fail-Task $t "$what$e" "${what}HTTP $([int]$r.StatusCode), $(Error-Kind $e)" }

# A model of several files is switched on when its last file ends, by counting the files (Use-FinishedModel,
# Finish-PickerInstall, Finish-AudioPick). So a finished file stays in $Tasks while another one of its pick still downloads.
function Dl-GroupRuns($t) {
    if ($t.kind -ne 'model') { return $false }
    foreach ($k in 'group', 'picker', 'apicker') {
        $g = [string]$t[$k]
        if ($g -and @($Tasks.Values | Where-Object { $_.status -eq 'running' -and [string]$_[$k] -eq $g }).Count) { return $true }
    }
    return $false
}
function Tick-Tasks {
    foreach ($id in @($Tasks.Keys)) {
        $t = $Tasks[$id]
        if ($t.status -ne 'running') {
            if (((Get-Date) - $t.finished).TotalMinutes -gt 30 -and -not (Dl-GroupRuns $t)) { $Tasks.Remove($id) }
            continue
        }
        try {
            switch ($t.kind) {
                'upscale' { Tick-Upscale $t }
                'voice'   { Tick-Voice $t }
                'music'   { Tick-Music $t }
                'import'  { Tick-Import $t }
                'clip'    { Tick-Clip $t }
                'cad'     { Tick-Cad $t }
                'model'   { Tick-ModelDownload $t }
            }
        } catch { Fail-Task $t "$($_.Exception.Message)" "$(Error-Kind $_.Exception.Message)" }
    }
}

function Tick-Upscale($t) {
    if (-not $t.http.IsCompleted) { return }
    $r = $t.http.Result
    if (-not $r.IsSuccessStatusCode) { Fail-Http $t $r; return }
    $d = $Json.DeserializeObject($r.Content.ReadAsStringAsync().Result)
    $bytes = [Convert]::FromBase64String([string]$d['images'][0]['b64_json'])
    $src = $t.source
    $rel = Save-Bytes $bytes "up-$($d['scale'] * $d['repeats'])x" 'png'
    $entry = [ordered]@{
        id = (NewId 'up'); job = $null; kind = 'image'; file = $rel; thumb = (Make-Thumb $bytes $rel)
        prompt = [string]$src['prompt']; width = [int]$d['width']; height = [int]$d['height']; seed = [string]$src['seed']
        steps = $src['steps']; model = "$(if ($t.upscaler) { $t.upscaler } else { 'Real-ESRGAN' }) $([int]$d['scale'] * [int]$d['repeats'])x"; mode = 'upscale'
        parent = [string]$src['id']; format = 'png'; bytes = $bytes.Length
        ms = [int](((Get-Date) - $t.started).TotalMilliseconds); created = NowMs
    }
    Done-Task $t (Add-Entry $entry)
}

function Tick-Voice($t) {
    if (-not $t.http.IsCompleted) { return }
    $r = $t.http.Result
    if (-not $r.IsSuccessStatusCode) { Fail-Http $t $r; return }
    $d = $Json.DeserializeObject($r.Content.ReadAsStringAsync().Result)
    $bytes = [Convert]::FromBase64String([string]$d['wav'])
    $rel = Save-Bytes $bytes 'voice' 'wav'
    $entry = [ordered]@{
        id = (NewId 'voice'); kind = 'voice'; file = $rel; mime = 'audio/wav'; prompt = [string]$t.text
        voice = $(if ($t.voice) { [string]$t.voice } else { 'Default' }); duration = [double]$d['seconds']
        model = 'Chatterbox Turbo'; format = 'wav'; bytes = $bytes.Length; ms = [int]$d['ms']; created = NowMs
    }
    Done-Task $t (Add-Entry $entry)
}

function Tick-Music($t) {
    if ($t.http -and -not $t.http.IsCompleted) { return }
    if ((Get-Date) -lt $t.nextPoll) { return }
    switch ($t.stage) {
        'writing' {    # create_sample answered: generate with the LM's caption, lyrics and metas
            $r = $t.http.Result
            if (-not $r.IsSuccessStatusCode) { Fail-Http $t $r 'could not write lyrics: '; return }
            $d = $Json.DeserializeObject($r.Content.ReadAsStringAsync().Result)
            $s = $d['data']
            if (-not $s -or -not $s['lyrics']) { Fail-Task $t "could not write lyrics: $($d['error'])" "could not write lyrics: $(Error-Kind $d['error'])"; return }
            $body = $t.body
            if ($s['caption']) { $body['prompt'] = [string]$s['caption'] }
            $body['lyrics'] = [string]$s['lyrics']; $t.lyrics = $body['lyrics']
            if ($s['bpm']) { $body['bpm'] = [int]$s['bpm'] }
            if ($s['keyscale']) { $body['key_scale'] = [string]$s['keyscale'] }
            if ($s['timesignature']) { $body['time_signature'] = [string]$s['timesignature'] }
            $t.stage = 'starting'
            $t.http = $Http.PostAsync("$Music/release_task", (JsonBody $body), $t.cts.Token)
        }
        'starting' {   # release_task answered
            $r = $t.http.Result
            if (-not $r.IsSuccessStatusCode) { Fail-Http $t $r; return }
            $d = $Json.DeserializeObject($r.Content.ReadAsStringAsync().Result)
            $t.aceId = [string]$d['data']['task_id']
            if (-not $t.aceId) { Fail-Task $t "ACE-Step did not return a task id: $($d['error'])" "ACE-Step did not return a task id: $(Error-Kind $d['error'])"; return }
            $t.stage = 'composing'; $t.http = $null
        }
        'composing' {
            if (-not $t.http) {
                $t.http = $Http.PostAsync("$Music/query_result", (JsonBody @{ task_id_list = @($t.aceId) }), $t.cts.Token); return
            }
            $r = $t.http.Result; $t.http = $null; $t.nextPoll = (Get-Date).AddSeconds(2)
            if (-not $r.IsSuccessStatusCode) { return }   # transient; poll again
            $d = $Json.DeserializeObject($r.Content.ReadAsStringAsync().Result)
            $item = @($d['data'])[0]
            if (-not $item) { return }
            if ([int]$item['status'] -eq 2) { Fail-Task $t "music generation failed: $($item['result'])" "music generation failed: $(Error-Kind $item['result'])"; return }
            if ([int]$item['status'] -ne 1) { if ($item['progress_text']) { $t.progress = [string]$item['progress_text'] }; return }
            $res = $item['result']; if ($res -is [string]) { $res = $Json.DeserializeObject($res) }
            $first = @($res)[0]
            $t.result = $first
            $t.audioUrl = [string]$first['file']
            if (-not $t.audioUrl) { Fail-Task $t "ACE-Step finished but saved no audio file (see $Root\logs\music-server.log)"; return }
            $t.stage = 'downloading'
            $t.http = $Http.GetAsync("$Music$($t.audioUrl)", $t.cts.Token)
        }
        'downloading' {
            $r = $t.http.Result
            if (-not $r.IsSuccessStatusCode) { Fail-Task $t "could not fetch the song: HTTP $([int]$r.StatusCode)"; return }
            $bytes = $r.Content.ReadAsByteArrayAsync().Result
            $ext = 'mp3'; if ($t.audioUrl -match '\.(\w{3,4})(?:$|&)') { $ext = $Matches[1].ToLower() }
            $rel = Save-Bytes $bytes 'song' $ext
            # The engine's own copy of the song. What it still holds goes when the engine stops (llm-config.ps1 Clear-MusicLeftovers).
            $own = [IO.Path]::GetFileName([Uri]::UnescapeDataString($t.audioUrl))
            Remove-Item -LiteralPath "$Root\audio\ace-step\.cache\acestep\tmp\api_audio\$own" -Force -ErrorAction SilentlyContinue
            $res = $t.result; $metas = $res['metas']; if (-not $metas) { $metas = @{} }
            $entry = [ordered]@{
                id = (NewId 'song'); kind = 'music'; file = $rel; mime = $(if ($ext -eq 'mp3') { 'audio/mpeg' } else { "audio/$ext" })
                prompt = [string]$t.prompt; caption = [string]$res['prompt']
                lyrics = $(if ($res['lyrics']) { [string]$res['lyrics'] } else { [string]$t.lyrics })
                duration = $(if ($metas['duration']) { [double]$metas['duration'] } else { [double]$t.duration })
                bpm = $metas['bpm']; key = [string]$metas['keyscale']; seed = [string]$res['seed_value']
                model = 'ACE-Step 1.5'; format = $ext; bytes = $bytes.Length
                ms = [int](((Get-Date) - $t.started).TotalMilliseconds); created = NowMs
            }
            Done-Task $t (Add-Entry $entry)
        }
    }
}

# Start a voice or music task (the page's /gw/voice/tts and /gw/music, and the Code agent's Studio jobs, gw\agentjob.ps1).
# The caller checks that the engine is ready.
function Start-Voice($data) {
    $t = New-Task 'voice' @{ text = [string]$data['text']; voice = [string]$data['voice'] }
    $t.stage = 'speaking'
    $t.http = $Http.PostAsync("$Voice/tts", (JsonBody @{ text = $t.text; voice = $t.voice; temperature = $data['temperature'] }), $t.cts.Token)
    return $t
}
function Start-Music($data) {
    $duration = [Math]::Max(10, [Math]::Min(300, [double]$(if ($data['duration']) { $data['duration'] } else { 60 })))
    $lyrics = [string]$data['lyrics']
    if ($data['instrumental']) { $lyrics = '[Instrumental]' }
    # MP3 needs ffmpeg on ACE-Step's PATH (tools\install-ffmpeg.ps1; mode.ps1 adds C:\Northstar\Engine\tools\ffmpeg\bin).
    $body = [ordered]@{
        prompt = [string]$data['prompt']; lyrics = $lyrics; audio_duration = $duration; batch_size = 1
        audio_format = 'mp3'; inference_steps = 8; thinking = $true; vocal_language = 'en'
        use_random_seed = -not $data['seed']; seed = $(if ($data['seed']) { [int]$data['seed'] } else { -1 })
    }
    $t = New-Task 'music' @{ prompt = $body.prompt; lyrics = $lyrics; duration = $duration; body = $body }
    if ($data['auto_lyrics'] -and -not $data['instrumental']) {
        # "Write the lyrics for me": first have ACE-Step's LM turn the style into a caption, lyrics, BPM
        # and key (/v1/create_sample), then generate with those and the user's length. (use_format
        # only polishes given text: with empty lyrics the small LM drifted genre and wrote none.
        # release_task's own sample mode would also replace the user's length with the LM's.)
        $t.stage = 'writing'
        $t.http = $Http.PostAsync("$Music/v1/create_sample", (JsonBody @{ query = "$($body.prompt) (a $([int]$duration)-second song)"; instrumental = $false; vocal_language = 'en' }), $t.cts.Token)
    } else {
        $t.http = $Http.PostAsync("$Music/release_task", (JsonBody $body), $t.cts.Token)
    }
    return $t
}
# Remember an sd-server job so its result is saved to the archive (the page's jobs pass through Proxy-Done).
function Add-Pending($gen, $jobId, $request, $meta) {
    $sp = $request['sample_params']
    $slim = @{ prompt = $request['prompt']; width = $request['width']; height = $request['height']; seed = $request['seed']
               sample_params = @{ sample_steps = $(if ($sp) { $sp['sample_steps'] } else { $null }) } }
    $Pending[[string]$jobId] = @{ submitted = NowMs; request = $slim; meta = $meta; preview = $null; gen = $gen; status = 'queued' }
}
