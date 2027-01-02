# Engines: which one runs, readiness checks, status, switching between Studio/Chat/Code engines.
# Dot-sourced by gateway.ps1 at this point (shares its variables and functions). Map: AGENTS.md "Code map".

# ---------------- engines ----------------
$EngineCache = @{ at = [DateTime]::MinValue; value = $null }
function Engine-Running {
    if (((Get-Date) - $EngineCache.at).TotalSeconds -lt 1.5 -and $EngineCache.value) { return $EngineCache.value }
    # Voice and music are both python.exe. A listening port answers in about a millisecond; the slow process query (WMI)
    # is only for one still loading, so it runs only when neither listens and some Python runs at all.
    $vo = Port-Listening $Voice; $mu = Port-Listening $Music
    $py = @(if (-not $vo -and -not $mu -and (Get-Process python, uv -ErrorAction SilentlyContinue)) {
        Get-CimInstance Win32_Process -Filter "Name='python.exe' OR Name='uv.exe'" -ErrorAction SilentlyContinue })
    $v = [ordered]@{
        llm   = [bool]((Get-Process llama-server -ErrorAction SilentlyContinue) -or (Port-Listening $Llm))   # Magnitude: its bridge holds the port
        image = [bool](Get-Process sd-server -ErrorAction SilentlyContinue)
        voice = [bool]($vo -or ($py | Where-Object { $_.ExecutablePath -like "$Root\audio\voice\*" -or $_.CommandLine -like '*voice_server.py*' }))
        music = [bool]($mu -or ($py | Where-Object { $_.ExecutablePath -like "$Root\audio\ace-step\*" -or $_.CommandLine -like '*acestep-api*' }))
        code  = [bool](Get-Process opencode -ErrorAction SilentlyContinue)
    }
    $EngineCache.at = Get-Date; $EngineCache.value = $v
    return $v
}
# On Windows a connection to a closed local port is refused only after about 2 s of retries, and the first readiness
# check of an engine (Engine-Ready right after a switch clears its cache) waits for it on the main loop: so a port
# nobody listens on yet answers 0 at once. The listener list is the kernel's own table, read in about a millisecond.
function Port-Listening($url) {
    $p = ([Uri]$url).Port
    return [bool](@([Net.NetworkInformation.IPGlobalProperties]::GetIPGlobalProperties().GetActiveTcpListeners()) | Where-Object { $_.Port -eq $p })
}
function Ping($url) {
    if (-not (Port-Listening $url)) { return 0 }
    try { $r = $Quick.GetAsync($url).Result; return [int]$r.StatusCode } catch { return 0 }
}
$ReadyCache = @{}   # engine -> @{ at; value; tasks }: many open tabs poll /gw/status, and each ping can take up to 2 s
# The first check of an engine waits for its answer. After that a stale answer is refreshed in the background
# (the last known answer is used meanwhile), so a busy or hung engine can't stall every request by 2 s.
function Code-Of($task) { if ($task.Status -eq 'RanToCompletion' -and $task.Result) { return [int]$task.Result.StatusCode }; return 0 }
function Ready-Urls($engine) {
    switch ($engine) {
        'image' { return @("$Sd/v1/models") }
        'voice' { return @("$Voice/health") }
        'music' { return @("$Music/health") }
        'llm'   { return @("$Llm/health") }
        'freefall' { return @("$Llm/health") }   # Code > Voice Control's own model
        'code'  { return @("$Llm/health", "$Code/") }
        'talk'  { return @("$Llm/health", "$Voice/health") }   # Talk mode: the Chat model and the voice together
        'speech' { return @("$Speech/health") }   # Talk's CPU speech server (gw\talk.ps1): 503 while its models load
        'ws'    { return @("$Code/") }   # OpenCode alone (the Code workspace), whatever runs on the GPU
    }
    return @()
}
function Ready-From($engine, $codes) {
    switch ($engine) {
        'music' { return ($codes[0] -ge 200 -and $codes[0] -lt 500) }
        'code'  { return ($codes[0] -eq 200 -and $codes[1] -gt 0) }   # 401 = up, behind its password
        'talk'  { return ($codes[0] -eq 200 -and $codes[1] -eq 200) }
        'ws'    { return ($codes[0] -gt 0) }
    }
    return ($codes[0] -eq 200)
}
function Engine-Ready($engine) {
    $c = $ReadyCache[$engine]
    if (-not $c) {
        $v = Engine-ReadyNow $engine
        $ReadyCache[$engine] = @{ at = Get-Date; value = $v; tasks = $null }
        return $v
    }
    if ($c.tasks) {
        if (@($c.tasks | Where-Object { -not $_.IsCompleted }).Count -eq 0) {
            $c.value = Ready-From $engine @($c.tasks | ForEach-Object { Code-Of $_ }); $c.at = Get-Date; $c.tasks = $null
        }
        return $c.value
    }
    if (((Get-Date) - $c.at).TotalSeconds -ge 2) {
        try { $c.tasks = @(Ready-Urls $engine | ForEach-Object { $Quick.GetAsync($_) }) } catch { $c.tasks = $null; $c.value = $false; $c.at = Get-Date }
    }
    return $c.value
}
function Engine-ReadyNow($engine) {
    switch ($engine) {
        'image' { return (Ping "$Sd/v1/models") -eq 200 }
        'voice' { return (Ping "$Voice/health") -eq 200 }
        'music' { $c = Ping "$Music/health"; return ($c -ge 200 -and $c -lt 500) }
        'llm'   { return (Ping "$Llm/health") -eq 200 }
        'code'  { return ((Ping "$Llm/health") -eq 200) -and ((Ping "$Code/") -gt 0) }   # 401 = up, behind its password
        'talk'  { return ((Ping "$Llm/health") -eq 200) -and ((Ping "$Voice/health") -eq 200) }
        'speech' { return (Ping "$Speech/health") -eq 200 }
        'ws'    { return (Ping "$Code/") -gt 0 }
    }
    return $false
}
# Same idea as Engine-Ready: the first check waits; later ones refresh in the background every 2 s.
$ProfileCache = @{ at = [DateTime]::MinValue; value = $null; task = $null; known = $false }
function Image-Profile {
    $c = $ProfileCache
    if ($c.task) {
        if (-not $c.task.IsCompleted) { return $c.value }
        $c.value = Image-ProfileFrom $c.task; $c.task = $null; $c.at = Get-Date; $c.known = $true
        return $c.value
    }
    if (-not $c.known) {
        $t = $null; try { $t = $Quick.GetAsync("$Sd/sdcpp/v1/models/status"); [void]$t.Wait(2500) } catch {}
        $c.value = Image-ProfileFrom $t; $c.at = Get-Date; $c.known = $true
        return $c.value
    }
    if (((Get-Date) - $c.at).TotalSeconds -ge 2) { try { $c.task = $Quick.GetAsync("$Sd/sdcpp/v1/models/status") } catch {} }
    return $c.value
}
function Image-ProfileFrom($task) {
    try {
        if (-not $task -or $task.Status -ne 'RanToCompletion' -or -not $task.Result) { return $null }
        $r = $task.Result
        $s = $Json.DeserializeObject($r.Content.ReadAsStringAsync().Result)
        if ([string]$s['state'] -eq 'loading') { return 'loading' }
        if ($s['origin'] -eq 'command_line') { return 'turbo' }
        # Two profiles can share a recipe (2.1 Turbo and Lightning both use qwen-image-21-turbo), so match the loaded
        # component files too; a recipe-only match is the fallback for a model loaded some other way.
        $byRecipe = $null; $loaded = $s['models']
        foreach ($k in $Profiles.Keys) {
            $pr = $Profiles[$k]
            if ($pr.recipe -ne [string]$s['recipe']) { continue }
            if (-not $byRecipe) { $byRecipe = $k }
            if (-not $loaded) { continue }
            $same = $loaded.Count -eq $pr.models.Count
            foreach ($slot in $pr.models.Keys) { if (-not $same) { break }; $same = [string]$loaded[$slot] -eq [string]$pr.models[$slot] }
            if ($same) { return $k }
        }
        if ($byRecipe) { return $byRecipe }
        if ([string]$s['state'] -eq 'empty') { return 'none' }
        return [string]$s['recipe']
    } catch { return $null }
}

