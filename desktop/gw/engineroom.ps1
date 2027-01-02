# The engines, when the front door runs them (engine-room\src\engines; config\engine-room.json "engines": "new"). Dot-sourced
# last by gateway.ps1, only then: it takes the place of the functions in gw\engines.ps1, gw\talk.ps1 and gw\energy.ps1 that
# start, stop or look at an engine. The page's own requests for pictures, speech, songs, Chat and the graphics card never
# come here: the front door answers them. What is left here asks it: Talk's sentences, Voice Control, Clip, 3D models and
# the Code agent's Studio jobs. Its addresses for this gateway ($EngineRoom) start with a word that changes at every start.
#
#   GET  /state                          what is loaded, what is made, what waits
#   POST /use {holder, engine, profile, again} -> {is: ready | coming | busy | no, why}. again: it still waits for the same thing. It is
#                                           never a person's press: a card that was freed stays free. {holder, cancel} takes it back
#   POST /free {holder, force}           -> {is: ready | coming | busy}
#   POST /hold {holder, engine}          -> {ok}: the graphics card (with that model, or empty) is this program's until
#   POST /holds {all: [], awake}            a list goes out without its name (Tick-Holds, every 3 seconds). awake: a model
#                                           is being downloaded, so the computer stays awake
#   POST /job {id, kind, ask, meta}, GET /job/<id>, POST /job/<id>/stop      the Code agent's jobs, in the same line as all others
#   *    /llm/*, /voice/*, /speech/*     an engine itself, with its key
$Llm = "$EngineRoom/llm"; $Voice = "$EngineRoom/voice"; $Speech = "$EngineRoom/speech"
$Sd = "$EngineRoom/none"; $Music = "$EngineRoom/none"   # nothing here talks to these any more
$InsideBusy = 'The graphics card is busy with something else right now. Try again when it is done.'

# One question. $null: no answer. From memory on the other side, so it takes a millisecond or two.
function Inside-Ask($method, $path, $obj) {
    try {
        $t = if ($method -eq 'GET') { $Quick.GetAsync("$EngineRoom$path") } else { $Quick.PostAsync("$EngineRoom$path", (JsonBody $obj)) }
        $r = $t.Result; $d = $Json.DeserializeObject($r.Content.ReadAsStringAsync().Result)
        if (-not $r.IsSuccessStatusCode) { return @{ error = [string]$d['error']; code = [int]$r.StatusCode } }
        return $d
    } catch { return $null }
}
$InsideCache = @{ at = [DateTime]::MinValue; value = $null }
function Inside-State {
    if (((Get-Date) - $InsideCache.at).TotalMilliseconds -gt 400) { $s = Inside-Ask 'GET' '/state' $null; if ($s -and $s['stage']) { $InsideCache.value = $s }; $InsideCache.at = Get-Date }
    if ($InsideCache.value) { return $InsideCache.value }
    return @{ stage = 'off'; line = @(); answering = 0; speech = 'off'; speech_error = '' }
}
# The engine that is loaded, in the page's words: llm, code, freefall, talk, image, voice, music or ''.
function Inside-Loaded([switch]$Ready) {
    $s = Inside-State; if ($Ready -and $s['stage'] -ne 'ready') { return '' }
    $n = if ($s['loaded']) { $s['loaded'] } else { $s['to'] }
    if ($n) { return [string]$n['engine'] }; return ''
}
function Inside-Hold([string]$who, $engine) { $InsideCache.at = [DateTime]::MinValue; $r = Inside-Ask 'POST' '/hold' @{ holder = $who; engine = [string]$engine }; return [bool]($r -and $r['ok']) }
function Inside-Free([string]$who, [bool]$force) { $InsideCache.at = [DateTime]::MinValue; $r = Inside-Ask 'POST' '/free' @{ holder = $who; force = $force }; return [bool]($r -and $r['is'] -eq 'ready') }

# Who works on the graphics card from here. A name that is missing gives it back.
$HoldsAt = @{ next = [DateTime]::MinValue }
function Tick-Holds {
    if ((Get-Date) -lt $HoldsAt.next) { return }
    $HoldsAt.next = (Get-Date).AddSeconds(3)
    $l = @(foreach ($t in @($Tasks.Values)) { if ($t.status -eq 'running') { if ($t.kind -eq 'clip') { 'clip' } elseif ($t.kind -eq 'cad' -and $t.mode -eq 'mesh') { 'mesh' } elseif ($t.kind -eq 'cad' -and $t.mode -eq 'cad') { 'cad' } } })
    try { [void]$Quick.PostAsync("$EngineRoom/holds", (JsonBody @{ all = [string[]]$l; awake = [bool]@($Tasks.Values | Where-Object { $_.kind -eq 'model' -and $_.status -eq 'running' }).Count })) } catch {}
}

