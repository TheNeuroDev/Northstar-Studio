# Handle: every page/API route not owned by another gw\ file (it calls Handle-Clip, Handle-Memory, Handle-Code* first).
# Dot-sourced by gateway.ps1 at this point (shares its variables and functions). Map: AGENTS.md "Code map".

function Handle($ctx) {
    $req = $ctx.Request
    if (-not [Net.IPAddress]::IsLoopback($req.RemoteEndPoint.Address)) { Send-Json $ctx 403 @{ error = 'local only' }; return }
    # The Code agent's own Windows user may not use the gateway at all (gw\agentguard.ps1).
    $why = Test-AgentCaller $req
    $fromAgent = $false
    # Four exceptions, each only while the user's switch allows it: saving a memory note (gw\memory.ps1), the
    # agent's notify tool (gw\notify.ps1), its studio_job tool (gw\agentjob.ps1) and its private web_search and
    # web_fetch tools (gw\search.ps1).
    if ($why -eq 'Northstar Code agent' -and ((Test-AgentMemoryAdd $req.HttpMethod $req.Url.AbsolutePath) -or (Test-AgentNotify $req.HttpMethod $req.Url.AbsolutePath) -or (Test-AgentJobCall $req.HttpMethod $req.Url.AbsolutePath) -or (Test-AgentSearchCall $req.HttpMethod $req.Url.AbsolutePath))) { $why = ''; $fromAgent = $true }
    if ($why) { Log "refused $($req.HttpMethod) $($req.Url.AbsolutePath): $why"; Send-Json $ctx 403 @{ error = 'Not allowed from the Code agent.' }; return }
    $path = $req.Url.AbsolutePath
    $pq = $req.Url.PathAndQuery
    $m = $req.HttpMethod
    # Voice Control's bridge and Freefall are programs, not the page: three exact paths, each checked for its key there.
    if ((Test-VcCall $m $path) -and (Handle-VoiceControl $ctx $m $path)) { return }
    # Changes only from Northstar's own page: every state-changing request must carry the page's Origin, and it must
    # be the page's (Same-Origin). A request with no Origin (a script, another app) is refused too. The page's own fetch
    # POSTs always send Origin, so it keeps working. The four agent routes are exempt while their switch is on: the
    # agent's plugins send no Origin, and without the agent user set up (or with the fence off) they run as you.
    if ($m -notin 'GET', 'HEAD', 'OPTIONS' -and -not $fromAgent) {
        $o = $req.Headers['Origin']
        $ok = if ($o) { [bool](Get-DoorWord $req) -or (Same-Origin $o $req.UserHostName) } else { (Test-AgentMemoryAdd $m $path) -or (Test-AgentNotify $m $path) -or (Test-AgentJobCall $m $path) -or (Test-AgentSearchCall $m $path) }
        if (-not $ok) { Send-Json $ctx 403 @{ error = 'cross-origin request refused' }; return }
    }
    $why = Get-OwnersOnly $req $m $path
    if ($why) { Log "refused $m ${path}: not the owner, or not at this PC"; Send-Json $ctx 403 @{ error = $why }; return }
    if ($path -like '/gw/clip*' -and (Handle-Clip $ctx $m $path)) { return }
    if ($path -like '/gw/cad*' -and (Handle-Cad $ctx $m $path)) { return }
    if ($path -like '/gw/memory*' -and (Handle-Memory $ctx $m $path $fromAgent)) { return }
    if ($path -like '/gw/notify*' -and (Handle-Notify $ctx $m $path)) { return }
    if ($path -like '/gw/voice-control*' -and (Handle-VoiceControl $ctx $m $path)) { return }
    if (($path -like '/gw/search*' -or $path -in '/gw/agent/search', '/gw/agent/fetch') -and (Handle-Search $ctx $m $path)) { return }
    if ($path -like '/gw/agent/*' -and (Handle-AgentJob $ctx $m $path)) { return }
    if (($path -in @('/gw/setup', '/gw/setup/remove')) -and (Handle-Setup $ctx $m $path)) { return }
    if ($path -eq '/gw/shortcuts' -and (Handle-Shortcuts $ctx $m)) { return }
    if ($path -eq '/gw/install' -and (Handle-Install $ctx $m $path)) { return }
    if ($path -eq '/gw/uninstall' -and (Handle-Uninstall $ctx $m $path)) { return }
    if ($path -like '/gw/remote*' -and (Handle-Remote $ctx $m $path)) { return }
    if ($path -like '/gw/models*' -and ((Handle-Models $ctx $m $path) -or (Handle-Fit $ctx $m $path))) { return }
    if ($path -like '/gw/picker*' -and ((Handle-AudioPicker $ctx $m $path) -or (Handle-Picker $ctx $m $path))) { return }
    if ($path -like '/gw/code/*' -and ((Handle-CodeSettings $ctx $m $path) -or (Handle-CodeChats $ctx $m $path) -or (Handle-CodeFiles $ctx $m $path))) { return }

    if ($m -eq 'GET' -and ($path -eq '/' -or $path -eq '/index.html')) { Send-Page $ctx; return }
    if ($m -eq 'GET' -and $path -match '^/[a-z0-9-]+\.(js|css)$' -and (Test-Path -LiteralPath "$Web$($path -replace '/', '\')" -PathType Leaf)) { Send-Asset $ctx "$Web$($path -replace '/', '\')"; return }   # no-cache: a deploy is seen on the next load
    if ($m -eq 'GET' -and $path -eq '/manifest.webmanifest') {   # install name follows the brand block
        $mf = $Json.DeserializeObject([IO.File]::ReadAllText("$Web\manifest.webmanifest")); $mf['name'] = "$($Brand.appName) Studio"; $mf['short_name'] = $Brand.shortName
        Send $ctx 200 ($Utf8.GetBytes($Json.Serialize($mf))) 'application/manifest+json' 'no-cache'; return
    }
    if ($m -eq 'GET' -and $path -match '^/(apple-touch-icon\.png|icon-\d+\.png|startup-\d+x\d+\.png|favicon\.ico|icon\.svg)$') {
        Send-File $ctx "$Web$($path -replace '/', '\')" 'public, max-age=86400'; return
    }
    if ($m -eq 'GET' -and $path -eq '/gw/ui.js') { Send $ctx 200 ($Utf8.GetBytes('window.NORTHSTAR_UI = ' + (ConvertTo-Json -InputObject (Get-PageConfig) -Depth 12 -Compress) + ';')) 'text/javascript; charset=utf-8'; return }
    if ($EngineRoom -and $path -like '/gw/inside/*' -and (Handle-Inside $ctx $m $path)) { return }
    if ($path -eq '/gw/whoami') { Send-Json $ctx 200 (Who-Am-I $req); return }
    if ($path -eq '/gw/status') { Send-Json $ctx 200 (Status); return }
    if ($m -eq 'GET' -and $path -eq '/gw/health') { Send-Json $ctx 200 (Health); return }
    if ($path -eq '/gw/gallery') {
        $items = New-Object System.Collections.Generic.List[object]
        for ($i = $Gallery.Count - 1; $i -ge 0; $i--) { $items.Add($Gallery[$i]) }
        Send-Json $ctx 200 @{ items = $items.ToArray(); count = $Gallery.Count }; return
    }
    if ($m -in 'GET', 'HEAD' -and $path -like '/gw/file/*') {
        $rel = [Uri]::UnescapeDataString($path.Substring(9))
        $full = Inside $Out $rel
        if (-not $full -or $full.StartsWith($Trash + '\', [StringComparison]::OrdinalIgnoreCase)) { Send-Json $ctx 404 @{ error = 'not found' }; return }
        Send-File $ctx $full 'private, max-age=31536000, immutable'; return
    }
    if ($m -eq 'POST' -and $path -eq '/gw/delete') {
        $data = Read-Json $ctx
        $want = New-Object 'System.Collections.Generic.HashSet[string]'
        foreach ($id in @($data['ids'])) { if ($id) { [void]$want.Add([string]$id) } }
        $gone = New-Object System.Collections.Generic.List[string]
        $notes = New-Object System.Collections.Generic.List[string]
        # One pass over the archive (bulk deletes of hundreds stay fast), newest first like the page.
        for ($i = $Gallery.Count - 1; $i -ge 0 -and $want.Count; $i--) {
            $e = $Gallery[$i]; $id = [string]$e['id']
            if (-not $want.Remove($id)) { continue }
            $moved = New-Object System.Collections.Generic.List[object]
            $rels = @($e['file'], $e['thumb'], $e['mesh']) + @(if ($e['files'] -is [Collections.IDictionary]) { $e['files'].Values })   # a Model item has several files
            foreach ($rel in $rels | Where-Object { $_ } | Select-Object -Unique) {
                $full = Inside $Out $rel
                if ($full -and (Test-Path -LiteralPath $full)) {
                    $name = $rel -replace '[\\/]', '_'
                    $dest = Join-Path $Trash $name
                    Move-Item -LiteralPath $full -Destination $dest -Force
                    try { [IO.File]::SetLastWriteTime($dest, (Get-Date)) } catch {}   # trash age counts from the delete
                    $moved.Add(@{ rel = [string]$rel; trash = $name })
                }
            }
            $notes.Add($Json.Serialize(@{ at = NowMs; pos = $i; entry = $e; moved = $moved.ToArray() }))
            $Gallery.RemoveAt($i); $gone.Add($id)
        }
        if ($gone.Count) {
            Rewrite-Index
            # Deleted entries are kept beside the index so Undo / restore can put them back while the files are in the trash.
            [IO.File]::AppendAllText($DeletedIndex, (($notes -join "`r`n") + "`r`n"), $Utf8)
        }
        Send-Json $ctx 200 @{ removed = $gone.Count; ids = [string[]]$gone.ToArray() }; return
    }
    if ($m -eq 'POST' -and $path -eq '/gw/restore') {
        $data = Read-Json $ctx
        $want = New-Object 'System.Collections.Generic.HashSet[string]'
        foreach ($id in @($data['ids'])) { if ($id) { [void]$want.Add([string]$id) } }
        $back = New-Object System.Collections.Generic.List[string]
        $keep = New-Object System.Collections.Generic.List[string]
        $live = New-Object 'System.Collections.Generic.HashSet[string]'
        foreach ($g in $Gallery) { [void]$live.Add([string]$g['id']) }
        $lines = @(); if (Test-Path -LiteralPath $DeletedIndex) { $lines = [IO.File]::ReadAllLines($DeletedIndex, $Utf8) }
        # Newest note first, so restoring after a re-delete uses the latest copy; restore in original order after.
        $put = New-Object System.Collections.Generic.List[object]
        for ($k = $lines.Count - 1; $k -ge 0; $k--) {
            $line = $lines[$k]; if (-not $line.Trim()) { continue }
            $n = $null; try { $n = $Json.DeserializeObject($line) } catch { continue }
            $id = [string]$n['entry']['id']
            if (-not $want.Contains($id) -or $live.Contains($id)) { $keep.Insert(0, $line); continue }
            $ok = $true
            foreach ($mv in @($n['moved'])) {
                $src = Join-Path $Trash ([string]$mv['trash']); $dst = Inside $Out ([string]$mv['rel'])
                if (-not $dst -or -not ((Test-Path -LiteralPath $src) -or (Test-Path -LiteralPath $dst))) { $ok = $false }
            }
            if (-not $ok) { continue }   # files already pruned: the note is useless, drop it
            foreach ($mv in @($n['moved'])) {
                $src = Join-Path $Trash ([string]$mv['trash']); $dst = Inside $Out ([string]$mv['rel'])
                if ((Test-Path -LiteralPath $src) -and -not (Test-Path -LiteralPath $dst)) {
                    New-Item -ItemType Directory -Force -Path (Split-Path $dst) | Out-Null
                    Move-Item -LiteralPath $src -Destination $dst
                }
            }
            [void]$live.Add($id); [void]$want.Remove($id); $put.Add($n)
        }
        # Put each entry back where it was (by creation time), so the archive order does not change.
        foreach ($n in @($put | Sort-Object { [double]$_['entry']['created'] })) {
            $e = $n['entry']; $c = [double]$e['created']; $at = $Gallery.Count
            for ($i = 0; $i -lt $Gallery.Count; $i++) { if ([double]$Gallery[$i]['created'] -gt $c) { $at = $i; break } }
            $Gallery.Insert($at, $e); $back.Add([string]$e['id'])
        }
        if ($back.Count) { Rewrite-Index }
        if ($back.Count -or $keep.Count -ne @($lines | Where-Object { $_.Trim() }).Count) {
            [IO.File]::WriteAllLines("$DeletedIndex.tmp", [string[]]$keep.ToArray(), $Utf8); Move-Item -Force "$DeletedIndex.tmp" $DeletedIndex
        }
        Send-Json $ctx 200 @{ restored = $back.Count; ids = [string[]]$back.ToArray() }; return
    }
    if ($m -eq 'POST' -and $path -eq '/gw/use') {
        $data = Read-Json $ctx
        $engine = [string]$data['engine']; $profile = [string]$data['profile']
        Chat-Log (Caller $ctx) "gpu request: $engine $profile force=$([bool]$data['force'])"
        if ($engine -notin 'image', 'voice', 'music', 'llm', 'code', 'talk', 'freefall') { Send-Json $ctx 400 @{ error = 'unknown engine' }; return }
        if ($engine -eq 'freefall' -and -not (Vc-OwnModel)) { $engine = 'llm' }   # no model of its own: Chat's
        # The Code agent's Studio job holds the GPU (gw\agentjob.ps1): wait, or force = stop that job.
        if (AgentJob-HoldsGpu) {
            if (-not $data['force']) { Send-Json $ctx 409 @{ error = 'agent-job'; status = (Status) }; return }
            Stop-AgentJob 'the user needed the GPU for something else'
        }
        # A 3D Models mesh model holds the whole GPU (gw\mesh.ps1): wait (pages retry a 409), or force = cancel it.
        if (Mesh-HoldsGpu) {
            if (-not $data['force']) { Send-Json $ctx 409 @{ error = 'mesh-job'; status = (Status) }; return }
            $mt = Mesh-Running; [IO.File]::WriteAllText("$($mt.status_file).cancel", 'cancel'); $mt.cancelAt = Get-Date; Log "mesh $($mt.id): cancelled, the GPU was needed"
        }
        $script:Parked = $false
        if ($engine -ne 'image') { $profile = $null } elseif (-not $profile -and $Profiles.Contains('turbo')) { $profile = 'turbo' }   # no profile asked for (Upscale): setup's models have other names
        if (Send-InstallWait $ctx $engine) { return }   # its engine is still being installed (gw\install.ps1)
        if ($profile -and -not $Profiles.Contains($profile)) { Send-Json $ctx 400 @{ error = 'unknown profile' }; return }
        $st = Status
        $busySwitch = $script:Switch -and $script:Switch.stage -notin 'done', 'error'
        # Talk already runs (Chat model + voice): Talk and Chat need nothing more.
        if (-not $busySwitch -and $engine -in 'talk', 'llm' -and $st.talk_ready -and $st.engine -eq 'llm') { Send-Json $ctx 200 @{ ok = $true; ready = $true }; return }
        $toLlm = $engine -in 'llm', 'code', 'talk', 'freefall'   # Talk reloads the Chat model, so it needs no "switch away from Chat?" ask
        if ($st.llm -and -not $toLlm -and -not $data['force']) { Send-Json $ctx 409 @{ error = 'llm-busy'; status = $st }; return }
        # OpenCode is (re)starting on its own right now: both would start it. The page asks again in a moment.
        if ($engine -eq 'code' -and (Test-CodeApplying)) { Send-Json $ctx 409 @{ error = 'Still switching: the workspace is starting. Try again in a moment.' }; return }
        if ($engine -in 'llm', 'code' -and -not $busySwitch -and $st.engine -in 'llm', 'code' -and (Engine-Ready 'llm')) {
            # Chat <-> Code on the same llama-server settings: just hand it over (no reload).
            $role = if ($engine -eq 'code') { 'code' } else { 'chat' }
            $cfg = Get-LlmCfg $role; $sig = Get-LlmSig $cfg; $lst = Get-LlmState
            if ($lst -and $lst['sig'] -eq $sig -and ($role -eq 'chat' -or ($st.code -and $lst['oc'] -eq $sig))) {
                Set-LlmRole $role; $EngineCache.at = [DateTime]::MinValue
                Log "hand-off -> $role (same model)"
                Send-Json $ctx 200 @{ ok = $true; ready = $true }; return
            }
        }
        # A running job is never stopped unless the person says so (force): another engine, or another model for Chat and
        # Code, takes the GPU from it. The page waits and asks again, with a "Run now instead" button. The image engine's own
        # models don't count: it finishes its jobs before it changes model.
        if (-not $data['force'] -and ($toLlm -or $st.engine -ne $engine) -and (Gpu-Jobs $st.engine) -gt 0) { Send-Json $ctx 409 @{ error = 'media-busy'; status = $st }; return }
        if ($busySwitch) {
            if ($script:Switch.engine -eq $engine -and $script:Switch.profile -eq $profile) { Send-Json $ctx 202 @{ ok = $true; switching = $true }; return }
            Send-Json $ctx 409 @{ error = "Still switching to $($script:Switch.engine). Try again in a moment." }; return
        }
        if (-not $toLlm -and $st.engine -eq $engine -and $st.ready -and (-not $profile -or $st.profile -eq $profile)) { Send-Json $ctx 200 @{ ok = $true; ready = $true }; return }
        if ($st.engine -eq $engine -and $st.ready -and $profile) {
            $script:Switch = @{ engine = $engine; profile = $profile; stage = 'load'; started = Get-Date; proc = $null; task = $null
                                outFile = $null; error = $null; retryAt = [DateTime]::MinValue }
            Log "profile -> $profile"
        } else { Start-Switch $engine $profile }
        Send-Json $ctx 202 @{ ok = $true; switching = $true }; return
    }
    if ($m -eq 'POST' -and $path -eq '/gw/unload') {
        # Free the GPU (mode.ps1 stop), e.g. before gaming. 409 'in-use' while a job, chat answer or clip runs, unless force.
        $data = Read-Json $ctx
        Chat-Log (Caller $ctx) "gpu unload force=$([bool]$data['force'])"
        if (AgentJob-HoldsGpu) {
            if (-not $data['force']) { Send-Json $ctx 409 @{ error = 'in-use'; status = (Status) }; return }
            Stop-AgentJob 'the user freed the GPU'
        }
        if ($script:Switch -and $script:Switch.stage -notin 'done', 'error') { Send-Json $ctx 409 @{ error = "Still switching to $($script:Switch.engine). Try again in a moment." }; return }
        $st = Status
        $script:Parked = $true
        $mt = Mesh-Running   # a mesh model is not an engine mode.ps1 knows: the power button cancels it (gw\mesh.ps1)
        if ($mt -and -not $data['force']) { $script:Parked = $false; Send-Json $ctx 409 @{ error = 'in-use'; status = $st }; return }
        if ($mt -and -not $mt.cancelAt) { [IO.File]::WriteAllText("$($mt.status_file).cancel", 'cancel'); $mt.cancelAt = Get-Date; Log "mesh $($mt.id): cancelled, the GPU was unloaded" }
        if ($st.engine -eq 'off' -and -not $st.llm) { Send-Json $ctx 200 @{ ok = $true; off = $true }; return }
        if (-not $data['force'] -and ($st.busy -gt 0 -or $st.answering -gt 0 -or $st.clip)) { $script:Parked = $false; Send-Json $ctx 409 @{ error = 'in-use'; status = $st }; return }
        Start-Switch 'stop' $null
        Send-Json $ctx 202 @{ ok = $true; switching = $true }; return
    }
    if ($m -eq 'POST' -and $path -eq '/gw/upscale') {
        $data = Read-Json $ctx
        $src = Find-Entry $data['id']
        if (-not $src -or $src['kind'] -eq 'video' -or $src['kind'] -eq 'voice' -or $src['kind'] -eq 'music') { Send-Json $ctx 404 @{ error = 'image not found' }; return }
        $st = Status
        if ($st.engine -ne 'image' -or -not $st.ready) { Send-Json $ctx 409 @{ error = 'needs-image-engine' }; return }
        $repeats = [Math]::Max(1, [Math]::Min(2, [int]$(if ($data['repeats']) { $data['repeats'] } else { 1 })))
        $full = Inside $Out $src['file']
        $b64 = [Convert]::ToBase64String([IO.File]::ReadAllBytes($full))
        $mime = $Mime[[IO.Path]::GetExtension($full).ToLower()]
        $up = Upscaler-File
        $t = New-Task 'upscale' @{ source = $src; upscaler = $(if ($up) { [IO.Path]::GetFileNameWithoutExtension($up) } else { '' }) }
        $t.stage = 'upscaling'
        $body = @{ image = "data:$mime;base64,$b64"; repeats = $repeats; output_format = 'png' }
        if ($t.upscaler) { $body['upscaler'] = $t.upscaler }   # the one picked in setup (models.json ui.upscaler)
        $t.http = $Http.PostAsync("$Sd/sdcpp/v1/upscale", (JsonBody $body), $t.cts.Token)
        Send-Json $ctx 202 @{ task = $t.id }; return
    }
    if ($path -eq '/gw/voice/voices') {
        if ($m -eq 'GET') { Relay $ctx "$Voice/voices" 'GET' $null } else { Relay $ctx "$Voice/voices" 'POST' (Read-Json $ctx) }
        return
    }
    if ($m -eq 'POST' -and $path -eq '/gw/voice/delete') { Relay $ctx "$Voice/voices/delete" 'POST' (Read-Json $ctx); return }
    if ($m -eq 'POST' -and $path -eq '/gw/voice/tts') {
        if (-not (Engine-Ready 'voice')) { Send-Json $ctx 409 @{ error = 'needs-voice-engine' }; return }
        Send-Json $ctx 202 @{ task = (Start-Voice (Read-Json $ctx)).id }; return
    }
    # Talk mode (page: talk.js; gw\talk.ps1): the CPU speech server hears and can speak; your voices need the GPU one.
    if ($m -eq 'POST' -and $path -eq '/gw/talk/start') {
        if (-not (Installed)['speech']) { Send-Json $ctx 409 @{ error = 'Talk needs Voice: add it in Manage > Add or remove features.' }; return }
        Start-Speech; Send-Json $ctx 200 @{ speech = (Speech-State) }; return
    }
    if ($m -eq 'GET' -and $path -eq '/gw/talk/voices') {
        if (-not (Engine-Ready 'speech')) { Send-Json $ctx 409 @{ error = 'needs-speech' }; return }
        Talk-Speech $ctx "$Speech/voices" $null; return
    }
    if ($m -eq 'POST' -and $path -eq '/gw/talk/stt') {
        if (-not (Engine-Ready 'speech')) { Send-Json $ctx 409 @{ error = 'needs-speech' }; return }
        $wav = (Read-Json $ctx)['wav']
        if ($wav -isnot [string] -or -not $wav) { Send-Json $ctx 400 @{ error = 'no audio' }; return }
        Talk-Speech $ctx "$Speech/stt" @{ wav = $wav }; return
    }
    if ($m -eq 'POST' -and $path -eq '/gw/talk/say') { Talk-Say $ctx (Read-Json $ctx); return }
    if ($m -eq 'POST' -and $path -eq '/gw/music') {
        if (-not (Engine-Ready 'music')) { Send-Json $ctx 409 @{ error = 'needs-music-engine' }; return }
        Send-Json $ctx 202 @{ task = (Start-Music (Read-Json $ctx)).id }; return
    }
    if ($m -eq 'POST' -and $path -eq '/gw/debug') { Handle-Debug $ctx; return }
    if ($path -like '/gw/llm/*' -and (Handle-LlmStream $ctx $m $path)) { return }
    if ($path -like '/llm/*') {
        $chat = [string]$req.Headers['X-Northstar-Chat']
        if ($chat -notmatch '^c_[A-Za-z0-9]{6,40}$') { $chat = $null }
        Start-LlmProxy $ctx ($Llm + $pq.Substring(4)) $chat; return
    }
    if ($m -eq 'GET' -and $path -eq '/gw/energy') { Send-Json $ctx 200 (Energy-Summary); return }
    if ($m -eq 'GET' -and $path -eq '/gw/energy/details') {
        $range = [string]$req.QueryString['range']; if ($range -notin 'today', 'week', 'month', 'all') { $range = 'month' }
        Send-Json $ctx 200 (Energy-Details $range); return
    }
    if ($m -eq 'POST' -and $path -eq '/gw/energy/rate') {
        # Any of: price_c (cents per kWh, the whole bill's price), on (track cost at all), count ('work' or 'all').
        $d = Read-Json $ctx
        if ($d -isnot [Collections.IDictionary] -or -not ($d.ContainsKey('price_c') -or $d.ContainsKey('on') -or $d.ContainsKey('count'))) { Send-Json $ctx 400 @{ error = 'Send price_c, on or count.' }; return }
        $price = 0.0
        if ($d.ContainsKey('price_c') -and (-not [double]::TryParse([Convert]::ToString($d['price_c'], [Globalization.CultureInfo]::InvariantCulture), [Globalization.NumberStyles]::Float, [Globalization.CultureInfo]::InvariantCulture, [ref]$price) -or
            $price -lt 0 -or $price -gt 200)) { Send-Json $ctx 400 @{ error = 'The price must be a number of cents per kWh between 0 and 200.' }; return }
        if ($d.ContainsKey('on') -and $d['on'] -isnot [bool]) { Send-Json $ctx 400 @{ error = 'on must be true or false.' }; return }
        if ($d.ContainsKey('count') -and [string]$d['count'] -notin 'work', 'all') { Send-Json $ctx 400 @{ error = "count must be 'work' or 'all'." }; return }
        if ($d.ContainsKey('price_c')) { $Rate['price_c'] = $price; $Rate['updated'] = (Get-Date).ToString('yyyy-MM-dd'); $Rate['edited'] = $true }
        if ($d.ContainsKey('on')) { $Rate['enabled'] = [bool]$d['on']; $EnergySync.on = [bool]$d['on'] }
        if ($d.ContainsKey('count')) { $Rate['count'] = [string]$d['count'] }
        [IO.File]::WriteAllText($RateFile, $Json.Serialize($Rate), $Utf8)
        Log "electricity cost: $(Rate-C) c/kWh, on $($Rate['enabled']), count $($Rate['count'])"
        Send-Json $ctx 200 (Energy-Summary); return
    }
    if ($m -eq 'GET' -and $path -eq '/gw/chats') {
        # Sort the ids, then add the plain dictionaries: piping the values through Sort-Object wraps
        # them in PSObjects, which $Json.Serialize rejects ("circular reference ... PSParameterizedProperty").
        $list = New-Object System.Collections.ArrayList
        foreach ($id in @($ChatIndex.Keys | Sort-Object { -[double]$ChatIndex[$_]['updated'] })) {
            [void]$list.Add($ChatIndex[[string]$id].PSObject.BaseObject)
        }
        Send-Json $ctx 200 @{ chats = $list.ToArray() }; return
    }
    if ($m -eq 'GET' -and $path -match '^/gw/chats/(c_[A-Za-z0-9]{6,40})$') {
        $f = "$Chats\$($Matches[1]).json"
        if (-not (Test-Path -LiteralPath $f)) { Send-Json $ctx 404 @{ error = 'not found' }; return }
        Send $ctx 200 ([IO.File]::ReadAllBytes($f)) 'application/json; charset=utf-8'; return
    }
    if ($m -eq 'POST' -and $path -eq '/gw/chats/save') {
        $b = Read-Body $ctx
        $c = $null; try { $c = $Json.DeserializeObject($Utf8.GetString($b)) } catch {}
        if (-not $c -or [string]$c['id'] -notmatch '^c_[A-Za-z0-9]{6,40}$') { Send-Json $ctx 400 @{ error = 'bad chat' }; return }
        [IO.File]::WriteAllBytes("$Chats\$($c['id']).json", $b)
        $ChatIndex[[string]$c['id']] = Chat-Meta $c
        Send-Json $ctx 200 @{ ok = $true }; return
    }
    if ($m -eq 'POST' -and $path -eq '/gw/chats/delete') {
        $data = Read-Json $ctx
        foreach ($id in @($data['ids'])) {
            $id = [string]$id; if ($id -notmatch '^c_[A-Za-z0-9]{6,40}$') { continue }
            $f = "$Chats\$id.json"
            if (Test-Path -LiteralPath $f) { Move-Item -LiteralPath $f "$Chats\.trash\$id.json" -Force; try { [IO.File]::SetLastWriteTime("$Chats\.trash\$id.json", (Get-Date)) } catch {} }
            $ChatIndex.Remove($id)
        }
        Send-Json $ctx 200 @{ ok = $true }; return
    }
    if ($m -eq 'GET' -and $path -eq '/gw/code/projects') {
        # Built with a foreach statement + ArrayList: dictionaries emitted from a pipeline come out
        # PSObject-wrapped, which $Json.Serialize rejects.
        $list = New-Object System.Collections.ArrayList
        if (Test-Path $CodeRoot) {
            $dirs = @(Get-ChildItem -LiteralPath $CodeRoot -Directory -ErrorAction SilentlyContinue | Where-Object { $_.Name -notlike '.*' } |
                Sort-Object LastWriteTime -Descending)
            foreach ($d in $dirs) {
                [void]$list.Add([ordered]@{ name = [string]$d.Name; path = [string]$d.FullName; git = [bool](Test-Path -LiteralPath (Join-Path $d.FullName '.git'))
                                            modified = [long]([DateTimeOffset]$d.LastWriteTimeUtc).ToUnixTimeMilliseconds() })
            }
        }
        # port: the workspace on the tailnet (tailscale serve); localPort: the sign-in gate itself, which the page at this PC opens.
        Send-Json $ctx 200 ([ordered]@{ root = $CodeRoot; port = 8443; localPort = $CodeGate; publicHost = $PublicHost; projects = $list.ToArray() }); return
    }
    if ($m -eq 'POST' -and $path -eq '/gw/code/new') {
        $data = Read-Json $ctx
        $name = ([string]$data['name']).Trim() -replace '[^\w .\-]', '' -replace '\s+', ' '
        $name = $name.Trim(' ', '.')
        if (-not $name -or $name.Length -gt 60) { Send-Json $ctx 400 @{ error = 'Use letters, numbers, spaces, dots or dashes.' }; return }
        $dir = Join-Path $CodeRoot $name
        if (Test-Path -LiteralPath $dir) { Send-Json $ctx 409 @{ error = 'A project with that name already exists.' }; return }
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
        if (Get-Command git -ErrorAction SilentlyContinue) {
            try { Start-Process git -ArgumentList @('init', '-q') -WorkingDirectory $dir -WindowStyle Hidden -Wait } catch { Log "git init failed: $_" }
        }
        Log "code project created: $dir"
        Send-Json $ctx 200 ([ordered]@{ ok = $true; name = $name; path = [string]$dir }); return
    }
    if ($m -eq 'GET' -and $path -eq '/gw/code/models') {
        $cur = Get-LlmCfg 'code'; $chat = Get-LlmCfg 'chat'
        $list = New-Object System.Collections.ArrayList
        foreach ($x in (Get-LlmModels)) { [void]$list.Add([ordered]@{ file = $x.file; id = $x.id; name = $x.name; bytes = $x.bytes; complete = $x.complete }) }
        Send-Json $ctx 200 ([ordered]@{ models = $list.ToArray(); current = $(if ($cur.gguf) { [string](Split-Path -Leaf $cur.gguf) } else { '' }); current_name = [string]$cur.name
                                        chat = $(if ($chat.gguf) { [string](Split-Path -Leaf $chat.gguf) } else { '' }); chat_name = [string]$chat.name }); return
    }
    if ($m -eq 'POST' -and $path -eq '/gw/code/model') {
        $file = Split-Path -Leaf ([string](Read-Json $ctx)['gguf'])
        $full = Join-Path $LlmModels $file
        if (-not $file -or $file -notlike '*.gguf' -or -not (Test-Path -LiteralPath $full -PathType Leaf) -or (Test-VisionFile $full)) { Send-Json $ctx 404 @{ error = "No such model in $LlmModels." }; return }
        $now = Set-LlmModel 'code' $full
        Send-Json $ctx 200 ([ordered]@{ ok = $true; current = [string](Split-Path -Leaf $now.gguf); current_name = [string]$now.name }); return
    }
    if ($m -eq 'POST' -and $path -eq '/gw/code/upload') {
        $q = [Web.HttpUtility]::ParseQueryString($req.Url.Query)
        $dir = Project-Dir ([string]$q['project'])
        if (-not $dir) { Send-Json $ctx 404 @{ error = 'No such project.' }; return }
        $rel = ([string]$q['path']) -replace '\\', '/'
        if (-not $rel -or $rel.StartsWith('/') -or $rel -match '^[A-Za-z]:' -or $rel -match '(^|/)\.\.?(/|$)' -or $rel -match '[<>:"|?*\x00-\x1f]' -or $rel.Length -gt 400) {
            Send-Json $ctx 400 @{ error = "Bad file path: $rel" }; return
        }
        $full = Inside $dir $rel
        if (-not $full) { Send-Json $ctx 400 @{ error = "Bad file path: $rel" }; return }
        if ($req.ContentLength64 -gt $UploadMax) { Send-Json $ctx 413 @{ error = 'Files up to 2 GB.' }; return }
        $free = Get-FreeBytes $dir
        if ($free -ne $null -and $free -lt ([Math]::Max($req.ContentLength64, 0) + $DiskReserve)) { Send-Json $ctx 507 @{ error = 'Not enough free space on your computer for this file.' }; return }
        Start-Work $UploadScript @($ctx, $full, [long]$UploadMax); return
    }
    if ($m -eq 'POST' -and $path -eq '/gw/code/import') {
        $data = Read-Json $ctx
        $u = ([string]$data['url']).Trim() -replace '[?#].*$', '' -replace '^(https?://)?(www\.)?github\.com/', '' -replace '/+$', ''
        if ($u -notmatch '^([A-Za-z0-9](?:[A-Za-z0-9-]{0,38}))/([A-Za-z0-9._-]{1,100})(?:/tree/(.+))?$') {
            Send-Json $ctx 400 @{ error = 'Use owner/repo or a github.com link (optionally ending in /tree/<branch>).' }; return
        }
        $owner = $Matches[1]; $repo = $Matches[2] -replace '\.git$', ''; $branch = [string]$Matches[3]
        if ($branch -match '[^\w./-]' -or $branch -match '\.\.') { Send-Json $ctx 400 @{ error = 'That branch name is not supported.' }; return }
        $base = (([string]$data['name']).Trim() -replace '[^\w .\-]', '' -replace '\s+', ' ').Trim(' ', '.')
        if (-not $base) { $base = $repo }
        if ($base.Length -gt 60) { $base = $base.Substring(0, 60) }
        $name = $base; $n = 2
        while (Test-Path -LiteralPath (Join-Path $CodeRoot $name)) { $name = "$base-$n"; $n++ }
        $dir = Join-Path $CodeRoot $name
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
        $sync = [hashtable]::Synchronized(@{ stage = 'starting'; error = $null; bytes = 0 })
        $t = New-Task 'import' @{ sync = $sync; dir = $dir; name = $name; repo = "$owner/$repo" }
        $t.stage = 'starting'
        $t.job = Start-Work $ImportScript @($owner, $repo, $branch, $dir, $sync, [long]($Limits.importMaxMb * 1MB))
        Log "import github.com/$owner/$repo$(if ($branch) { " ($branch)" }) -> $dir"
        Send-Json $ctx 202 ([ordered]@{ task = $t.id; name = $name; path = [string]$dir }); return
    }
    if ($m -eq 'POST' -and $path -eq '/gw/task/cancel') {
        $data = Read-Json $ctx
        $t = $Tasks[[string]$data['task']]
        if (-not $t) { Send-Json $ctx 404 @{ error = 'unknown task' }; return }
        if ($t.kind -notin 'upscale', 'voice', 'music') { Send-Json $ctx 400 @{ error = "a $($t.kind) task is cancelled elsewhere" }; return }
        if ($t.status -eq 'running') { Cancel-Task $t }
        Send-Json $ctx 200 @{ ok = $true; status = $t.status }; return
    }
    if ($m -eq 'GET' -and $path -like '/gw/task/*') {
        $t = $Tasks[$path.Substring(9)]
        if (-not $t) { Send-Json $ctx 404 @{ error = 'unknown task' }; return }
        Send-Json $ctx 200 ([ordered]@{ id = $t.id; kind = $t.kind; status = $t.status; stage = $t.stage; progress = $t.progress
            elapsed = [int](((Get-Date) - $t.started).TotalSeconds); entry = $t.entry; error = $t.error
            pct = $t.pct; entries = $t.entries; title = $(if ($t.kind -in 'clip', 'cad') { [string]$t.prompt } else { $null }) }); return
    }
    if ($path -like '/sdcpp/*' -or $path -like '/v1/*' -or $path -like '/sdapi/*') { Proxy $ctx $pq; return }
    Send-Json $ctx 404 @{ error = 'not found' }
}
