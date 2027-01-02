# The Code agent's Studio jobs ("park and resume"). Most GPUs can't hold the code model and an image, voice or music
# model at once, so the agent can't watch a job. Its studio_job tool (plugin tools\northstar-studio.js) files the job
# with a note of what to do next and ends its turn. Then, one job at a time:
#   waiting    the agent's turn has ended and the GPU is free of other work (not parked)
#   switching  the job's engine loads (Start-Switch; this unloads the code model)
#   running    the job runs through the same code as the page's (archive, cost tracker, pings)
#   returning  the result is copied into the project's studio\ folder, the code model loads again
#   waking     OpenCode gets the result and the agent's note as a message the agent reads as input
#              (POST /api/session/<id>/synthetic, checked on OpenCode 2.5.1), which starts the agent again
# While a job holds the GPU, /gw/use and /gw/unload answer 409 unless forced; forcing (or the page's Stop button,
# /gw/agent/job/cancel) stops the job and the agent is told the next time it runs. Code > Settings switch 'studio'
# (default on) decides whether the agent may file jobs at all.
#   POST /gw/agent/job {session, mode: image|voice|music, prompt, note, options} -> {id, ahead}
#   POST /gw/agent/job/cancel     stops the running job and drops the queued ones (the page's banner)
# Dot-sourced by gateway.ps1; uses its $Sd, $Http, $Quick, $Tasks, $Pending, $Out, $CodeRoot, $Json, $Utf8, Status,
# Start-Switch, Engine-Ready, Installed, Get-UiConfig, Start-Voice, Start-Music, Add-Pending, Save-Job, Find-Entry,
# Cancel-Task, Inside, Notify, Notify-OcAsync, Notify-OcRead, Get-CodeSettings, Read-Json, Send-Json, Log, NowMs.

$AgentJobs = New-Object System.Collections.ArrayList   # oldest first; [0] is the one that runs
$AgentJobWhat = @{ image = 'an image'; voice = 'speech'; music = 'music' }
$AgentJobMax = 60   # minutes a running job may take before it counts as failed