# ---- in the place of gw\engines.ps1
function Engine-Running {
    $on = Inside-Loaded
    return [ordered]@{ llm = [bool]($on -in 'llm', 'code', 'freefall', 'talk'); image = [bool]($on -eq 'image'); voice = [bool]($on -in 'voice', 'talk'); music = [bool]($on -eq 'music')
                       code = [bool](Get-OwnProcess opencode) }
}
# OpenCode answers. Looked at in the background, as in gw\engines.ps1: one that hangs must not hold up the only loop at every status.
function Workspace-Ready {
    $c = $ReadyCache['ws']
    if (-not $c) { $c = $ReadyCache['ws'] = @{ at = Get-Date; value = (Ping "$Code/") -gt 0; tasks = $null } }
    elseif ($c.tasks) { if ($c.tasks[0].IsCompleted) { $c.value = (Code-Of $c.tasks[0]) -gt 0; $c.at = Get-Date; $c.tasks = $null } }
    elseif (((Get-Date) - $c.at).TotalSeconds -ge 2) { $c.tasks = @($Quick.GetAsync("$Code/")) }
    return $c.value
}
function Engine-Ready($engine) {
    $on = Inside-Loaded -Ready
    switch ($engine) {
        'speech' { return (Inside-State)['speech'] -eq 'ready' }
        'ws' { return Workspace-Ready }
        'code' { return $on -in 'llm', 'code', 'freefall', 'talk' -and (Workspace-Ready) }
        'llm' { return $on -in 'llm', 'code', 'freefall', 'talk' }
        'voice' { return $on -in 'voice', 'talk' }
    }
    return $on -eq $engine
}
function Image-Profile { $s = Inside-State; if ((Inside-Loaded -Ready) -eq 'image') { return [string]$s['loaded']['profile'] }; return $null }
# The model that is loaded is the one from that part's settings: a changed setting loads it again when it is next used.
function Get-LlmState { $on = Inside-Loaded -Ready; $role = @{ llm = 'chat'; talk = 'chat'; code = 'code'; freefall = 'freefall' }[$on]; if (-not $role) { return $null }; return @{ role = $role; engine = 'llama'; sig = (Get-LlmSig (Get-LlmCfg $role)) } }
function Set-LlmRole($role) { }
function Start-Switch($engine, $profile) {
    $script:Switch = @{ engine = $engine; profile = $profile; stage = 'wait'; started = Get-Date; error = $null; next = [DateTime]::MinValue; again = $false }
    Log "asks for $engine $profile"
}
function Tick-Switch {
    $cur = $script:Switch
    if (-not $cur -or $cur.stage -in 'done', 'error') { return }
    if ((Get-Date) -lt $cur.next) { return }
    $cur.next = (Get-Date).AddSeconds(2); $InsideCache.at = [DateTime]::MinValue
    $r = Inside-Ask 'POST' '/use' @{ holder = 'agent'; engine = $cur.engine; profile = [string]$cur.profile; again = [bool]$cur.again }
    if (-not $r) { return }   # it starts again just now
    $cur.again = $true
    if ($r['is'] -eq 'ready') { $cur.stage = 'done' }
    elseif ($r['is'] -eq 'no' -or $r['error']) { $cur.stage = 'error'; $cur.error = [string]$(if ($r['why']) { $r['why'] } else { $r['error'] }) }
}
# The agent's job was stopped: nobody needs its model any more.
function Stop-Switch {
    $cur = $script:Switch; if (-not $cur -or $cur.stage -in 'done', 'error') { return }
    $cur.stage = 'done'; [void](Inside-Ask 'POST' '/use' @{ holder = 'agent'; cancel = $true })
}

# ---- in the place of gw\talk.ps1
function Start-Speech { if ((Inside-State)['speech'] -notin 'ready', 'starting') { [void](Inside-Ask 'POST' '/speech' @{}); $InsideCache.at = [DateTime]::MinValue } }
function Speech-State { $s = Inside-State; $SpeechStart.error = [string]$s['speech_error']; return [string]$s['speech'] }
function Voice-Busy { $w = (Inside-State)['working']; return [bool]($w -and $w['need']['engine'] -eq 'voice') }

# ---- in the place of gw\energy.ps1: the front door measures and answers
$EnergySync.on = $false
function Tick-Energy { }
function Energy-Close($key, $status, $entryIds) { }
function Energy-Brief { return $null }