# Chat / Code model names for the page (config files re-read at most every 5 s).
$ModelCache = @{ at = [DateTime]::MinValue; value = $null }
function Model-Names {
    if (((Get-Date) - $ModelCache.at).TotalSeconds -lt 5 -and $ModelCache.value) { return $ModelCache.value }
    $ch = Get-LlmCfg 'chat'; $co = Get-LlmCfg 'code'
    $ModelCache.value = @{ chat = [string]$ch.name; code = [string]$co.name; same = [bool]((Get-LlmSig $ch) -eq (Get-LlmSig $co))
                          engine = [string]$ch.engine; code_id = [string](Get-OcModelId $co); code_sig = [string](Get-LlmSig $co) }
    $ModelCache.at = Get-Date
    return $ModelCache.value
}

# What's on disk (download .done markers). Only changes after a download, so re-checked at most every 30 s.
$InstalledCache = @{ at = [DateTime]::MinValue; value = $null; wall = '' }   # wall: why Code is off although its program is here
function Installed {
    if (((Get-Date) - $InstalledCache.at).TotalSeconds -lt 30 -and $InstalledCache.value) { return $InstalledCache.value }
    $v = @{}
    foreach ($k in $Profiles.Keys) {
        $ok = $true
        foreach ($f in $Profiles[$k].models.Values) { if (-not (Test-Path "$Root\image-models\$($f -replace '/', '\').done")) { $ok = $false; break } }
        $v[$k] = [bool]$ok
    }
    $v['edit'] = [bool]$v[$EditProfile]
    $v['video'] = [bool]$v['video']   # no video profile in models.json: not installed (the page shows Add a model)
    $v['upscale'] = [bool](Upscaler-File)   # a finished upscaler in image-models\upscale_models (setup's Upscale pick or your own)
    $v['voice'] = [bool](Test-Path "$Root\audio\voice\.venv\Scripts\python.exe")
    $v['speech'] = [bool](Test-Path "$Root\audio\speech\.venv\Scripts\python.exe")   # Talk: hearing + the Kokoro voice (CPU)
    $v['music'] = [bool](Test-Path "$Root\audio\ace-step\.venv")
    $v['voice_model'] = [bool](VoiceModel-Ready); $v['music_model'] = [bool](MusicModel-Ready)   # a model picked for the engine (gw\picker-audio.ps1)
    # Code counts as here only with a wall that held: a setup that stopped half way must not look finished.
    $v['code'] = [bool](Test-Path "$Root\tools\opencode\opencode.exe")
    $InstalledCache.wall = if ($v['code']) { Get-WallProblem (Get-CodeSettings) } else { '' }
    if ($InstalledCache.wall) { $v['code'] = $false }
    $v['clip'] = [bool](Clip-Installed); $v['clip_model'] = [bool](Clip-HasWhisper)   # Whisper, fetched by setup-clip.ps1
    $v['cad'] = [bool](Cad-Installed)
    $v['mesh'] = [bool](Mesh-Installed)
    $v['image_engine'] = [bool](Test-Path -LiteralPath "$Root\sd\sd-server.exe")   # pictures and video: the program, whatever models there are
    $v['llm'] = [bool](((Get-LlmEngine).engine -eq 'magnitude' -or (Test-Path -LiteralPath (Get-LlmCfg 'chat').server)) -and -not (Install-Pending 'llm'))   # Chat's program: Code, Clip and 3D CAD use it too
    # A part being installed has its folder long before it works (gw\install.ps1).
    if (Install-Pending 'image') { $v['image_engine'] = $false }
    foreach ($k in 'voice', 'music', 'clip', 'cad', 'code') { if ((Install-Pending $k) -or (Install-Old $k)) { $v[$k] = $false; if ($k -eq 'voice') { $v['speech'] = $false }; if ($k -eq 'code') { $InstalledCache.wall = '' } } }
    $InstalledCache.value = $v; $InstalledCache.at = Get-Date
    return $v
}