function Test-AgentJobCall($m, $path) { return ($m -eq 'POST' -and $path -eq '/gw/agent/job' -and (Get-CodeSettings).studio) }
function AgentJob-HoldsGpu { return ($AgentJobs.Count -gt 0 -and $AgentJobs[0].stage -in 'switching', 'running', 'returning') }
# The agent's turn is over while it waits for a job, so Code calls the project idle. Its result still goes into that folder.
function AgentJob-In($dir) { return [bool]@($AgentJobs | Where-Object { $_.stage -ne 'waking' -and $_.dir -and ([string]$_.dir).TrimEnd('\') -eq ([string]$dir).TrimEnd('\') }).Count }
function AgentJob-Brief {
    if (-not $AgentJobs.Count) { return $null }
    $j = $AgentJobs[0]
    return [ordered]@{ mode = $j.mode; stage = $j.stage; wait = [string]$j.wait; queued = $AgentJobs.Count - 1 }
}

# What the page's Image tab would send for this prompt: the model's default steps, sampler and a standard size.
function AgentJob-Image($prompt, $o) {
    $ui = Get-UiConfig
    $keys = @(foreach ($row in $ui.picker) { [string]$row[0] })
    $key = [string]$o['model']; if ($key -notin $keys) { $key = $ui.defaultModel }
    $prof = if ($ui.alias[$key]) { [string]$ui.alias[$key] } else { $key }
    $r = @{ square = @(1, 1); portrait = @(2, 3); landscape = @(3, 2); wide = @(16, 9); tall = @(9, 16) }[[string]$o['shape']]
    if (-not $r) { $r = @(1, 1) }
    $mp = if ($ui.sizeMp[$key] -and $ui.sizeMp[$key]['standard']) { [double]$ui.sizeMp[$key]['standard'] } else { 1.0 }
    $px = $mp * 1048576
    $w = [Math]::Max(256, [Math]::Floor([Math]::Sqrt($px * $r[0] / $r[1]) / 64 + 0.5) * 64)
    $h = [Math]::Max(256, [Math]::Floor([Math]::Sqrt($px * $r[1] / $r[0]) / 64 + 0.5) * 64)
    $st = $ui.steps[$key]
    $sp = [ordered]@{ sample_steps = $(if ($st) { [int]@($st)[2] } else { 20 }) }
    $smp = $ui.sampler[$key]
    if ($smp) { foreach ($k in $smp.Keys) { if ($k -ne 'shift_sigmas') { $sp[$k] = $smp[$k] } } }
    if ($smp -and $smp['shift_sigmas']) {   # same as the page's samplerFor (web/core.js)
        $sh = $smp['shift_sigmas']; $seq = ($w / 16) * ($h / 16)
        $e = [Math]::Exp([double]$sh['base_shift'] + ([double]$sh['max_shift'] - [double]$sh['base_shift']) * ($seq - 256) / (8192 - 256))
        $sp['custom_sigmas'] = @(@(foreach ($s in $sh['sigmas']) { [Math]::Round($e / ($e + (1 / [double]$s - 1)), 6) }) + 0)
        $sp['sample_steps'] = @($sh['sigmas']).Count
    }
    $n = [Math]::Max(1, [Math]::Min(4, [int]$(if ($o['count']) { $o['count'] } else { 1 })))
    $body = [ordered]@{ prompt = $prompt; negative_prompt = ''; width = [int]$w; height = [int]$h; seed = [int](Get-Random -Maximum 2147483647)
                        batch_count = $n; output_format = 'png'; output_compression = 100; sample_params = $sp }
    return @{ profile = $prof; body = $body; meta = @{ model = [string]$ui.labels[$key]; mode = 'create'; agent = $true } }
}

function New-AgentJob($data) {
    $mode = [string]$data['mode']; $prompt = ([string]$data['prompt']).Trim(); $note = ([string]$data['note']).Trim()
    $o = $data['options']; if ($o -isnot [System.Collections.IDictionary]) { $o = @{} }
    if ([string]$data['session'] -notmatch '^ses_[A-Za-z0-9]{6,60}$') { return 'Northstar could not tell which chat this is. Try again.' }
    if (-not $AgentJobWhat.ContainsKey($mode)) { return 'mode must be image, voice or music.' }
    if ($mode -ne 'music' -or -not $o['instrumental']) { if (-not $prompt) { return 'prompt is empty.' } }
    if ($prompt.Length -gt 4000 -or $note.Length -gt 2000) { return 'prompt (4000) or note (2000 characters) is too long.' }
    if ((Installed)[$mode] -eq $false) { return "The $mode engine isn't installed on this computer." }
    $j = @{ id = (NewId 'aj'); session = [string]$data['session']; mode = $mode; prompt = $prompt; note = $note; opts = $o
            stage = 'waiting'; created = NowMs; idle = $false; dir = $null; poll = $null; nextPoll = [datetime]::MinValue
            engine = $mode; profile = $null; image = $null; http = $null; task = $null; job = $null; files = @(); error = ''
            wait = 'for the agent to finish its turn'; at = Get-Date; resume = $true; wakeId = $null; tries = 0 }
    if ($mode -eq 'image') { $j.image = AgentJob-Image $prompt $o; $j.profile = $j.image.profile }
    [void]$AgentJobs.Add($j)
    Log "agent job $($j.id): $mode for $($j.session) ($($AgentJobs.Count) in queue)"
    return $j
}

function AgentJob-Stage($j, $stage) { $j.stage = $stage; $j.at = Get-Date; $j.wait = '' }
function AgentJob-Fail($j, $msg) {
    $j.error = [string]$msg; Log "agent job $($j.id) failed: $msg"
    AgentJob-Stage $j 'returning'
}
function AgentJob-Error($msg) { Log "agent job error: $msg"; if ($AgentJobs.Count -and $AgentJobs[0].stage -notin 'returning', 'waking') { AgentJob-Fail $AgentJobs[0] $msg } }

# The user takes the GPU back: stop the running job, keep its note for the agent (told the next time it runs, without
# loading the code model now), and drop the queued ones the same way.
function Stop-AgentJob($why) {
    foreach ($j in @($AgentJobs)) {
        if ($j.stage -eq 'waking') { continue }
        if ($j.task -and $Tasks[$j.task]) { $t = $Tasks[$j.task]; if ($t.status -eq 'running') { Cancel-Task $t } }
        if ($EngineRoom) { if ($j.stage -eq 'returning') { Stop-Switch }; $id = if ($j.job) { $j.job } else { $j.ask_id }; if ($id) { [void](Inside-Ask 'POST' "/job/$id/stop" @{}) } }
        elseif ($j.job) { try { [void]$Quick.PostAsync("$Sd/sdcpp/v1/jobs/$($j.job)/cancel", (JsonBody @{})) } catch {} }
        $j.error = "Stopped: $why."; $j.resume = $false; AgentJob-Stage $j 'waking'
        Log "agent job $($j.id) stopped: $why"
    }
}

# A POST to OpenCode's API (Basic auth with the key mode.ps1 makes at each start, read fresh every time).
function AgentJob-OcPost($pathAndQuery, $obj) {
    $pw = ''; $pf = "$Root\secrets\opencode-server-key.txt"; if (Test-Path -LiteralPath $pf) { $pw = ([IO.File]::ReadAllText($pf)).Trim() }
    $msg = New-Object System.Net.Http.HttpRequestMessage([System.Net.Http.HttpMethod]::Post, "$Code/api$pathAndQuery")
    if ($pw) { $msg.Headers.Authorization = New-Object System.Net.Http.Headers.AuthenticationHeaderValue('Basic', [Convert]::ToBase64String($Utf8.GetBytes("opencode:$pw"))) }
    $msg.Content = JsonBody $obj
    return $NotifyHttp.SendAsync($msg)
}

# The result goes into the project (the agent can't read the Studio folder): <project>\studio\<file name>.
function AgentJob-Copy($j, $rels) {
    if (-not (Test-Path -LiteralPath $j.dir)) { return , @() }   # deleted meanwhile: it does not come back for this
    $dest = Join-Path $j.dir 'studio'
    New-Item -ItemType Directory -Force -Path $dest | Out-Null
    $copied = New-Object System.Collections.ArrayList   # not $out: PowerShell names ignore case, and $Out is the Studio folder
    foreach ($rel in $rels) {
        $src = Inside $Out $rel; if (-not $src -or -not (Test-Path -LiteralPath $src)) { continue }
        $name = Split-Path -Leaf $src
        Copy-Item -LiteralPath $src -Destination (Join-Path $dest $name) -Force
        [void]$copied.Add("studio/$name")
    }
    return , $copied.ToArray()
}

function AgentJob-Done($j, $rels) {
    $j.files = AgentJob-Copy $j $rels
    if (-not @($j.files).Count) { AgentJob-Fail $j 'Studio saved the result, but Northstar could not copy it into the project (it is in the Studio archive).'; return }
    AgentJob-Stage $j 'returning'
}

function AgentJob-Message($j) {
    $what = $AgentJobWhat[$j.mode]
    $head = if ($j.error) { "[Northstar] Your Studio job ($what) did not finish. $($j.error)" }
            else { "[Northstar] Your Studio job ($what) finished. In this project: $(@($j.files) -join ', ')." }
    $tail = if ($j.note) { "`nYour note for afterwards: $($j.note)" } else { '' }
    $end = if ($j.error) { "`nTell the user what happened; don't retry unless they ask." } else { "`nCarry on, then tell the user it's done." }
    return "$head$tail$end"
}

function Tick-AgentJob {
    $j = $AgentJobs[0]
    switch ($j.stage) {
        'waiting' {
            # 1) The agent's turn has ended (its session is idle after the job was filed): unloading the code model
            #    mid-reply would break the reply. Its project folder comes from the same answer.
            if (-not $j.idle) {
                if ($j.poll) {
                    if (-not $j.poll.IsCompleted) { return }
                    $d = Notify-OcRead $j.poll; $j.poll = $null
                    $s = if ($d) { $d['data'] } else { $null }
                    if ($s -and $s['location'] -and -not $j.dir) {
                        $dir = [string]$s['location']['directory']
                        $codeDir = [IO.Path]::GetFullPath($CodeRoot).TrimEnd('\') + '\'   # not $root: Start-Switch reads the script's $Root
                        if ($dir -and [IO.Path]::GetFullPath($dir).StartsWith($codeDir, [StringComparison]::OrdinalIgnoreCase) -and (Test-Path -LiteralPath $dir)) { $j.dir = [IO.Path]::GetFullPath($dir) }
                        else { AgentJob-Fail $j "Northstar could not find this chat's project folder."; return }
                    }
                    if ($s -and $s['time'] -and [long]$s['time']['idle'] -gt $j.created -and [long]$s['time']['idle'] -ge [long]$s['time']['busy']) { $j.idle = $true }
                }
                if (-not $j.idle) {
                    if (((Get-Date) - $j.at).TotalMinutes -gt 30) { AgentJob-Fail $j "The agent's turn didn't end within 30 minutes, so the job never started."; return }
                    if ((Get-Date) -ge $j.nextPoll) { $j.nextPoll = (Get-Date).AddSeconds(2); try { $j.poll = Notify-OcAsync "/session/$($j.session)" } catch {} }
                    return
                }
            }
            # 2) The GPU is free: nothing else running, not switching, not parked (the user freed it on purpose).
            if ((Get-Date) -lt $j.nextPoll) { return }
            $j.nextPoll = (Get-Date).AddSeconds(1)
            $st = Status
            if ($script:Parked -or ($EngineRoom -and (Inside-State)['stopped'])) { $j.wait = 'the GPU was freed on purpose; load any model to let it run'; return }
            if (($script:Switch -and $script:Switch.stage -notin 'done', 'error') -or $st.busy -gt 0 -or $st.answering -gt 0 -or $st.clip) { $j.wait = 'for other GPU work to finish'; return }
            if ($EngineRoom) { AgentJob-Stage $j 'running'; return }   # it gets in line there, and its engine is loaded when its turn comes
            if ($st.engine -eq $j.engine -and $st.ready -and (-not $j.profile -or $st.profile -eq $j.profile)) { AgentJob-Stage $j 'running'; return }
            Start-Switch $j.engine $j.profile
            AgentJob-Stage $j 'switching'
        }
        'switching' {
            $sw = $script:Switch
            if ($sw -and $sw.stage -eq 'error') { AgentJob-Fail $j "The $($j.engine) engine didn't load: $($sw.error)"; return }
            if ($sw -and $sw.stage -ne 'done') { return }
            AgentJob-Stage $j 'running'
        }
        'running' {
            if (((Get-Date) - $j.at).TotalMinutes -gt $AgentJobMax) { Stop-AgentJob "it ran longer than $AgentJobMax minutes"; return }
            if ($EngineRoom) { AgentJob-Inside $j; return }
            switch ($j.mode) {
                'voice' {
                    if (-not $j.task) { $t = Start-Voice @{ text = $j.prompt; voice = [string]$j.opts['voice'] }; $t.agent = $true; $j.task = $t.id; return }
                    $t = $Tasks[$j.task]
                    if (-not $t -or $t.status -eq 'running') { return }
                    if ($t.status -ne 'done') { AgentJob-Fail $j "Studio said: $($t.error)"; return }
                    AgentJob-Done $j @([string]$t.entry['file'])
                }
                'music' {
                    if (-not $j.task) {
                        $j.task = (Start-Music @{ prompt = $j.prompt; lyrics = [string]$j.opts['lyrics']; duration = $j.opts['duration']
                                                  instrumental = [bool]$j.opts['instrumental']; auto_lyrics = (-not $j.opts['lyrics'] -and -not $j.opts['instrumental']) }).id
                        $Tasks[$j.task].agent = $true   # no Studio ping: Code pings once the agent has carried on
                        return
                    }
                    $t = $Tasks[$j.task]
                    if (-not $t -or $t.status -eq 'running') { return }
                    if ($t.status -ne 'done') { AgentJob-Fail $j "Studio said: $($t.error)"; return }
                    AgentJob-Done $j @([string]$t.entry['file'])
                }
                'image' {
                    if (-not $j.http -and -not $j.job) { $j.http = $Http.PostAsync("$Sd/sdcpp/v1/img_gen", (JsonBody $j.image.body)); return }
                    if ($j.http) {
                        if (-not $j.http.IsCompleted) { return }
                        $r = if ($j.http.Status -eq 'RanToCompletion') { $j.http.Result } else { $null }; $j.http = $null
                        if (-not $r -or -not $r.IsSuccessStatusCode) { AgentJob-Fail $j "The image engine refused the job$(if ($r) { ': ' + (Http-Error $r) })"; return }
                        $job = $Json.DeserializeObject($r.Content.ReadAsStringAsync().Result)
                        $j.job = [string]$job['id']; Add-Pending 'img_gen' $j.job $j.image.body $j.image.meta
                        return
                    }
                    if ($j.poll) {
                        if (-not $j.poll.IsCompleted) { return }
                        $p = $j.poll; $j.poll = $null
                        if ($p.Status -ne 'RanToCompletion' -or -not $p.Result.IsSuccessStatusCode) { return }   # try again next pass
                        $job = $Json.DeserializeObject($p.Result.Content.ReadAsStringAsync().Result)
                        switch ([string]$job['status']) {
                            'completed' {
                                Save-Job $job   # once only (Poll-Pending may have saved it already)
                                $rels = @(for ($i = 0; $i -lt [int]$j.image.body.batch_count; $i++) { $e = Find-Entry "$($j.job)-$i"; if ($e) { [string]$e['file'] } })
                                if (-not $rels.Count) { AgentJob-Fail $j 'The image engine finished but saved no image.'; return }
                                AgentJob-Done $j $rels
                            }
                            { $_ -in 'failed', 'cancelled' } { AgentJob-Fail $j "The image job $($job['status']): $($job['error'])" }
                        }
                        return
                    }
                    if ((Get-Date) -ge $j.nextPoll) { $j.nextPoll = (Get-Date).AddSeconds(2); $j.poll = $Quick.GetAsync("$Sd/sdcpp/v1/jobs/$($j.job)") }
                }
            }
        }
        'returning' {
            # Load the code model again: the agent needs it to carry on.
            if (-not $j.backAt) {
                $j.backAt = Get-Date
                $st = Status
                if (-not ($st.engine -eq 'code' -and $st.ready)) { Start-Switch 'code' $null }
                return
            }
            $sw = $script:Switch
            if ($sw -and $sw.engine -eq 'code' -and $sw.stage -notin 'done', 'error') { return }
            if ($sw -and $sw.engine -eq 'code' -and $sw.stage -eq 'error') { Log "agent job $($j.id): code model didn't load: $($sw.error)" }
            AgentJob-Stage $j 'waking'
        }
        'waking' {
            # Wake the agent. The message id makes a retry safe (OpenCode returns the first one instead of adding another).
            if (-not $j.wakeId) { $j.wakeId = 'msg_northstar' + ($j.id -replace '[^A-Za-z0-9]', '') }
            if ($j.http) {
                if (-not $j.http.IsCompleted) { return }
                $ok = $j.http.Status -eq 'RanToCompletion' -and $j.http.Result.IsSuccessStatusCode; $j.http = $null
                if ($ok) { Log "agent job $($j.id): agent woken"; $AgentJobs.RemoveAt(0); return }
            }
            if (((Get-Date) - $j.at).TotalMinutes -gt 10) {
                Log "agent job $($j.id): could not reach OpenCode to wake the agent"
                [void](Notify 'codeAsk' 'Northstar could not hand a Studio job back to Code' (AgentJob-Message $j) 'code')
                $AgentJobs.RemoveAt(0); return
            }
            if ((Get-Date) -lt $j.nextPoll) { return }
            $j.nextPoll = (Get-Date).AddSeconds(5)
            $body = [ordered]@{ id = $j.wakeId; text = (AgentJob-Message $j); description = "Studio job $(if ($j.error) { 'stopped' } else { 'finished' }) ($($j.mode))"; delivery = 'queue' }
            if (-not $j.resume) { $body.resume = $false }
            try { $j.http = AgentJob-OcPost "/session/$($j.session)/synthetic" $body } catch {}
        }
    }
}

function Handle-AgentJob($ctx, $m, $path) {
    if ($m -ne 'POST') { Send-Json $ctx 405 @{ error = 'method' }; return $true }
    switch ($path) {
        '/gw/agent/job' {
            if (-not (Get-CodeSettings).studio) { Send-Json $ctx 403 @{ error = 'The user has turned off Studio jobs for the agent (Code > Settings).' }; return $true }
            $j = New-AgentJob (Read-Json $ctx)
            if ($j -is [string]) { Send-Json $ctx 400 @{ error = $j }; return $true }
            Send-Json $ctx 200 @{ id = $j.id; ahead = $AgentJobs.Count - 1 }; return $true
        }
        '/gw/agent/job/cancel' {
            Stop-AgentJob 'the user stopped it'
            Send-Json $ctx 200 @{ ok = $true }; return $true
        }
    }
    return $false
}
