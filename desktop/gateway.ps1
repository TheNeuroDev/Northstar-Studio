# C:\Northstar\Engine\gateway.ps1 - always-on front door for Northstar Studio (images, edits, upscales, video, voice, music).
# Video is an experimental placeholder.
#
# Listens on port 1240 (or on 1241 behind the front door: gw\door.ps1) and only answers requests from this PC (tailscale serve and the laptop's
# SSH tunnel both arrive from 127.0.0.1). It:
#   - serves the studio page from C:\Northstar\Engine\web
#   - passes /sdcpp/*, /v1/*, /sdapi/* through to sd-server (127.0.0.1:1234)
#   - switches the GPU between engines (mode.ps1) and the image engine between model profiles
#   - runs slow work (upscale, voice, music) as background tasks the page polls
#   - saves everything to the Studio folder (C:\Northstar\Studio; + thumbnails/posters and a line in gallery.jsonl)
# Runs at boot as the scheduled task "Northstar Gateway". Log: C:\Northstar\Engine\logs\gateway.log
#
# Page-facing API (all JSON):
#   GET  /gw/status                      engine, profile, readiness, switching progress
#   POST /gw/use      {engine, profile, force}   switch engine/profile (async; watch /gw/status); engine 'talk' = Chat + voice
#   POST /gw/unload   {force}                    stop every GPU engine (async; 409 in-use while work runs, unless force)
#   GET  /gw/gallery                     archive, newest first
#   GET  /gw/file/<path>                 archive file (supports Range for video/audio)
#   POST /gw/delete   {ids}              move to <Studio>\.trash (emptied after 30 days)
#   POST /gw/restore  {ids}              put deleted items back from the trash (Undo)
#   POST /gw/upscale  {id, repeats}      -> {task}
#   POST /gw/voice/tts {text, voice, temperature} -> {task}
#   GET  /gw/voice/voices, POST /gw/voice/voices {name, wav}, POST /gw/voice/delete {name}
#   POST /gw/talk/start -> {speech}                     Talk mode: start the CPU speech server (gw\talk.ps1)
#   GET  /gw/talk/voices -> {kokoro, cloned, fallback, stt, tts}   Talk's voice list
#   POST /gw/talk/stt {wav} -> {text, seconds, ms}       Talk mode: speech-to-text (speech server, CPU)
#   POST /gw/talk/say {text, voice} -> {wav, sr, seconds, ms, engine, fallback}   one sentence of speech, answered at
#        once: Chatterbox (GPU) for your voices when it is loaded and free, else Kokoro (CPU) stands in
#   POST /gw/music    {prompt, lyrics, duration, instrumental, auto_lyrics, seed} -> {task}
#   POST /gw/clip     {upload, count, style, ratio, min?, max?} -> {task}   uploaded video -> short clips (min/max: clip length range, s) (gw\clip.ps1; needs engine llm)
#   POST /gw/clip/cancel {task}
#   POST /gw/cad      {prompt, from?, params?, tries?, limit?, write?, think?, check?} -> {task}   Studio > 3D Models: CAD part (gw\cad.ps1; a prompt needs engine llm), or {mesh: id, prompt, image?, size?} for a mesh model (gw\mesh.ps1; frees the GPU)
#   POST /gw/cad/cancel {task}
#   GET  /gw/health                 is Northstar OK? errors, disk, leftovers (gw\health.ps1)
#   GET  /gw/whoami                 {who: owner|tailnet|other|unknown, login, limited}   who this device is to Northstar (gw\agentguard.ps1)
#   POST /gw/task/cancel {task}     upscale, voice or music: stop waiting, save nothing
#   GET  /gw/task/<id>                   {status: running|done|failed, stage, progress, pct, elapsed, entry, entries, error}
#   GET  /gw/chats, GET /gw/chats/<id>, POST /gw/chats/save {id, ...}, POST /gw/chats/delete {ids}
#   GET  /gw/notify, POST /gw/notify {on, server, topic, details, quiet, types} | newtopic | test | send {text}   phone pings via ntfy (gw\notify.ps1)
#   POST /gw/agent/job {session, mode, prompt, note, options} | /gw/agent/job/cancel   the Code agent's Studio jobs (gw\agentjob.ps1)
#   GET/POST /gw/search, GET /gw/search/status, POST /gw/search/query {q} | fetch {url} | stop, POST /gw/agent/search | /gw/agent/fetch
#        Private web search, off by default: SearXNG and Tor through tools\search_helper.py (gw\search.ps1)
#   GET  /gw/memory, POST /gw/memory/add {text, topic} | edit {id, text, topic} | delete {ids} | restore {items} | enabled {on} | auto {on}   memory shared by Chat + Code (gw\memory.ps1)
#   GET  /gw/code/projects, POST /gw/code/new {name}      Northstar Code thread folders ($CodeRoot, paths.json)
#   GET/POST /gw/code/profile {text}   the user's own agent profile (config\agent-profile.md)
#   GET  /gw/code/settings, POST /gw/code/settings {websearch, webfetch, webfetch_ask, bash, github, habits, bigjobs, loopguard, loop_reads, loop_compactions, mcp_share, freshsummary, aboutpc, pastchats, mcp, mcp_add, mcp_remove, skill_save, skill_delete}, POST /gw/code/settings/apply, GET /gw/code/skill?name=   agent permissions + MCP add-ons + skills (gw\code.ps1)
#   GET  /gw/code/models, POST /gw/code/model {gguf}     coding model (C:\Northstar\Engine\config\code-model.json; next Code load)
#   GET  /gw/models, POST /gw/models/download|cancel|upload|rename|delete|engine-delete|use   models + storage, the Manage sheet (gw\models.ps1)
#   POST /gw/models/note             "OK" to what the page said about a changed engine (northstar.json engineNote; gw\models.ps1)
#   GET  /gw/models/fit?use=, POST /gw/models/fit/install|catalog, GET /gw/models/hf?repo=   picks for this PC from llmfit (gw\fit.ps1)
#   GET  /gw/picker?feature=image, POST /gw/picker/install {id} | skip {feature, skip}   Studio model picks searched live (gw\picker.ps1)
#   GET  /gw/picker?feature=music|voice, POST /gw/picker/install-audio {id, language}   Music and Voice picks (gw\picker-audio.ps1)
#   GET  /gw/setup, POST /gw/setup {done, appName, accent, density, startView, ctx, cpu_moe}, POST /gw/setup/remove {key}   the welcome screen; remove removes an optional part (gw\setup.ps1)
#   POST /gw/install {key, do: add|skip}   parts still being installed; how far they are: /gw/status install (gw\install.ps1)
#   GET  /gw/shortcuts, POST /gw/shortcuts {desktop, start}   this computer's icons on the Desktop and in the Start menu, its own user only (gw\setup.ps1)
#   GET  /gw/uninstall, POST /gw/uninstall {confirm: 'REMOVE'}   Settings > Uninstall Northstar, this PC's own user only; 410 while the new Settings is on (gw\setup.ps1)
#   POST /gw/code/upload?project=<name>&path=<relative>    raw body streamed into the project (<= 2 GB)
#   POST /gw/code/import {url, name}  -> {task}            public GitHub repo (zip) into a new project
#   GET  /gw/voice-control, POST /gw/voice-control/key {remove?}, /settings {phoneCheck?, thinking?, model?}, GET /gw/voice-control/models   Code > Voice Control (gw\voicecontrol.ps1)
#   POST /gw/voice-control/hello, GET /gw/voice-control/v1/models, POST /gw/voice-control/v1/chat/completions   its bridge and Freefall, with their key
#   GET  /gw/code/tree|raw|zip|all, POST /gw/code/delete   Artifacts / Preview / Settings (gw\code.ps1)
#   POST /gw/code/save {project, path, text, m}   Preview > Edit: change an existing text file (409 if it changed since m)
#   GET  /gw/energy                     electricity: power now, rate, cost today/week/month/all time
#   GET  /gw/energy/details?range=today|week|month|all   cost per Studio item, per Chat thread, other
#   POST /gw/energy/rate {price_c?, on?, count?}          cents per kWh, on/off, 'work'|'all' (C:\Northstar\Engine\config\electricity.json)
#   *    /llm/*                          streamed straight through to llama-server (127.0.0.1:8099),
#                                        on a background runspace so a long answer never blocks the gateway
# Header X-Northstar-Meta (JSON) on /sdcpp/v1/img_gen|vid_gen: {model, mode, parent} stored with the result.
#   POST /gw/llm/start?id=, GET /gw/llm/stream/<id>?from=N, POST /gw/llm/stop {id}   resumable Chat answers (gw\llmstream.ps1)
# Header X-Northstar-Chat (chat id) on /llm/* and /gw/llm/start lets the cost tracker charge that answer to its Chat thread.

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
# The Northstar folder is wherever this file lives (C:\Northstar\Engine unless you deploy elsewhere: desktopRoot in northstar.config.json).
$Root   = $PSScriptRoot
if (-not $Root) { throw 'Start gateway.ps1 with -File so it knows its own folder.' }
# Anything that stops the start-up below (a port in use, a drive that isn't there yet) says so in the log.
trap { try { New-Item -ItemType Directory -Force "$Root\logs" | Out-Null; Add-Content -LiteralPath "$Root\logs\gateway.log" -Value "$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss') the gateway failed and stopped: $_ ($($_.InvocationInfo.ScriptName):$($_.InvocationInfo.ScriptLineNumber))" -Encoding UTF8 } catch {}; break }
$Port   = 1240
. "$Root\gw\door.ps1"   # the front door: northstar.exe on $Port with this gateway behind it, when config\engine-room.json says so
Enter-Door $Port
$env:NORTHSTAR_ROOT = $Root   # passed down to mode.ps1, the sign-in gate, the clip and voice engines
$Web    = "$Root\web"
# A file still streaming in.
$UploadPartial = '\.northstar-upload$'
. "$Root\llm-config.ps1"   # Chat / Code models (C:\Northstar\Engine\config\chat-model.json, code-model.json) + Get-NorthstarPaths
$NorthstarPaths = Get-NorthstarPaths   # C:\Northstar\Engine\config\paths.json: where Code, Studio and Chats live
$NorthstarCfg = Get-NorthstarCfg       # C:\Northstar\Engine\config\northstar.json: your public tailnet name etc. (see config\northstar.example.json)
$Limits = Get-NorthstarLimits $NorthstarCfg   # the size/stall limits below, all changeable in northstar.json
$BodyMax = [long]($Limits.bodyMaxMb * 1MB)    # biggest request body the gateway buffers for a JSON route (gw\http.ps1 Begin-Request)
# The app's name (brand block in C:\Northstar\Engine\config\northstar.json): page title, install name, toasts, download file names.
$Brand = [ordered]@{ appName = 'Northstar'; shortName = 'Northstar'; slug = 'northstar'; accent = ''; density = '' }   # accent: '#rrggbb', '' = the built-in colors; density: '' (spacious), 'moderate' or 'tight'
if ($NorthstarCfg.ContainsKey('brand') -and $NorthstarCfg['brand']) { $b = $NorthstarCfg['brand']; foreach ($k in @($Brand.Keys)) { if ($b.ContainsKey($k) -and $b[$k]) { $Brand[$k] = [string]$b[$k] } } }
$PublicHost = [string]$NorthstarCfg['publicHost']   # e.g. your-desktop.your-tailnet.ts.net
$OriginOk = '^https?://(' + $(if ($PublicHost) { [regex]::Escape($PublicHost) + '|' } else { '' }) + '127\.0\.0\.1|localhost)(:\d+)?$'
$Out    = $NorthstarPaths.studio
$Thumbs = "$Out\.thumbs"
$Trash  = "$Out\.trash"
$Index  = "$Out\gallery.jsonl"
$DeletedIndex = "$Out\deleted.jsonl"   # notes for Undo / restore of trashed archive items (pruned with the trash)
$LogDir = "$Root\logs"
$Sd     = 'http://127.0.0.1:1234'
$Voice  = 'http://127.0.0.1:8002'
$Speech = 'http://127.0.0.1:8003'   # Talk's CPU speech server: hearing + the Kokoro voice (gw\talk.ps1)
$Music  = 'http://127.0.0.1:8001'
$Llm    = 'http://127.0.0.1:8099'
$Code   = 'http://127.0.0.1:4096'
$CodeGate = 4097   # Code's sign-in gate (mode.ps1 $GatePort); the page at this PC opens the workspace there
$Chats  = $NorthstarPaths.chats
$CodeRoot = $NorthstarPaths.code
$UploadMax = 2GB   # per file, /gw/code/upload