$Switch = $null   # @{ engine; profile; stage; started; proc; task; outFile; error; retryAt }
$Parked = $false  # set by /gw/unload, cleared by the next /gw/use
function Status {
    $run = Engine-Running
    $engine = 'off'
    foreach ($e in 'image', 'voice', 'music', 'llm') { if ($run[$e]) { $engine = $e; break } }
    # Talk mode (mode.ps1 talk) runs the Chat model and the voice together: Chat works as usual, and talk says
    # the voice is loaded beside it.
    $talk = [bool]($run['llm'] -and $run['voice'])
    if ($talk) { $engine = 'llm' }
    # llama-server serves Chat or Code: the role mode.ps1 (or an instant hand-off) last gave it.
    $lst = if ($engine -eq 'llm') { Get-LlmState } else { $null }
    if ($lst -and $lst['role'] -in 'code', 'freefall') { $engine = [string]$lst['role'] }
    $ready = if ($engine -ne 'off') { Engine-Ready $engine } else { $false }
    $models = Model-Names
    $profile = if ($engine -eq 'image' -and $ready) { Image-Profile } else { $null }
    $sw = $null
    if ($script:Switch) {
        $sw = [ordered]@{ engine = $script:Switch.engine; profile = $script:Switch.profile; stage = $script:Switch.stage
                          elapsed = [int](((Get-Date) - $script:Switch.started).TotalSeconds); error = $script:Switch.error }
    }
    return [ordered]@{
        engine = $engine; ready = $ready; profile = $profile
        profile_label = $(if ($profile -and $Profiles.Contains($profile)) { $Profiles[$profile].label } else { $null })
        image = $(if ($engine -eq 'image') { if ($ready) { 'ready' } else { 'starting' } } else { 'off' })
        llm = [bool]$run['llm']; code = [bool]($run['code'] -and $run['llm'] -and (Engine-Ready 'ws'))
        talk = $talk; talk_ready = [bool]($talk -and (Engine-Ready 'talk'))
        speech = (Speech-State); speech_error = [string]$SpeechStart.error   # Talk's CPU speech server (gw\talk.ps1)
        ws = [bool]($run['code'] -and (Engine-Ready 'ws'))   # OpenCode runs (it needs no GPU): Code can be looked around without its model
        # Code's model by its OpenCode id, and whether the running llama-server really has it (a pick changes the setting first)
        code_id = $models.code_id; code_loaded = [bool]($lst -and $lst['sig'] -eq $models.code_sig)
        chat_model = $models.chat; code_model = $models.code; same_model = $models.same; llm_engine = $models.engine   # llama | magnitude
        busy = [int]($Pending.Count + @($Tasks.Values | Where-Object { $_.status -eq 'running' -and $_.kind -ne 'import' }).Count)   # imports use no GPU
        switching = $sw; pending = $Pending.Count; tasks = $Tasks.Count; saved = $(Sync-Gallery; $Gallery.Count); cost = (Energy-Brief)
        answering = [int]@($Streams.Values | Where-Object { -not $_.done }).Count   # chat answers being written
        audio = (Audio-Names)   # the voice and music models' names (gw\picker-audio.ps1)
        installed = (Installed); clip = $($c = Clip-Running; if ($c) { [string]$c.id } else { $null })
        downloads = @($Tasks.Values | Where-Object { $_.kind -eq 'model' -and $_.kind2 -ne 'llm' -and $_.status -eq 'running' }).Count   # Studio says "downloading" only while one is
        running = (Running-Work)   # what runs now, so a reloaded page (or another device) shows it and gets its result
        code_wall = [string]$InstalledCache.wall   # why Code is off although its program is here (Installed, above)
        parked = [bool]$script:Parked   # unloaded on purpose (/gw/unload): pages don't auto-load a model
        install = (Install-Brief)       # what is still being installed (gw\install.ps1)
        agent_job = (AgentJob-Brief)    # the Code agent's Studio job, if any (gw\agentjob.ps1)
    }
}