# ---- the Code agent's Studio job, once its turn came to an end (gw\agentjob.ps1 'running'): in line with all others
function AgentJob-Inside($j) {
    if ((Get-Date) -lt $j.nextPoll) { return }
    $j.nextPoll = (Get-Date).AddSeconds(2)
    if (-not $j.job) {
        $ask, $meta = switch ($j.mode) {
            'image' { $j.image.body; $m = $j.image.meta; $m['profile'] = $j.profile; $m }
            'voice' { @{ text = $j.prompt; voice = [string]$j.opts['voice'] }; @{} }
            'music' { @{ prompt = $j.prompt; lyrics = [string]$j.opts['lyrics']; duration = $j.opts['duration']; instrumental = [bool]$j.opts['instrumental']; auto_lyrics = (-not $j.opts['lyrics'] -and -not $j.opts['instrumental']) }; @{} }
        }
        # The name is made here: asked again because no answer came in time, it is still one job.
        if (-not $j.ask_id) { $j.ask_id = 'j_' + [guid]::NewGuid().ToString('N') }
        $r = Inside-Ask 'POST' '/job' @{ id = $j.ask_id; kind = $j.mode; ask = $ask; meta = $meta }
        if ($r -and $r['id']) { $j.job = [string]$r['id'] } elseif ($r) { AgentJob-Fail $j ([string]$r['error']) }
        return
    }
    $r = Inside-Ask 'GET' "/job/$($j.job)" $null
    if (-not $r) { return }
    if ($r['error']) { AgentJob-Fail $j ([string]$r['error']); return }
    switch ([string]$r['state']) {
        'waiting' { $j.at = Get-Date; $j.wait = 'for its turn on the graphics card' }   # the time limit is for the work, not for the wait
        'loading' { $j.at = Get-Date }
        'done' { AgentJob-Done $j @($r['files'] | ForEach-Object { [string]$_ }) }
        'failed' { AgentJob-Fail $j "Studio said: $($r['why'])" }
        'stopped' { AgentJob-Fail $j 'The job was stopped.' }
    }
}

# ---- what the front door says to this gateway. Nobody else can: it refuses these addresses for every caller.
$InsideWord = @{ img_gen = 'image'; vid_gen = 'video'; upscale = 'upscale'; voice = 'voice'; music = 'music' }
function Handle-Inside($ctx, $m, $path) {
    if ($m -ne 'POST' -or -not (Get-DoorWord $ctx.Request)) { return $false }
    $d = Read-Json $ctx
    if ($path -eq '/gw/inside/notify') {
        $what = [string]$InsideWord[[string]$d['kind']]
        if ($d['why']) { [void](Notify 'studio' "Studio $what failed" ([string]$d['why']) 'studio' -Told) }
        else { $e = Find-Entry ([string]$d['of']); $n = [int]$d['made']; [void](Notify 'studio' $(if ($n -gt 1) { "$n Studio ${what}s finished" } else { "Studio $what finished" }) $(if ($e) { [string]$e['prompt'] }) 'archive' -Told) }
        Send-Json $ctx 200 @{ ok = $true }; return $true
    }
    if ($path -eq '/gw/inside/let-go') {   # somebody chose to use the graphics card now: Clip and 3D models end
        foreach ($t in @($Tasks.Values)) {
            if ($t.status -ne 'running' -or $t.kind -notin 'clip', 'cad' -or $t.cancelAt -or -not $t.status_file) { continue }
            [IO.File]::WriteAllText("$($t.status_file).cancel", 'cancel'); $t.cancelAt = Get-Date; Log "$($t.kind) $($t.id): cancelled, the graphics card was needed"
        }
        Send-Json $ctx 200 @{ ok = $true }; return $true
    }
    if ($path -eq '/gw/inside/host') {   # the front door shared Northstar with the tailnet and saved its name (engine-room\src\manage\remote.rs)
        $script:NorthstarCfg = Get-NorthstarCfg; Set-RemoteHost ([string]$d['host'])
        Send-Json $ctx 200 @{ ok = $true }; return $true
    }
    if ($path -eq '/gw/inside/models') {   # the front door changed a model or its settings (engine-room\src\models): read them again, and tell the person
        $script:ModelsCfg = Get-ModelsCfg; $script:Profiles = $ModelsCfg.profiles; $script:EditProfile = (Get-UiConfig).editProfile
        $script:NorthstarCfg = Get-NorthstarCfg; $InstalledCache.at = [DateTime]::MinValue; $ModelCache.at = [DateTime]::MinValue
        $name = [string]$d['name']; $what = @{ chat = 'Model'; image = 'Image model'; edit = 'Edit model'; upscale = 'Upscaler'; video = 'Video model'; voice = 'Voice model'; music = 'Music model' }[[string]$d['feature']]
        if ($name -and $d['why']) { [void](Notify 'studio' "$name was not downloaded" ([string]$d['why']) 'studio' -Told) }
        elseif ($name) { [void](Notify 'studio' "$(if ($what) { $what } else { 'Download' }) ready" "$name is ready.$(if ([string]$d['feature'] -in 'image', 'edit', 'video', 'upscale') { ' Reload the page to use it.' })" 'studio' -Told) }
        if (-not $name -or [string]$d['feature'] -eq 'chat') { Update-OcModels }   # Code's own list of models
        Send-Json $ctx 200 @{ ok = $true }; return $true
    }
    return $false
}
Log "the front door runs the engines"