# Image-engine model profiles: sd-server recipe + component files (relative to C:\Northstar\Engine\image-models).
# They come from C:\Northstar\Engine\config\models.json (copy desktop\config\models.example.json and edit it for the models you
# chose: docs/INSTALL-MODELS.md). The page gets its picker, labels and step ranges from the same file (the optional
# "ui" block) through /gw/ui.js; without a "ui" block they are built from the profiles.
$ModelsCfg = Get-ModelsCfg
$Profiles = $ModelsCfg.profiles

# What the page needs to know about your image models (part of /gw/ui.js: Get-PageConfig in gw\setup.ps1). Also called
# below, before the gw\*.ps1 files are loaded, so it can't use anything from them. Built from the profiles, then overridden by
# the optional "ui" block of models.json. Profiles named 'edit' and 'video', and profiles with a "feature" other than
# image (setup's edit picks: gw\picker.ps1), are not offered in the image picker. editModels: the edit profiles, for
# Edit's switch; upscaler: the upscale_models file Upscale uses (ui.upscaler).
function Get-UiConfig {
    $labels = [ordered]@{}; $picker = New-Object System.Collections.Generic.List[object]; $steps = [ordered]@{}; $edits = New-Object System.Collections.Generic.List[object]
    foreach ($k in $Profiles.Keys) {
        $labels[$k] = [string]$Profiles[$k].label; $feat = [string]$Profiles[$k].feature
        if ($k -notin 'edit', 'video' -and (-not $feat -or $feat -eq 'image')) { $picker.Add(@($k, $labels[$k], '')); $steps[$k] = @(4, 60, 20, '') }
        if ($feat -eq 'edit') { $edits.Add(@($k, $labels[$k])); $steps[$k] = @(4, 60, 20, '') }
    }
    $r = [ordered]@{ labels = $labels; picker = $picker; steps = $steps; alias = [ordered]@{}; sampler = [ordered]@{}; sizeMp = [ordered]@{}
                     engines = [ordered]@{}; defaultModel = ''; editProfile = ''; fallbackProfile = ''; preloadProfile = ''; editModels = $edits; upscaler = '' }
    $u = $ModelsCfg.ui
    if ($u) {
        foreach ($k in 'labels', 'steps', 'alias', 'sampler', 'sizeMp', 'engines') {
            if ($u.Contains($k) -and $u[$k]) { foreach ($kk in $u[$k].Keys) { $r[$k][$kk] = $u[$k][$kk] } }
        }
        if ($u.Contains('picker') -and $u['picker']) {
            # Windows PowerShell 5.1 unrolls a one-row array of arrays when it reads JSON: put the row back together.
            $rows = @($u['picker']); if ($rows.Count -and $rows[0] -isnot [array]) { $rows = , $rows }
            $picker.Clear(); foreach ($row in $rows) { $picker.Add(@($row)) }
        }
        foreach ($k in 'defaultModel', 'editProfile', 'fallbackProfile', 'preloadProfile', 'upscaler') { if ($u.Contains($k) -and $u[$k]) { $r[$k] = [string]$u[$k] } }
    }
    $first = if ($picker.Count) { [string]$picker[0][0] } else { '' }
    if (-not $r.defaultModel) { $r.defaultModel = $first }
    if (-not $r.editProfile) { $r.editProfile = if ($edits.Count) { [string]$edits[$edits.Count - 1][0] } else { $first } }
    if (-not $r.fallbackProfile) { $r.fallbackProfile = $first }
    if (-not $r.labels.Contains('edit') -and $r.labels.Contains($r.editProfile)) { $r.labels['edit'] = $r.labels[$r.editProfile] }
    $r.brand = $Brand
    $r.parts = [ordered]@{}; if ($InstallSizes) { foreach ($k in $InstallParts.Keys) { $r.parts[$k] = [long]$InstallSizes[$k][0] } }   # what each part downloads, for the buttons that add one
    $r.video = if ($Profiles.Contains('video') -and $Profiles['video'].video) { $Profiles['video'].video } else { $null }   # fps, inputs, res (gw\picker.ps1)
    return $r
}
$EditProfile = (Get-UiConfig).editProfile   # the profile Edit runs on (models.json ui.editProfile)
$EngineTimeout = @{ image = 240; voice = 240; music = 600; llm = 300; freefall = 300; code = 360; talk = 540 }   # seconds to become ready