function Start-Switch($engine, $profile) {
    $outFile = Join-Path $env:TEMP "northstar-mode-$engine.txt"
    $proc = Start-Process -FilePath 'powershell.exe' -WindowStyle Hidden -PassThru -RedirectStandardOutput $outFile `
        -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "$Root\mode.ps1", $engine)
    $script:Switch = @{ engine = $engine; profile = $profile; stage = 'engine'; started = Get-Date; proc = $proc
                        outFile = $outFile; task = $null; error = $null; retryAt = [DateTime]::MinValue }
    $EngineCache.at = [DateTime]::MinValue; $ReadyCache.Clear(); $ProfileCache.known = $false; $ProfileCache.task = $null
    Log "switch -> $engine $profile"
}
function Start-ProfileLoad {
    $prof = $Profiles[$script:Switch.profile]
    $models = [ordered]@{}
    foreach ($k in $prof.models.Keys) { $models[$k] = $prof.models[$k] }
    $script:Switch.task = $Http.PostAsync("$Sd/sdcpp/v1/models/load", (JsonBody @{ recipe = $prof.recipe; models = $models }))
    $script:Switch.stage = 'load'; $script:Switch.loadAt = Get-Date
}
# Why llama-server didn't come up: the last error in its log (mode.ps1 lets no text of the user's into it, and starts it anew each time).
function Llm-Why($engine) {
    if ($engine -notin 'llm', 'code' -or (Model-Names).engine -eq 'magnitude') { return '' }
    $l = Tail-Lines "$LogDir\llama-server.log" 64KB | Where-Object { $_ -match '^[\d.]+ E |^error|GGML_ASSERT' } | Select-Object -Last 1
    return $(if ($l) { ': ' + ($l -replace '^[\d.]+ E ', '') } else { '' })
}
function Tick-Switch {
    # Note: inside a switch statement $switch is PowerShell's automatic enumerator (names are
    # case-insensitive), so the script's $Switch state must not be referenced by that name in here.
    $cur = $script:Switch
    if (-not $cur -or $cur.stage -in 'done', 'error') {
        if ($cur -and ((Get-Date) - $cur.started).TotalSeconds -gt 600) { $script:Switch = $null }
        return
    }
    $age = ((Get-Date) - $cur.started).TotalSeconds
    switch ($cur.stage) {
        'engine' {
            if (-not $cur.proc.HasExited) { return }
            $txt = (Get-Content $cur.outFile -ErrorAction SilentlyContinue | Out-String).Trim()
            if ($txt -notmatch '(?m)^ok') { $cur.stage = 'error'; $cur.error = $(if ($txt) { $txt -replace '^error:\s*', '' } else { 'could not start the engine' }); Log "switch failed: $txt"; return }
            $EngineCache.at = [DateTime]::MinValue
            if ($cur.engine -eq 'stop') { $cur.stage = 'done'; Log "unload done in $([int]$age)s"; return }   # /gw/unload: nothing to wait for
            $cur.stage = 'wait'
        }
        'wait' {
            if (Engine-Ready $cur.engine) {
                if ($cur.engine -eq 'image' -and $cur.profile -and (Image-Profile) -ne $cur.profile) { Start-ProfileLoad }
                else { $cur.stage = 'done'; Log "switch done: $($cur.engine) $($cur.profile) in $([int]$age)s" }
            } elseif ($age -gt $(if ($cur.engine -in 'llm', 'code' -and (Model-Names).engine -eq 'magnitude') { [Math]::Max($EngineTimeout[$cur.engine], (Get-LlmEngine).loadTimeoutSec) } else { $EngineTimeout[$cur.engine] })) {
                $cur.stage = 'error'; $cur.error = "the $($cur.engine) engine did not start in time (see $Root\logs)"; Log "switch failed: $($cur.error)$(Llm-Why $cur.engine)"
            }
        }
        'load' {
            if ($cur.task -and -not $cur.task.IsCompleted) {
                # models/load answers in seconds (weights load lazily on the first job) but waits for a running
                # job to finish. With nothing running, don't wait forever.
                if ($Pending.Count -gt 0) { $cur.loadAt = Get-Date }
                if ($cur.loadAt -and ((Get-Date) - $cur.loadAt).TotalSeconds -gt 120) {
                    $cur.stage = 'error'; $cur.error = 'the image engine did not answer the model switch; try again'
                    Log "profile load timed out: $($cur.profile)"
                }
                return
            }
            if ((Get-Date) -lt $cur.retryAt) { return }
            if (-not $cur.task) { Start-ProfileLoad; return }
            try {
                $r = $cur.task.Result
                $code = [int]$r.StatusCode
                if ($code -eq 200) { $cur.stage = 'done'; Log "profile $($cur.profile) loaded in $([int]$age)s"; return }
                $body = $r.Content.ReadAsStringAsync().Result
                if ($code -eq 409 -and $age -lt 900) { $cur.task = $null; $cur.retryAt = (Get-Date).AddSeconds(3); return }  # jobs still running
                # sd-server lists the model files when it starts: one downloaded since is unknown to it until it looks again (once).
                if ($code -eq 400 -and $body -match 'unknown model' -and -not $cur.refreshed) {
                    $cur.refreshed = $true; [void]$Http.PostAsync("$Sd/sdcpp/v1/models/refresh", (JsonBody @{})); $cur.task = $null; $cur.retryAt = (Get-Date).AddSeconds(1); return
                }
                $msg = try { ($Json.DeserializeObject($body))['error'] } catch { $body }
                # stable-diffusion.cpp dropped models/load (and upscale) on 2026-11-24: scripts\install.ps1 pins the last release that has them.
                if ($code -eq 404 -and -not $msg) { $msg = "this image engine is too new for Northstar. Delete the folder $Root\sd and paste the install line from the Northstar GitHub page again: it gets the version that works" }
                $cur.stage = 'error'; $cur.error = "model load failed: $msg"; Log "profile load failed, HTTP $code, $msg"
            } catch { $cur.stage = 'error'; $cur.error = "model load failed: $($_.Exception.InnerException.Message)"; Log "switch failed: $(Error-Kind $cur.error)" }
        }
    }
}