foreach ($d in $Web, $Out, $Thumbs, $Trash, $LogDir, $Chats, "$Chats\.trash") { New-Item -ItemType Directory -Force -Path $d | Out-Null }
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Net.Http
Add-Type -AssemblyName System.Web.Extensions
Add-Type -AssemblyName System.Web

$Utf8 = New-Object System.Text.UTF8Encoding($false)
$Json = New-Object System.Web.Script.Serialization.JavaScriptSerializer
$Json.MaxJsonLength = [int]::MaxValue
$Json.RecursionLimit = 256

# .NET Framework allows only 2 connections per host by default, and a background call (upscale, model
# load) waiting behind proxied page requests can then hang forever. Also skip the 100-continue handshake.
[Net.ServicePointManager]::DefaultConnectionLimit = 64
[Net.ServicePointManager]::Expect100Continue = $false
$Http = New-Object System.Net.Http.HttpClient        # proxy + long background calls
$Http.Timeout = [TimeSpan]::FromMinutes(30)
$Http.DefaultRequestHeaders.ConnectionClose = $true  # fresh localhost connection per call; no stale keep-alives
$Page = New-Object System.Net.Http.HttpClient        # Proxy/Relay: the page is waiting and the main loop is blocked
$Page.Timeout = [TimeSpan]::FromSeconds(30)
$Quick = New-Object System.Net.Http.HttpClient       # readiness checks
$Quick.Timeout = [TimeSpan]::FromSeconds(2)

$LogLines = 0
# A log holds no text of yours: no chats, prompts, lyrics or file contents. Windows repeats them in its errors: a text that isn't
# JSON comes back whole behind the place where reading stopped ("... (12): {the whole chat}"), a wrong value in quotes.
function Log-Text($msg) {
    $t = ([string]$msg) -replace '(?s)\((\d+)\): .*$', '($1)' -replace '(?s)JSON primitive: .*$', 'JSON primitive' -replace '(?s)"[^"]{60,}"', '"..."' -replace '(?s)convert value ".*?" to', 'convert a value to' -replace '[\x00-\x1f\x7f]+', ' '
    return $t.Substring(0, [Math]::Min(400, $t.Length))
}
function Log($msg) {
    try { [IO.File]::AppendAllText("$LogDir\gateway.log", "$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss') $(Log-Text $msg)`r`n", $Utf8) } catch {}
    if ((++$script:LogLines % 500) -eq 0 -and (Get-Command Rotate-Log -ErrorAction SilentlyContinue)) { Rotate-Log "$LogDir\gateway.log" }   # gw\health.ps1
}
if ($ModelsCfg.error) { Log "models: $($ModelsCfg.error)" }
function NowMs { [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() }
function NewId($prefix) { "$prefix" + '_' + [Guid]::NewGuid().ToString('N').Substring(0, 12) }
function JsonBody($obj) {
    $c = New-Object System.Net.Http.StringContent($Json.Serialize($obj), $Utf8, 'application/json')
    return $c
}

. "$Root\gw\gallery.ps1"

. "$Root\gw\engines.ps1"

. "$Root\gw\tasks.ps1"
if (-not (Engine-Running).music) { Clear-MusicLeftovers }   # after a power cut, say

. "$Root\gw\http.ps1"

. "$Root\gw\routes.ps1"
. "$Root\gw\talk.ps1"     # Talk mode: the CPU speech server and which voice speaks (Kokoro fallback)

# ---------------- chats (C:\Northstar\Chats\<id>.json, written by the page) ----------------
function Chat-Meta($c) {
    $msgs = @(if ($c['messages']) { $c['messages'] })   # @($null) would count as 1 message
    $first = ''
    foreach ($mm in $msgs) { if ($mm -and $mm['role'] -eq 'user') { $first = [string]$mm['text']; break } }
    if ($first.Length -gt 120) { $first = $first.Substring(0, 120) }
    return [ordered]@{ id = [string]$c['id']; title = [string]$c['title']; created = $c['created']; updated = $c['updated']
                       count = $msgs.Count; preview = $first }
}
$ChatIndex = @{}
foreach ($f in (Get-ChildItem -LiteralPath $Chats -Filter 'c_*.json' -File -ErrorAction SilentlyContinue)) {
    try { $c = $Json.DeserializeObject([IO.File]::ReadAllText($f.FullName, $Utf8)); $ChatIndex[[string]$c['id']] = Chat-Meta $c } catch { Log "bad chat file $($f.Name): $_" }
}
# A chat's row, for Cost details. With the front door's store in use, its file says whether it changed.
$ChatAt = @{}
function Chat-Row($id) {
    if ($DataNew -and $id -match '^c_[A-Za-z0-9]{6,40}$') {
        $f = Get-Item -LiteralPath "$Chats\$id.json" -ErrorAction SilentlyContinue
        if (-not $f) { $ChatIndex.Remove($id) }
        elseif ($ChatAt[$id] -ne $f.LastWriteTimeUtc.Ticks) { try { $ChatIndex[$id] = Chat-Meta $Json.DeserializeObject([IO.File]::ReadAllText($f.FullName, $Utf8)); $ChatAt[$id] = $f.LastWriteTimeUtc.Ticks } catch {} }
    }
    return $ChatIndex[$id]
}

# ---------------- /llm/* streaming proxy ----------------
# Runs on a small runspace pool: chat answers stream for a minute or more, and the main loop must keep
# serving status, archive and media while they do. A caller that hangs up does NOT stop the model (write errors
# are ignored, see IgnoreWriteExceptions): the page's answers go through gw\llmstream.ps1, which has a real stop.
$LlmPool = [RunspaceFactory]::CreateRunspacePool(1, 6)
$LlmPool.Open()
$LlmJobs = New-Object System.Collections.ArrayList
$LlmScript = {
    param($ctx, $target, $max, $extra)   # $extra: JSON put at the start of the body ('"key":value,'), or empty; $max: biggest request body (northstar.json bodyMaxMb); a runspace sees only its arguments
    $res = $ctx.Response; $client = $null; $up = $null
    try {
        $req = $ctx.Request
        $client = New-Object System.Net.Http.HttpClient
        $client.Timeout = [TimeSpan]::FromHours(3)
        $msg = New-Object System.Net.Http.HttpRequestMessage((New-Object System.Net.Http.HttpMethod($req.HttpMethod)), $target)
        if ($req.HasEntityBody) {
            # Capped so one huge request can't exhaust the gateway's memory (limit: northstar.json bodyMaxMb).
            if ($req.ContentLength64 -gt $max) {
                $res.StatusCode = 413; $res.ContentType = 'application/json; charset=utf-8'
                $eb = [Text.Encoding]::UTF8.GetBytes('{"error":"That request is too big."}')
                $res.ContentLength64 = $eb.Length; $res.OutputStream.Write($eb, 0, $eb.Length); return
            }
            $ms = New-Object IO.MemoryStream; $cbuf = New-Object byte[] 262144; $total = [long]0
            while (($n = $req.InputStream.Read($cbuf, 0, $cbuf.Length)) -gt 0) {
                $total += $n
                if ($total -gt $max) { $res.StatusCode = 413; $eb = [Text.Encoding]::UTF8.GetBytes('{"error":"That request is too big."}'); $res.ContentType = 'application/json; charset=utf-8'; $res.OutputStream.Write($eb, 0, $eb.Length); return }   # no length given, or a wrong one
                $ms.Write($cbuf, 0, $n)
            }
            $body = $ms.ToArray()
            if ($extra -and $body.Length -gt 2 -and $body[0] -eq 123 -and $body[1] -ne 125) {
                $pre = [Text.Encoding]::UTF8.GetBytes('{' + $extra); $b2 = New-Object byte[] ($pre.Length + $body.Length - 1)
                [Array]::Copy($pre, $b2, $pre.Length); [Array]::Copy($body, 1, $b2, $pre.Length, $body.Length - 1); $body = $b2
            }
            $msg.Content = New-Object System.Net.Http.ByteArrayContent(, $body)
            $ct = if ($req.ContentType) { $req.ContentType } else { 'application/json' }
            $msg.Content.Headers.ContentType = [System.Net.Http.Headers.MediaTypeHeaderValue]::Parse($ct)
        }
        $r = $client.SendAsync($msg, [System.Net.Http.HttpCompletionOption]::ResponseHeadersRead).Result
        $res.StatusCode = [int]$r.StatusCode
        $res.ContentType = $(if ($r.Content.Headers.ContentType) { $r.Content.Headers.ContentType.ToString() } else { 'application/json' })
        $res.Headers['Cache-Control'] = 'no-store'
        $res.Headers['X-Accel-Buffering'] = 'no'
        $res.SendChunked = $true
        $up = $r.Content.ReadAsStreamAsync().Result
        $buf = New-Object byte[] 8192
        while (($n = $up.Read($buf, 0, $buf.Length)) -gt 0) {
            # A client that stops reading (phone slept, tab closed mid-answer) is cut off after 2 minutes, so it
            # cannot hold one of the pool's slots for good (same pattern as $FileScript in gw\http.ps1).
            if (-not $res.OutputStream.WriteAsync($buf, 0, $n).Wait(120000)) { $res.Abort(); $res = $null; break }
            $res.OutputStream.Flush()
        }
    } catch {
        try {
            $b = [Text.Encoding]::UTF8.GetBytes('{"error":"The chat model is not running."}')
            $res.StatusCode = 503; $res.ContentType = 'application/json'; $res.OutputStream.Write($b, 0, $b.Length)
        } catch {}
    } finally {
        if ($up) { try { $up.Dispose() } catch {} }
        if ($client) { $client.Dispose() }
        try { $res.Close() } catch {}
    }
}
function Start-LlmProxy($ctx, $target, $chat, $extra = '') {
    $ps = [PowerShell]::Create()
    $ps.RunspacePool = $LlmPool
    [void]$ps.AddScript($LlmScript).AddArgument($ctx).AddArgument($target).AddArgument($BodyMax).AddArgument($extra)
    [void]$LlmJobs.Add(@{ ps = $ps; handle = $ps.BeginInvoke(); chat = $chat })
}
# Chat: answers that survive a dropped connection.
. "$Root\gw\llmstream.ps1"
# Studio > Clip: an uploaded video -> short clips with autoclip (C:\Northstar\Engine\clip, tools\setup-clip.ps1).
. "$Root\gw\clip.ps1"
# Studio > 3D Models: CAD parts (CadQuery in C:\Northstar\Engine\cad, tools\setup-cad.ps1; scripts written by the Chat model).
. "$Root\gw\cad.ps1"
# Studio > 3D Models: mesh models you set up yourself (C:\Northstar\Engine\config\mesh-models.json, tools\mesh_run.py).
. "$Root\gw\mesh.ps1"
# Chat memory: notes to remember across chats (GET/POST /gw/memory*).
. "$Root\gw\memory.ps1"
# Phone pings through ntfy (GET/POST /gw/notify*).
. "$Root\gw\notify.ps1"
# Health check (GET /gw/health) and log rotation.
. "$Root\gw\health.ps1"
# Code: uploads and GitHub imports (background runspaces).
. "$Root\gw\code.ps1"
. "$Root\gw\models.ps1"   # models + storage: list, download, upload, rename, delete, use (the Manage sheet)
. "$Root\gw\fit.ps1"      # model picks for this PC's hardware (llmfit) + a Hugging Face repo's GGUF files
. "$Root\gw\picker.ps1"   # Studio model picks searched live (setup's Your Studio step)
. "$Root\gw\picker-audio.ps1"   # Music and Voice picks: their engine's own models (after picker.ps1)
. "$Root\gw\install.ps1"  # what is still being installed (before setup.ps1, which shows it)
. "$Root\gw\setup.ps1"    # first start: the welcome screen's checks and settings
. "$Root\gw\remote.ps1"   # optional phone and laptop access: the welcome screen's Tailscale card
. "$Root\gw\agentguard.ps1"
# Code > Voice Control: Freefall on your laptop, thinking with this PC's model.
. "$Root\gw\voicecontrol.ps1"
# The Code agent's Studio jobs: park the code model, run the job, load the code model, wake the agent.
. "$Root\gw\agentjob.ps1"
# Private web search (off by default): Chat's searches and the Code agent's web_search / web_fetch tools.
. "$Root\gw\search.ps1"

function Reap-LlmJobs {
    for ($i = $LlmJobs.Count - 1; $i -ge 0; $i--) {
        $j = $LlmJobs[$i]
        if ($j.handle.IsCompleted) {
            try { [void]$j.ps.EndInvoke($j.handle) } catch {}; $j.ps.Dispose(); $LlmJobs.RemoveAt($i)
            if ($j.chat) { $RecentChats[[string]$j.chat] = NowMs }
        }
    }
}

# Electricity cost tracker (power sampler, ledger, /gw/energy data).
. "$Root\gw\energy.ps1"

# Deleted media and chats stay in .trash for 30 days, then go for good. Runs at start and once a day.
function Prune-Trash {
    if ($DataNew) { return }   # the front door does it
    $cut = (Get-Date).AddDays(-30); $n = 0; $bytes = 0L
    foreach ($d in $Trash, "$Chats\.trash") {
        foreach ($f in @(Get-ChildItem -LiteralPath $d -File -Recurse -Force -ErrorAction SilentlyContinue | Where-Object { $_.LastWriteTime -lt $cut })) {
            try { $len = $f.Length; Remove-Item -LiteralPath $f.FullName -Force -ErrorAction Stop; $n++; $bytes += $len } catch {}
        }
    }
    if ($n) { Log "trash: removed $n items older than 30 days ($([Math]::Round($bytes / 1MB)) MB)" }
    # Drop restore notes as old as the trash files they point to.
    if (Test-Path -LiteralPath $DeletedIndex) {
        $cutMs = [DateTimeOffset]::new($cut).ToUnixTimeMilliseconds()
        $all = [IO.File]::ReadAllLines($DeletedIndex, $Utf8)
        $keep = @(foreach ($l in $all) { if (-not $l.Trim()) { continue }; try { if ([double]$Json.DeserializeObject($l)['at'] -ge $cutMs) { $l } } catch {} })
        if ($keep.Count -ne $all.Count) { [IO.File]::WriteAllLines("$DeletedIndex.tmp", [string[]]$keep, $Utf8); Move-Item -Force "$DeletedIndex.tmp" $DeletedIndex }
    }
}
if ($EngineRoom) { . "$Root\gw\engineroom.ps1" }   # the front door runs the engines: last, because it takes the place of functions above
try { Move-FromMagnitude } catch { Log "moving to llama.cpp: $_" }
try { Prune-Trash } catch { Log "trash prune error: $_" }
$nextPrune = (Get-Date).AddDays(1)

# ---------------- main loop ----------------
$listener = New-Object System.Net.HttpListener
$listener.Prefixes.Add($(if ($BehindDoor) { "http://127.0.0.1:$BehindDoor/" } else { "http://+:$Port/" }))   # by itself: any Host header; non-local callers are refused in Handle
$listener.IgnoreWriteExceptions = $true
$listener.Start()
Log "gateway listening on $(if ($BehindDoor) { "$BehindDoor, behind the front door" } else { $Port }) ($($Gallery.Count) saved items)"
try { if ((Installed)['code']) { Update-OcModels } } catch { Log "model list for Code: $_" }   # models copied in or removed while the gateway was off
$task = $listener.GetContextAsync()
$nextPoll = Get-Date
# Every device shares this one loop, so anything that holds it up stalls every page. Log what did, to find it.
$Lap = [Diagnostics.Stopwatch]::StartNew()
function Lap-Check($what) { if ($Lap.ElapsedMilliseconds -ge 1500) { Log "slow: $what took $($Lap.ElapsedMilliseconds) ms (every page waited)" }; $Lap.Restart() }
while ($listener.IsListening) {
    # One request that Windows could not hand over is logged and passed by: it may not end the gateway and all that runs in it.
    $came = $false; try { $came = $task.Wait($(if ($Waits.Count) { 25 } else { 250 })) } catch { Log "a request could not be taken: $_"; Start-Sleep -Milliseconds 200; $task = $listener.GetContextAsync() }
    if ($came) {
        $ctx = $task.Result
        $task = $listener.GetContextAsync()
        $Lap.Restart()
        try { Begin-Request $ctx } catch {
            Log "error on $($ctx.Request.HttpMethod) $($ctx.Request.Url.AbsolutePath): $_"   # without what stands behind the "?": names of projects and files
            try { Send-Json $ctx 500 @{ error = "$_" } } catch {}
        }
        Lap-Check "request $($ctx.Request.HttpMethod) $($ctx.Request.Url.AbsolutePath)"
    }
    $Lap.Restart(); try { Tick-Switch } catch { Log "switch error: $_"; if ($script:Switch) { $script:Switch.stage = 'error'; $script:Switch.error = "$_" } }; Lap-Check 'Tick-Switch'
    if ($EngineRoom) { try { Tick-Holds } catch { Log "engine room: $_" } }
    try { Tick-Install } catch { Log "install error: $_" }; Lap-Check 'Tick-Install'
    try { Tick-Tasks } catch { Log "task error: $_" }; Lap-Check 'Tick-Tasks'
    try { Tick-Energy } catch { Log "energy error: $_" }; Lap-Check 'Tick-Energy'
    try { Tick-Notify } catch { Log "notify error: $_" }; Lap-Check 'Tick-Notify'
    if ($AgentJobs.Count) { try { Tick-AgentJob } catch { AgentJob-Error "$_" }; Lap-Check 'Tick-AgentJob' }
    if ($CodeApplyAgain) { try { Tick-CodeApply } catch { Log "code apply error: $_"; $script:CodeApplyAgain = $false } }
    if ($LlmJobs.Count) { try { Reap-LlmJobs } catch { Log "llm proxy error: $_" } }
    if ($FileJobs.Count) { try { Reap-FileJobs } catch { Log "file send error: $_" } }
    if ($BodyWatches.Count) { try { Tick-BodyWatches } catch { Log "body watch error: $_" } }
    if ($Waits.Count) { try { Reap-Waits } catch { Log "wait error: $_" } }
    if ((Get-Date) -ge $nextPoll) {
        if ($Pending.Count) { $Lap.Restart(); try { Poll-Pending } catch { Log "poll error: $_" }; Lap-Check 'Poll-Pending' }
        $nextPoll = (Get-Date).AddSeconds(1)
        if ((Get-Date) -ge $nextPrune) { $nextPrune = (Get-Date).AddDays(1); try { Prune-Trash } catch { Log "trash prune error: $_" }; Rotate-Log "$LogDir\gateway.log"; Prune-Logs }
    }
}
