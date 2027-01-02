# C:\Northstar\Engine\llm-config.ps1 - which model llama-server runs for Chat and for Code. Dot-sourced by mode.ps1 and gateway.ps1.
#
# C:\Northstar\Engine\config\chat-model.json and C:\Northstar\Engine\config\code-model.json (copy desktop\config\*-model.example.json; only
# 'gguf' is required: Northstar ships no model and prefers none. Missing fields fall back to neutral values below):
#   name        label shown in Northstar and OpenCode
#   gguf        model file;  mmproj  vision projector ("" = none; defaults to none when gguf is set)
#   ctx         context tokens;  cpu_moe  MoE expert layers kept on the CPU (-1 = llama.cpp fits the model to the free VRAM itself);  kv_type  KV-cache type (q8_0, f16, ...)
#   extra_args  appended to llama-server's command line (e.g. speculative-decoding flags)
#   server      llama-server.exe to use (e.g. a newer llama.cpp build)
# Chat and Code share one llama-server process (aliases northstar-chat,northstar-code) when all of these match, so switching
# between them is instant; otherwise switching reloads llama-server with the other model.
#
# The engine that runs them: config\northstar.json "llmEngine" = "llama" (llama.cpp's llama-server, the default) or
# "magnitude" (Magnitude, magnitude.dev). Magnitude runs a model from its own list, named by its Magnitude ID, and
# tools\magnitude-bridge.ps1 puts it on llama-server's port, so Chat, Code and Clip work unchanged. Set in the page:
# Manage > Chat & Code engine. It applies the next time the model loads. The "magnitude" block (all optional):
#   exe             magnitude.exe ("" = the usual install folders, then PATH)
#   chat, code      Magnitude model IDs (hf:owner/repo/file.gguf or local:...; `magnitude models list`); code "" = chat's
#   port            Magnitude's own port (default 10100, its network.port)
#   quitForGpu      quit Magnitude completely when Studio needs the GPU (default true: it tunes models on the GPU while idle)
#   loadTimeoutSec  how long loading may take before Northstar gives up (default 900: a first load tunes the model)
Add-Type -AssemblyName System.Web.Extensions
$NorthstarRoot = $PSScriptRoot   # the Northstar folder (llm-config.ps1 lives in it)
$LlmCfgDir = "$NorthstarRoot\config"
$LlmModels = "$NorthstarRoot\models"
$LlmStateFile = "$NorthstarRoot\logs\llm-state.json"   # {sig, aliases, role, pid, oc, engine} of the llama-server (or Magnitude bridge) mode.ps1 started
$LlmSer = New-Object System.Web.Script.Serialization.JavaScriptSerializer
$LlmSer.MaxJsonLength = [int]::MaxValue

# Fallback values for fields your config leaves out. gguf is empty on purpose: you choose the model
# (docs/INSTALL-MODELS.md). mode.ps1 stops with a clear message until chat-model.json / code-model.json names one.
function Get-LlmDefault {
    return [ordered]@{
        name = 'Local model'
        gguf = ''
        mmproj = ''
        ctx = 32768; cpu_moe = 0; kv_type = 'q8_0'; extra_args = ''; server = "$NorthstarRoot\llama.cpp\llama-server.exe"
    }
}
function Read-LlmFile($role) {
    $f = "$LlmCfgDir\$role-model.json"
    if (-not (Test-Path -LiteralPath $f)) { return $null }
    try { return $LlmSer.DeserializeObject([IO.File]::ReadAllText($f)) } catch { return $null }
}
function Vc-OwnModel { $d = Read-LlmFile 'freefall'; return [bool]($d -and $d['gguf']) }   # has Voice Control a model of its own?
function Get-LlmCfg($role) {   # 'chat' | 'code' | 'freefall' (Code > Voice Control: its own model if one is picked, else Chat's)
    if ($role -eq 'freefall' -and -not (Vc-OwnModel)) { $role = 'chat' }
    $c = Get-LlmDefault
    $d = Read-LlmFile $role
    if ($d) {
        if ($d.ContainsKey('gguf') -and $d['gguf'] -and -not $d.ContainsKey('mmproj')) { $c.mmproj = '' }
        foreach ($k in @($c.Keys)) { if ($d.ContainsKey($k) -and $null -ne $d[$k]) { $c[$k] = $d[$k] } }
        if ($d.ContainsKey('gguf') -and $d['gguf'] -and -not $d['name']) { $c.name = [IO.Path]::GetFileNameWithoutExtension([string]$c.gguf) }
    }
    foreach ($k in 'name', 'gguf', 'mmproj', 'kv_type', 'extra_args', 'server') { $c[$k] = [string]$c[$k] }
    $def = Get-LlmDefault; foreach ($k in 'ctx', 'cpu_moe') { $n = 0; $c[$k] = if ([int]::TryParse([string]$c[$k], [ref]$n)) { $n } else { $def[$k] } }   # a slip in the file must not take every page down
    # Magnitude: the model is its Magnitude ID (the llama.cpp settings above stay as they are for when you switch back).
    $e = Get-LlmEngine; $c.mag_model = ''
    if ($role -eq 'freefall') { $e.engine = 'llama' }   # a GGUF file, whatever runs Chat and Code
    $c.engine = $e.engine
    if ($e.engine -eq 'magnitude') {
        $c.mag_model = if ($role -eq 'code' -and $e.code) { $e.code } else { $e.chat }
        if ($c.mag_model) { $c.name = Get-MagnitudeLabel $c.mag_model }
    }
    return $c
}
# Everything that needs a different llama-server process (or, with Magnitude, a different model).
function Get-LlmSig($c) {
    if ($c.engine -eq 'magnitude') { return "magnitude|$($c.mag_model)" }
    "$($c.server)|$($c.gguf)|$($c.mmproj)|$($c.ctx)|$($c.cpu_moe)|$($c.kv_type)|$($c.extra_args)"
}
# Which engine runs Chat and Code, from northstar.json (see the top of this file). Never fails: bad values give defaults.
function Get-LlmEngine {
    $n = Get-NorthstarCfg
    $m = if ($n['magnitude'] -is [System.Collections.IDictionary]) { $n['magnitude'] } else { @{} }
    $e = [ordered]@{ engine = 'llama'; exe = ''; chat = ''; code = ''; port = 10100; quitForGpu = $true; loadTimeoutSec = 900 }
    if ([string]$n['llmEngine'] -eq 'magnitude') { $e.engine = 'magnitude' }
    foreach ($k in 'exe', 'chat', 'code') { if ($m.ContainsKey($k) -and $m[$k] -is [string]) { $e[$k] = $m[$k].Trim() } }
    foreach ($k in 'chat', 'code') { if ($e[$k] -and -not (Test-MagnitudeId $e[$k])) { $e[$k] = '' } }   # a hand edit can't break the command line
    if ($e.exe -match '["\r\n]' -or ($e.exe -and $e.exe -notmatch '\.exe$')) { $e.exe = '' }
    $v = 0; if ($m.ContainsKey('port') -and [int]::TryParse([string]$m['port'], [ref]$v) -and $v -ge 1 -and $v -le 65535) { $e.port = $v }
    if ($m.ContainsKey('quitForGpu')) { $e.quitForGpu = [bool]$m['quitForGpu'] }
    if ($m.ContainsKey('loadTimeoutSec') -and [int]::TryParse([string]$m['loadTimeoutSec'], [ref]$v) -and $v -ge 60) { $e.loadTimeoutSec = $v }
    return $e
}
# magnitude.exe: the one set in northstar.json, else where its installers put it, else PATH. '' = not found.
function Find-MagnitudeExe($exe) {
    if ($exe) { if (Test-Path -LiteralPath $exe -PathType Leaf) { return $exe }; return '' }
    foreach ($p in "$env:LOCALAPPDATA\Programs\Magnitude CLI\magnitude.exe", "$env:USERPROFILE\.magnitude\bin\magnitude.exe") {
        if ($p -and (Test-Path -LiteralPath $p -PathType Leaf)) { return $p }
    }
    $g = Get-Command magnitude -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($g) { return $g.Source }
    return ''
}
# A readable name for a Magnitude ID: hf:owner/repo/Some-Model-Q4_K_M.gguf -> Some-Model-Q4_K_M, local:label:hash -> label.
function Get-MagnitudeLabel([string]$id) {
    if ($id -match '^local:([^:]+):') { return $Matches[1] }
    if ($id -match '([^/:@]+)\.gguf') { return $Matches[1] }
    return $id
}
# What a Magnitude ID may look like (it goes on a command line and into JSON): no spaces, quotes or backslashes.
function Test-MagnitudeId([string]$id) { return [bool]($id -match '^[A-Za-z0-9][A-Za-z0-9._:/@+=~-]{0,299}$') }
function Get-LlmArgs($c, $aliases, $port) {
    # -1: leave both placement flags out, so llama.cpp's own --fit (on by default) decides what goes on the GPU.
    $place = if ($c.cpu_moe -lt 0) { '' } else { "-ngl 99 --n-cpu-moe $($c.cpu_moe) " }
    $a = "-m `"$($c.gguf)`" -a $aliases $place-c $($c.ctx) -ctk $($c.kv_type) -ctv $($c.kv_type) --jinja -fa on " +
         "--parallel 1 --temp 0.6 --top-p 0.95 --top-k 20 --min-p 0 --host 127.0.0.1 --port $port"
    if ($c.mmproj) { $a += " --mmproj `"$($c.mmproj)`"" }
    if ($c.extra_args) { $a += " $($c.extra_args)" }
    return $a
}
# A GGUF file's architecture (its first header entries), e.g. 'clip' for a vision projector. $null if unreadable.
function Gguf-Arch($full) {
    $fs = $null
    try {
        $fs = [IO.File]::Open($full, 'Open', 'Read', 'ReadWrite'); $r = New-Object IO.BinaryReader $fs
        if ([Text.Encoding]::ASCII.GetString($r.ReadBytes(4)) -ne 'GGUF') { return $null }
        [void]$r.ReadUInt32(); [void]$r.ReadUInt64(); $n = $r.ReadUInt64()
        $size = @{ 0 = 1; 1 = 1; 2 = 2; 3 = 2; 4 = 4; 5 = 4; 6 = 4; 7 = 1; 10 = 8; 11 = 8; 12 = 8 }
        for ($i = 0; $i -lt [Math]::Min($n, 16); $i++) {
            $key = [Text.Encoding]::UTF8.GetString($r.ReadBytes([int]$r.ReadUInt64())); $t = $r.ReadUInt32()
            if ($t -eq 8) { $v = [Text.Encoding]::UTF8.GetString($r.ReadBytes([int]$r.ReadUInt64())); if ($key -eq 'general.architecture') { return $v } }
            elseif ($size.ContainsKey([int]$t)) { [void]$r.ReadBytes($size[[int]$t]) }
            else { return $null }   # an array before the architecture: give up
        }
    } catch {} finally { if ($fs) { $fs.Dispose() } }
    return $null
}
# A vision projector: the file llama.cpp loads with --mmproj so a model can see images. Either named *mmproj*, or a
# GGUF whose header architecture is 'clip'. Shared by the model list, model picking and the Code model list, so a file
# is recognised the same everywhere (a "(Vision)"-named file counts, not just "*mmproj*").
function Test-VisionFile($full) {
    if ([IO.Path]::GetFileName($full) -like '*mmproj*') { return $true }
    return ([IO.Path]::GetExtension($full) -eq '.gguf' -and (Gguf-Arch $full) -eq 'clip')
}
# The vision projector that belongs to a model file: the one in its folder sharing the longest name prefix (>= 16 characters),
# or named after the model ("My model-mmproj-F16.gguf": its own, however short the name is). '' = none.
function Find-LlmVision($full) {
    $file = Split-Path -Leaf $full; $stem = Get-LlmStem $file; $best = ''; $bestLen = 15
    foreach ($mp in @(Get-ChildItem -LiteralPath (Split-Path $full) -Filter '*.gguf' -File -ErrorAction SilentlyContinue)) {
        if ($mp.Name -eq $file -or -not (Test-VisionFile $mp.FullName)) { continue }
        $n = 0; while ($n -lt [Math]::Min($mp.Name.Length, $file.Length) -and $mp.Name[$n] -eq $file[$n]) { $n++ }
        if ($mp.Name.StartsWith($stem, [StringComparison]::OrdinalIgnoreCase) -and $mp.Name.Substring($stem.Length) -match '^[-_. (]*(mmproj|vision)') { $n = 1000 }
        if ($n -gt $bestLen) { $bestLen = $n; $best = $mp.FullName }
    }
    return $best
}
# A model file's plain name: no .gguf, no -00001-of-00002.
function Get-LlmStem($file) { return [IO.Path]::GetFileNameWithoutExtension(((Split-Path -Leaf $file) -replace '-00001-of-\d{5}\.gguf$', '.gguf')) }
# The id OpenCode knows a model by: fixed per file, so a chat keeps its model when Code switches to another one.
function Get-LlmId($file) { return ((Get-LlmStem $file) -replace '[^A-Za-z0-9._-]+', '-').Trim('-') }
# The id of Code's current model in OpenCode ($c: Get-LlmCfg 'code'). Magnitude's model is no file here, so it keeps the plain alias.
function Get-OcModelId($c) { if ($c.gguf -and $c.engine -ne 'magnitude') { return (Get-LlmId $c.gguf) }; return 'northstar-code' }
# The downloaded Chat / Code models (no vision files): {file, full, id, name, bytes, complete}. A model split in parts
# (name-00001-of-00003.gguf) is one entry: llama.cpp is given part 1 and loads the rest.
function Get-LlmModels {
    $list = New-Object System.Collections.ArrayList
    foreach ($f in @(Get-ChildItem -LiteralPath $LlmModels -Filter '*.gguf' -File -ErrorAction SilentlyContinue | Sort-Object Name)) {
        if (Test-VisionFile $f.FullName) { continue }
        $bytes = [long]$f.Length
        if ($f.Name -match '-(\d{5})-of-(\d{5})\.gguf$') {
            if ([int]$Matches[1] -ne 1) { continue }
            $stem = $f.Name.Substring(0, $f.Name.Length - '-00001-of-00000.gguf'.Length)
            $bytes = [long](@(Get-ChildItem -LiteralPath $LlmModels -Filter "$stem-*-of-$($Matches[2]).gguf" -File -ErrorAction SilentlyContinue) | Measure-Object Length -Sum).Sum
        }
        # Our downloads leave a .done marker; a file without one may still be downloading.
        [void]$list.Add([ordered]@{ file = [string]$f.Name; full = [string]$f.FullName; id = [string](Get-LlmId $f.Name); name = [string](Get-LlmStem $f.Name); bytes = $bytes
                                    complete = [bool](Test-Path -LiteralPath "$($f.FullName).done") })
    }
    return ,$list.ToArray()
}
# The running llama-server's state, or $null if mode.ps1 didn't start the one that's running (or none runs).
function Get-LlmState {
    if (-not (Test-Path -LiteralPath $LlmStateFile)) { return $null }
    try { $s = $LlmSer.DeserializeObject([IO.File]::ReadAllText($LlmStateFile)) } catch { return $null }
    $p = Get-Process -Id ([int]$s['pid']) -ErrorAction SilentlyContinue
    if (-not $p) { return $null }
    # With Magnitude the process is the bridge (tools\magnitude-bridge.ps1) that mode.ps1 started on this port.
    $want = if ($s['engine'] -eq 'magnitude') { @('powershell', 'pwsh') } else { @('llama-server') }
    if ($p.ProcessName -notin $want) { return $null }
    return $s
}
function Save-LlmState($s) {
    New-Item -ItemType Directory -Force -Path (Split-Path $LlmStateFile) | Out-Null
    [IO.File]::WriteAllText($LlmStateFile, $LlmSer.Serialize($s))
}
# Northstar's own llama-server, sd-server or opencode: out of its Engine folder, or the llama-server that the settings name or mode.ps1
# started. One with the same name from anywhere else is yours or another app's: it is never counted and never ended.
function Get-RealFolder([string]$p) {   # Windows names a program by its real place, also when this folder is reached through a link
    $rest = ''; $d = $p
    while ($d) {
        $t = @((Get-Item -LiteralPath $d -Force -ErrorAction SilentlyContinue).Target)[0]
        if ($t) { return $(if ($rest) { Join-Path $t $rest } else { $t }) }
        $leaf = Split-Path -Leaf $d; $rest = if ($rest) { Join-Path $leaf $rest } else { $leaf }; $d = Split-Path -Parent $d
    }
    return $p
}
$NorthstarHomes = @(@($NorthstarRoot, (Get-RealFolder $NorthstarRoot)) | Select-Object -Unique | ForEach-Object { $_.TrimEnd('\') + '\' })
function Get-OwnProcess([string]$name) {
    $all = @(Get-Process $name -ErrorAction SilentlyContinue); if (-not $all.Count) { return @() }
    $exes = @(); $started = 0
    if ($name -eq 'llama-server') { $exes = @(foreach ($r in 'chat', 'code', 'freefall') { (Get-LlmCfg $r).server }); $s = Get-LlmState; if ($s) { $started = [int]$s['pid'] } }
    return @($all | Where-Object { $p = $_.Path; -not $p -or $_.Id -eq $started -or $p -in $exes -or @($NorthstarHomes | Where-Object { $p.StartsWith($_, 'OrdinalIgnoreCase') }).Count })
}
function Set-LlmRole($role) { $s = Get-LlmState; if ($s) { $s['role'] = $role; Save-LlmState $s } }

# The music engine (ACE-Step) keeps every song it made and its words in files of its own. Studio has its own copy, so nobody reads
# them, and they would outlive a song that you delete. Only while the engine is off: it holds them open.
# What an older version left may hold a song that Studio never got (a cancelled one), so the first time it is all put aside in
# .cache\acestep\before. Nothing here deletes that: the owner decides.
function Clear-MusicLeftovers {
    $c = "$NorthstarRoot\audio\ace-step\.cache\acestep"; $done = "$NorthstarRoot\logs\music-put-aside.txt"
    $there = @('local_redis', 'tmp' | Where-Object { Test-Path -LiteralPath "$c\$_" })
    if (Test-Path -LiteralPath $done) { foreach ($d in $there) { Remove-Item -LiteralPath "$c\$d" -Recurse -Force -ErrorAction SilentlyContinue }; return }
    try {
        foreach ($d in $there) { New-Item -ItemType Directory -Force "$c\before" -ErrorAction Stop | Out-Null; Move-Item -LiteralPath "$c\$d" "$c\before\$d" -ErrorAction Stop }
        New-Item -ItemType Directory -Force "$NorthstarRoot\logs" -ErrorAction Stop | Out-Null
        [IO.File]::WriteAllText($done, "What the music engine kept before $(Get-Date -Format 'yyyy-MM-dd') lies in $c\before, if there was anything.")
    } catch {}   # in use: it all stays, and the next time tries again
}

# Where Northstar keeps its files: C:\Northstar\Engine\config\paths.json {code, studio, chats, data} (every field optional).
#   code    Northstar Code thread folders (one folder per thread; OpenCode is fenced to the open one)
#   studio  Studio outputs: images, video, voice, music, thumbnails, gallery.jsonl
#   chats   Chat history (c_*.json)
#   data    the front door's store of chats, memory, settings and the gallery's list; usually Data beside Chats (engine-room\src\settings.rs has the same rule)
# Moving a folder = move it on disk, then point this file at the new place and restart the gateway.
function Get-NorthstarPaths {
    $p = [ordered]@{ code = 'C:\Northstar\Code'; studio = 'C:\Northstar\Studio'; chats = 'C:\Northstar\Chats' }   # since 2026-11-18 (everything Northstar lives in C:\Northstar)
    $f = "$LlmCfgDir\paths.json"
    if (Test-Path -LiteralPath $f) {
        try {
            $d = $LlmSer.DeserializeObject([IO.File]::ReadAllText($f))
            foreach ($k in @($p.Keys)) { if ($d -and $d.ContainsKey($k) -and [string]$d[$k]) { $p[$k] = ([string]$d[$k]).TrimEnd('\') } }
            if ($d -and [string]$d['data']) { $p.data = ([string]$d['data']).TrimEnd('\') }
        } catch {}
    }
    if (-not $p.Contains('data')) { $up = Split-Path $p.chats; $p.data = Join-Path $up $(if ($up -eq [IO.Path]::GetPathRoot($up)) { 'Northstar Data' } else { 'Data' }) }
    return $p
}

# Your own settings: C:\Northstar\Engine\config\northstar.json (copy config\northstar.example.json). Not in git.
#   publicHost  the desktop's tailnet name (https://<publicHost>/ is the page)
function Get-NorthstarCfg {
    $f = "$LlmCfgDir\northstar.json"
    if (Test-Path -LiteralPath $f) { try { $d = $LlmSer.DeserializeObject([IO.File]::ReadAllText($f)); if ($d) { return $d } } catch {} }
    return @{}
}

# Limits that keep one big request or download from taking the whole site down. Every one is a setting you can
# change in northstar.json (the value shown is the default used when the key is missing). Returns the values as
# set (MB, seconds, on/off); callers convert to bytes/milliseconds.
#   bodyMaxMb        biggest request body the gateway buffers for a JSON route (read-ahead routes): default 64
#   importMaxMb       biggest GitHub zip an import may download: default 2048 (2 GB)
#   downloadStallSec  a model download that sends no bytes for this long is cut off: default 120
#   downloadAllowLan  let model downloads reach private/LAN addresses (a NAS on your network): default false
function Get-NorthstarLimits($cfg) {
    $l = [ordered]@{ bodyMaxMb = 64; importMaxMb = 2048; downloadStallSec = 120; downloadAllowLan = $false }
    if ($cfg) {
        foreach ($k in 'bodyMaxMb', 'importMaxMb', 'downloadStallSec') {
            $v = 0.0; if ($cfg.ContainsKey($k) -and [double]::TryParse([string]$cfg[$k], [ref]$v) -and $v -gt 0) { $l[$k] = $v }
        }
        if ($cfg.ContainsKey('downloadAllowLan')) { $l.downloadAllowLan = [bool]$cfg['downloadAllowLan'] }
    }
    return $l
}

# C:\Northstar\Engine\config\models.json: your image/video model profiles and the model sd-server preloads
# (see config\models.example.json and docs/INSTALL-MODELS.md). Returns @{ profiles; preload; ui; error }.
# Missing file or bad JSON gives empty profiles/preload and a warning in 'error'; callers decide what that means.
function ConvertTo-OrderedTable($o) {
    if ($o -is [System.Management.Automation.PSCustomObject]) {
        $t = [ordered]@{}
        foreach ($pr in $o.PSObject.Properties) { $t[$pr.Name] = ConvertTo-OrderedTable $pr.Value }
        return $t
    }
    return $o
}
function Get-ModelsCfg {
    $r = @{ profiles = [ordered]@{}; preload = [ordered]@{}; ui = $null; error = $null }
    $f = "$LlmCfgDir\models.json"
    if (-not (Test-Path -LiteralPath $f)) { $r.error = "no ${f}: copy desktop\config\models.example.json there and edit it for your models"; return $r }
    try {
        $d = [IO.File]::ReadAllText($f) | ConvertFrom-Json
        if ($d.profiles) { $r.profiles = ConvertTo-OrderedTable $d.profiles }
        if ($d.preload)  { $r.preload  = ConvertTo-OrderedTable $d.preload }
        if ($d.ui)       { $r.ui       = ConvertTo-OrderedTable $d.ui }
    } catch { $r.error = "cannot read ${f}: $($_.Exception.Message)" }
    return $r
}

# C:\Northstar\Engine\config\code-settings.json: what the Code agent (OpenCode) may do. The page's Code > Settings tab writes it;
# mode.ps1 (Sync-OpenCodeConfig) turns it into OpenCode's permissions and MCP add-ons. Not in git.
#   websearch  true|false      web search tool (OpenCode's built-in web search)                      default true
#   webfetch   true|false      read web pages and links the user pastes                             default true
#   webfetch_ask true|false    it asks you before it opens each page (a page can carry instructions, and the
#                              address itself can carry what it read to that site)                  default true
#   bash       'ask'|'allow'   shell commands ask the user first, or run without asking             default 'ask'
#                              ('allow' also lets commands reach files outside the project: the fence only covers file tools)
#   explain    true|false      the agent is asked to explain each shell command (never blocks one)  default true
#   fence      true|false      the agent stays in the Code folder. With the agent user set up (tools\setup-agent-user.ps1)
#                              Windows enforces it for everything the agent runs, shell included; without it only the
#                              file tools are fenced (external_directory). Off = the agent runs as you        default true
#   admin      true|false      with the fence off: the agent runs with your administrator rights              default false
#   folders    [{path, write}] with the fence on: more folders the agent user may read (write: also change)  default []
#   habits     true|false      Northstar's work habits in the agent's rules (read first, verify, say what's unchecked) default true
#   bigjobs    true|false      a job with several parts: plan in a file, one subagent with a fresh context per part  default true
#   loopguard  true|false      loop breaker (tools\northstar-loop.js): refuses reading the same code again and again,
#                              and stops a run that keeps compacting without changing a file              default true
#   loop_reads, loop_compactions   1-99  its limits: reads of the same code, compactions without a change   default 3, 3
#   mcp_share  0-100           an add-on shows its tools to the model while they take at most this share (%) of its context;
#                              a bigger one is searched instead (tools\northstar-tools.js). 0 = always searched  default 5
#   freshsummary true|false    a full chat is summarized when it is full, so it keeps up with the work so far. Off =
#                              OpenCode writes it early, in the background: no pause, but it misses newer work   default true
#   aboutpc    true|false      tell the agent about this PC and itself (model, context, GPU, RAM, OS)          default true
#   pastchats  true|false      the agent can search and read earlier Code chats (OpenCode's own session search,
#                              experimental.sqlite_fts): chats of every project, not only this one         default true
#   studio     true|false      the agent may run Studio jobs (image, voice, music; gw\agentjob.ps1): its code model
#                              is unloaded while the job runs, then it gets the result and carries on    default true
#   github     true|false      GitHub add-on (GitHub's MCP server, read-only): browse repos without cloning.
#                              Needs a token in C:\Northstar\Engine\secrets\github-token.txt (docs/SECRETS.md)   default false
#   mcp        { name: {...} } MCP add-ons, passed to OpenCode's "mcp" config (Build-OcMcp below):
#                              type 'remote' + url, or 'local' + command (a program on this PC, run with the
#                              agent's rights); both can be added from the page (Code > Settings > Add).
#                              "enabled" is the page's toggle; "key_env" (local only) = the environment variable the
#                              program reads its key from. Keys live in secrets\, never here.
$CodeSettingsFile = "$LlmCfgDir\code-settings.json"
$CodeGithubToken  = "$NorthstarRoot\secrets\github-token.txt"
# Your own words for the agent (Code > Settings > Your profile), added to its rules as written. Never in git.
$AgentProfileFile = "$LlmCfgDir\agent-profile.md"
# Your own skills for the agent: <name>\SKILL.md each (instructions it loads only when a task needs them). Never in git.
$AgentSkillsDir = "$LlmCfgDir\skills"
# Skills (Code > Settings): the agent's instructions, loaded only when a task needs them. Built-in: skills\<name>.md in
# this folder (the repo). Yours: config\skills\<name>\SKILL.md (never in git; yours win on the same name). Sync-OcSkills
# in mode.ps1 copies both to OpenCode's config folder. Names are safe folder names, never paths (no .. or /).
function Test-SkillName($name) {
    if ([string]$name -notmatch '^[A-Za-z0-9][A-Za-z0-9_-]{0,59}$') { return 'Skill name: letters, numbers, - and _ only, starting with a letter or number (up to 60 characters).' }
    return ''
}
# A skill's description: its frontmatter "description:" line (what OpenCode shows), else its first plain line.
function Get-SkillDesc($path) {
    try {
        $lines = [IO.File]::ReadAllLines($path); $inFm = $false; $desc = ''
        foreach ($ln in $lines) {
            if ($ln.Trim() -eq '---') { if ($inFm) { break }; $inFm = $true; continue }
            if ($inFm -and $ln -match '^\s*description:\s*(.+)$') { $desc = $Matches[1].Trim(); break }
        }
        if (-not $desc) { foreach ($ln in $lines) { $t = $ln.Trim(); if ($t -and $t -notmatch '^---' -and $t -notmatch '^#') { $desc = $t; break } } }
        if ($desc.Length -gt 300) { $desc = $desc.Substring(0, 297) + '...' }
        return $desc
    } catch { return '' }
}
# Every skill the agent has, built-ins first; a user skill with the same name replaces the built-in (yours win).
function Get-Skills {
    $map = [ordered]@{}
    foreach ($f in @(Get-ChildItem -LiteralPath "$NorthstarRoot\skills" -Filter '*.md' -File -ErrorAction SilentlyContinue)) {
        $map[[string]$f.BaseName] = [ordered]@{ name = [string]$f.BaseName; source = 'northstar'; editable = $false; overrides = $false; description = (Get-SkillDesc $f.FullName) }
    }
    foreach ($d in @(Get-ChildItem -LiteralPath $AgentSkillsDir -Directory -ErrorAction SilentlyContinue)) {
        $m = Join-Path $d.FullName 'SKILL.md'; if (-not (Test-Path -LiteralPath $m)) { continue }
        $map[[string]$d.Name] = [ordered]@{ name = [string]$d.Name; source = 'yours'; editable = $true; overrides = $map.Contains([string]$d.Name); description = (Get-SkillDesc $m) }
    }
    $out = New-Object System.Collections.ArrayList
    foreach ($k in $map.Keys) { [void]$out.Add($map[$k]) }
    return $out.ToArray()
}
# Save one of your own skills. Returns an error string, or '' when saved.
function Set-Skill($name, $text) {
    $bad = Test-SkillName $name; if ($bad) { return $bad }
    $text = [string]$text
    if (-not $text.Trim()) { return 'The skill is empty.' }
    if ($text.Length -gt 100000) { return 'That skill is too big (up to 100,000 characters).' }
    try {
        $dir = Join-Path $AgentSkillsDir $name
        New-Item -ItemType Directory -Force $dir | Out-Null
        [IO.File]::WriteAllText((Join-Path $dir 'SKILL.md'), $text, (New-Object Text.UTF8Encoding $false))
        return ''
    } catch { return "Couldn't save the skill: $($_.Exception.Message)" }
}
# Delete one of your own skills (built-ins come from the repo and stay). Returns an error string, or ''.
function Remove-Skill($name) {
    $bad = Test-SkillName $name; if ($bad) { return $bad }
    $dir = Join-Path $AgentSkillsDir $name
    if (-not (Test-Path -LiteralPath $dir)) { return 'No such skill.' }
    try { Remove-Item -LiteralPath $dir -Recurse -Force; return '' } catch { return "Couldn't delete the skill: $($_.Exception.Message)" }
}
# Read one of your own skills for editing. Returns @{ text; error }.
function Get-SkillText($name) {
    $bad = Test-SkillName $name; if ($bad) { return @{ text = ''; error = $bad } }
    $m = Join-Path (Join-Path $AgentSkillsDir $name) 'SKILL.md'
    if (-not (Test-Path -LiteralPath $m)) { return @{ text = ''; error = 'No such skill.' } }
    try { return @{ text = [IO.File]::ReadAllText($m); error = '' } } catch { return @{ text = ''; error = "Couldn't read the skill: $($_.Exception.Message)" } }
}
function Get-CodeSettings {
    $c = [ordered]@{ websearch = $true; webfetch = $true; webfetch_ask = $true; bash = 'ask'; explain = $true; fence = $true; admin = $false; habits = $true; bigjobs = $true; loopguard = $true; loop_reads = 3; loop_compactions = 3; mcp_share = 5; freshsummary = $true; aboutpc = $true; pastchats = $true; studio = $true; github = $false; folders = @(); mcp = [ordered]@{} }
    if (Test-Path -LiteralPath $CodeSettingsFile) {
        try {
            $d = $LlmSer.DeserializeObject([IO.File]::ReadAllText($CodeSettingsFile))
            foreach ($k in 'websearch', 'webfetch', 'webfetch_ask', 'explain', 'fence', 'admin', 'habits', 'bigjobs', 'loopguard', 'freshsummary', 'aboutpc', 'pastchats', 'studio', 'github') { if ($d -and $d.ContainsKey($k) -and $null -ne $d[$k]) { $c[$k] = [bool]$d[$k] } }
            foreach ($k in 'loop_reads', 'loop_compactions') { if ($d -and $d[$k] -is [int] -and $d[$k] -ge 1 -and $d[$k] -le 99) { $c[$k] = $d[$k] } }
            if ($d -and $d['mcp_share'] -is [int] -and $d['mcp_share'] -ge 0 -and $d['mcp_share'] -le 100) { $c.mcp_share = $d['mcp_share'] }
            if ($d -and $d['bash'] -in 'ask', 'allow') { $c.bash = [string]$d['bash'] }
            if ($d -and $d['folders'] -is [array]) {
                $c.folders = @(foreach ($x in $d['folders']) { if ($x -is [System.Collections.IDictionary] -and [string]$x['path']) { [ordered]@{ path = [string]$x['path']; write = [bool]$x['write'] } } })
            }
            if ($d -and $d['mcp'] -is [System.Collections.IDictionary]) {
                foreach ($k in $d['mcp'].Keys) { if ($k -ne 'github' -and $k -match '^[A-Za-z0-9_-]{1,40}$' -and $d['mcp'][$k] -is [System.Collections.IDictionary]) { $c.mcp[$k] = $d['mcp'][$k] } }
            }
        } catch {}
    }
    return $c
}
# Add-ons the page offers ready-made: remote, read-only lookups that need no key. Their tools run without asking;
# any other add-on's tools ask the user before each use. Keep this list to servers anyone can use.
$CodeMcpCatalog = [ordered]@{
    context7 = [ordered]@{ url = 'https://mcp.context7.com/mcp'; title = 'Library docs (Context7)'
        about = 'Current docs and code examples for programming libraries, so the agent stops guessing APIs.'
        who = 'Context7 (Upstash)'; sends = 'Library names and your question go to Context7 (Upstash).' }
    gh_grep = [ordered]@{ url = 'https://mcp.grep.app'; title = 'Code search (Grep)'
        about = 'Searches public code on GitHub for real-world examples.'
        who = 'grep.app (Vercel)'; sends = 'Search terms go to grep.app (Vercel).' }
}
# A remote add-on's key (optional): one line in secrets\mcp-<name>-token.txt, sent as "Authorization: Bearer".
# OpenCode reads it from an environment variable, so the key never sits in opencode.json or on the page.
function Get-McpTokenFile($name) { return "$NorthstarRoot\secrets\mcp-$name-token.txt" }
function Get-McpTokenEnv($name) { return 'NORTHSTAR_MCP_TOKEN_' + ($name.ToUpperInvariant() -replace '-', '_') }
function Test-McpBuiltin($name, $entry) { return [bool]($CodeMcpCatalog.Contains($name) -and $entry['url'] -eq $CodeMcpCatalog[$name].url) }
# A new remote add-on from the page: returns '' when it is fine, else what is wrong (plain words).
function Test-McpAddon($name, $url, $cs) {
    $bad = Test-McpName $name $cs; if ($bad) { return $bad }
    $u = $null
    if (-not [Uri]::TryCreate([string]$url, [UriKind]::Absolute, [ref]$u)) { return 'Address: paste the full server address, starting with https://' }
    if ($u.UserInfo) { return 'Address: leave the user name and password out. Put a key in secrets instead (docs/SECRETS.md).' }
    if ($u.Scheme -eq 'http' -and -not $u.IsLoopback) { return 'Address: use https:// (plain http is only allowed for a server on this computer).' }
    if ($u.Scheme -notin 'https', 'http') { return 'Address: paste the full server address, starting with https://' }
    return ''
}
# A new local add-on from the page: a command line split into program + arguments ("double quotes" group words).
#   returns @{ argv = [string[]]; error = '' | what is wrong }
function Split-McpCommand([string]$line) {
    $argv = @([regex]::Matches($line.Trim(), '"([^"]*)"|(\S+)') | ForEach-Object { if ($_.Groups[1].Success) { $_.Groups[1].Value } else { $_.Groups[2].Value } })
    if (-not $argv.Count -or -not $argv[0]) { return @{ argv = @(); error = 'Command: type the program and its arguments, e.g. npx -y some-mcp-server' } }
    return @{ argv = $argv; error = '' }
}
function Test-McpName($name, $cs) {
    if ($name -notmatch '^[A-Za-z][A-Za-z0-9_-]{0,39}$') { return 'Name: letters, numbers, - and _ only, starting with a letter (40 at most).' }
    if ($name -eq 'github' -or $cs.mcp.Contains($name)) { return "There is already an add-on called $name." }
    return ''
}
# Saves (or with '' removes) an add-on's key: one line in secrets\. 'github' is the GitHub add-on's token.
function Set-McpKey($name, [string]$value) {
    $f = if ($name -eq 'github') { $CodeGithubToken } else { Get-McpTokenFile $name }
    $v = $value.Trim()
    if ($v -match '[\x00-\x1f]' -or $v.Length -gt 8192) { return 'Paste the key on its own: one line, no spaces around it.' }
    if (-not $v) { if (Test-Path -LiteralPath $f) { Remove-Item -LiteralPath $f -Force }; return '' }
    New-Item -ItemType Directory -Force -Path (Split-Path $f) | Out-Null
    [IO.File]::WriteAllText($f, $v, (New-Object Text.UTF8Encoding $false))
    return ''
}
# OpenCode's MCP servers ("mcp": {"servers": ...}), the add-on permission rules and the key variables, from
# code-settings.json. code-settings.json keeps the page's "enabled"; OpenCode 2 wants its inverse, "disabled".
# codemode off: OpenCode 2 puts the tools in the model's own list. On (its default), the model only hears that they exist
# and must search for them. tools\northstar-tools.js turns it on again for an add-on that takes too much of the context.
#   returns @{ mcp = {name: entry}; perm = {"name_*": 'allow'|'ask'}; env = {VAR: token file} }
function Build-OcMcp($cs) {
    $mcp = [ordered]@{}; $perm = [ordered]@{}; $vars = [ordered]@{}
    # GitHub add-on: GitHub's own MCP server, read-only, token from the environment. Off without a token.
    $mcp['github'] = [ordered]@{
        type = 'remote'; url = 'https://api.githubcopilot.com/mcp/'; disabled = -not ($cs.github -and (Test-Path -LiteralPath $CodeGithubToken)); codemode = $false
        oauth = $false; headers = [ordered]@{ Authorization = 'Bearer {env:NORTHSTAR_GITHUB_TOKEN}'; 'X-MCP-Readonly' = 'true'; 'X-MCP-Toolsets' = 'repos,issues,pull_requests' }
    }
    foreach ($k in $cs.mcp.Keys) {
        $e = [ordered]@{}; foreach ($f in $cs.mcp[$k].Keys) { if ($f -notin 'enabled', 'key_env') { $e[$f] = $cs.mcp[$k][$f] } }
        $e['disabled'] = ($cs.mcp[$k].Contains('enabled') -and -not $cs.mcp[$k]['enabled'])
        $e['codemode'] = $false
        if ($e['type'] -eq 'remote' -and (Test-Path -LiteralPath (Get-McpTokenFile $k))) {
            $h = [ordered]@{}; if ($e['headers'] -is [System.Collections.IDictionary]) { foreach ($f in $e['headers'].Keys) { $h[$f] = $e['headers'][$f] } }
            if (-not $h.Contains('Authorization')) { $h['Authorization'] = 'Bearer {env:' + (Get-McpTokenEnv $k) + '}'; $vars[(Get-McpTokenEnv $k)] = Get-McpTokenFile $k }
            $e['headers'] = $h
        }
        # A local add-on's key goes into the variable its program reads (key_env), from Northstar's own variable.
        $ke = [string]$cs.mcp[$k]['key_env']
        if ($e['type'] -eq 'local' -and $ke -and (Test-Path -LiteralPath (Get-McpTokenFile $k))) {
            $en = [ordered]@{}; if ($e['environment'] -is [System.Collections.IDictionary]) { foreach ($f in $e['environment'].Keys) { $en[$f] = $e['environment'][$f] } }
            $en[$ke] = '{env:' + (Get-McpTokenEnv $k) + '}'; $vars[(Get-McpTokenEnv $k)] = Get-McpTokenFile $k
            $e['environment'] = $en
        }
        $mcp[$k] = $e
        $perm["${k}_*"] = $(if (Test-McpBuiltin $k $e) { 'allow' } else { 'ask' })
    }
    return @{ mcp = $mcp; perm = $perm; env = $vars }
}
# How big each add-on's tools are, as tools\northstar-tools.js noted it inside OpenCode: { name: { tools, tokens, shown } }.
# The agent's user can write that file, so only numbers and switches for add-ons that exist are taken from it.
function Get-McpSizesFile { if (Get-AgentSandbox) { return "$AgentHome\northstar-tools.json" } return "$NorthstarRoot\logs\opencode-tools.json" }
function Get-McpSizes($cs) {
    $out = @{}; $f = Get-Item -LiteralPath (Get-McpSizesFile) -ErrorAction SilentlyContinue
    if (-not $f -or $f.Length -gt 65536 -or ($f.Attributes -band [IO.FileAttributes]::ReparsePoint)) { return $out }
    try { $d = $LlmSer.DeserializeObject([IO.File]::ReadAllText($f.FullName)) } catch { return $out }
    foreach ($k in @('github') + @($cs.mcp.Keys)) {
        $x = if ($d -is [System.Collections.IDictionary]) { $d[$k] }
        if ($x -is [System.Collections.IDictionary] -and $x['tools'] -is [int] -and $x['tokens'] -is [int]) { $out[$k] = [ordered]@{ tools = $x['tools']; tokens = $x['tokens']; shown = ($x['shown'] -eq $true) } }
    }
    return $out
}
function Save-CodeSettings($c) {
    $tmp = "$CodeSettingsFile.tmp"
    [IO.File]::WriteAllText($tmp, ($c | ConvertTo-Json -Depth 10), (New-Object Text.UTF8Encoding $false))
    Move-Item -LiteralPath $tmp -Destination $CodeSettingsFile -Force
}

# C:\Northstar\Engine\config\search.json: Private web search, shared by Chat and Code (off by default). Written by the page
# (gw\search.ps1), read here by the gateway and by mode.ps1 (Code's OpenCode config), and by tools\search_helper.py, which
# keeps the same checks (clean_settings): an unknown or bad value falls back to its default, and a proxy route with no
# address falls back to Tor, never to the home connection. Not in git.
#   enabled      false            Chat's globe button and Code's private web_search / web_fetch tools
#   route        'tor'            'tor' | 'proxy' (your own SOCKS5 or HTTP proxy, e.g. a VPN's) | 'direct' (your home IP)
#   proxy        ''               socks5h://host:port, socks5://, http:// or https:// (route 'proxy')
#   preview      true             show each search (and, in Code, each page address) before it goes out
#   fetch        true             read result pages; chatPages = how many Chat reads per search (0-5)
#   engines      duckduckgo, brave, bing     SearXNG engines ($SearchEngines)
#   idleStopMin 15, timeoutSec 20, perMinute 10 (searches a minute; pages: three times that)
# The file is "$LlmCfgDir\search.json", looked up at each call (tests point $LlmCfgDir, or $SearchSettingsFile, elsewhere).
function Get-SearchSettingsPath { if ($SearchSettingsFile) { return $SearchSettingsFile } return "$LlmCfgDir\search.json" }
$SearchEngines = @('duckduckgo', 'brave', 'bing', 'google', 'qwant', 'stackoverflow', 'github', 'mdn', 'pypi')
function Test-SearchProxy([string]$p) {
    $u = $null
    if (-not [Uri]::TryCreate($p, [UriKind]::Absolute, [ref]$u)) { return $false }
    return [bool]($u.Scheme -in 'socks5h', 'socks5', 'http', 'https' -and $u.Host -and $u.Port -gt 0 -and $u.AbsolutePath -in '', '/' -and -not $u.Query -and -not $u.Fragment)
}
function Merge-SearchSettings($s, $d) {
    if ($d -isnot [System.Collections.IDictionary]) { return $s }
    foreach ($k in 'enabled', 'preview', 'fetch') { if ($d.ContainsKey($k) -and $d[$k] -is [bool]) { $s[$k] = $d[$k] } }
    if ($d['route'] -is [string] -and $d['route'] -in 'tor', 'proxy', 'direct') { $s.route = $d['route'] }
    if ($d['proxy'] -is [string] -and ($d['proxy'] -eq '' -or (Test-SearchProxy $d['proxy']))) { $s.proxy = $d['proxy'] }
    foreach ($r in @(@('chatPages', 0, 5), @('idleStopMin', 1, 240), @('timeoutSec', 5, 60), @('perMinute', 1, 60))) {
        $v = $d[$r[0]]
        if ($v -is [int] -and $v -ge $r[1] -and $v -le $r[2]) { $s[$r[0]] = $v }
    }
    if ($d['engines'] -is [array]) {
        $e = [string[]]@(@(foreach ($x in $d['engines']) { if ($x -is [string] -and $SearchEngines -contains $x) { $x } }) | Select-Object -Unique)
        if ($e.Count) { $s.engines = $e }   # plain strings: Select-Object wraps them, and the JSON writer then fails
    }
    if ($s.route -eq 'proxy' -and -not $s.proxy) { $s.route = 'tor' }
    return $s
}
function Get-SearchSettings {
    $s = [ordered]@{ enabled = $false; route = 'tor'; proxy = ''; preview = $true; fetch = $true; chatPages = 2; engines = @('duckduckgo', 'brave', 'bing'); idleStopMin = 15; timeoutSec = 20; perMinute = 10 }
    $f = Get-SearchSettingsPath
    if (Test-Path -LiteralPath $f) {
        try { $s = Merge-SearchSettings $s ($LlmSer.DeserializeObject([IO.File]::ReadAllText($f))) } catch {}
    }
    return $s
}
# What of these settings Code's OpenCode is started with ('usual' = its own web search). mode.ps1 notes it at each start in
# logs\opencode-search.txt, so the page can say where the running workspace really searches (gw\search.ps1).
function Get-SearchCodeSig($s) { if ($s.enabled) { "private preview=$([bool]$s.preview) fetch=$([bool]$s.fetch)" } else { 'usual' } }
function Save-SearchSettings($s) {
    $f = Get-SearchSettingsPath
    [IO.File]::WriteAllText("$f.tmp", $LlmSer.Serialize($s), (New-Object Text.UTF8Encoding $false))
    Move-Item -LiteralPath "$f.tmp" -Destination $f -Force
}

# ---- The agent's own Windows user (tools\setup-agent-user.ps1) --------------------------------------------------
# Northstar Code's agent (OpenCode, its shell commands and its add-ons) runs as a standard Windows user, NorthstarAgent,
# so Windows itself keeps it inside the Code folder. config\agent-sandbox.json says it is set up: { user, sid, owner,
# denied: [folders where setup added a deny for it], granted: [extra folders from the 'folders' setting] }.
$AgentUser = 'NorthstarAgent'
$AgentDir = "$NorthstarRoot\agent"                 # owner-only; the agent may read it
$AgentConfigDir = "$AgentDir\config"               # OpenCode's config (XDG_CONFIG_HOME): read-only for the agent
$AgentHome = "$AgentDir\home"                      # OpenCode's data, state, cache and log: the agent may change it
$AgentTask = 'Northstar Code Agent'                # scheduled task that starts OpenCode as the agent user
$AgentTaskOwner = 'Northstar Code (you)'          # the same, as the owner without admin rights (fence off)
$AgentSandboxFile = "$LlmCfgDir\agent-sandbox.json"
function Get-AgentSandbox {
    if (-not (Test-Path -LiteralPath $AgentSandboxFile)) { return $null }
    try { $d = $LlmSer.DeserializeObject([IO.File]::ReadAllText($AgentSandboxFile)); if ($d -and $d['sid']) { return $d } } catch {}
    return $null
}
function Save-AgentSandbox($d) { [IO.File]::WriteAllText($AgentSandboxFile, ($d | ConvertTo-Json -Depth 5), (New-Object Text.UTF8Encoding $false)) }
# Did the wall hold? config\agent-wall.json: { state, why, open }. setup-agent-user.ps1 writes 'unfinished' before it
# changes anything, and only a break-out test in which every probe passed (agent-sandbox-test.ps1) writes 'ok'. Code
# doesn't start on anything but 'ok' (mode.ps1), so a setup that stopped half way can't be used by mistake. No file: the
# wall was never set up, or by a version from before 2026-12-30; Code then works as it did.
# open: what the wall can't cover on this PC (Get-OpenPlaces); Code > Settings names it.
$AgentWallFile = "$LlmCfgDir\agent-wall.json"
function Get-AgentWall {
    if (-not (Test-Path -LiteralPath $AgentWallFile)) { return $null }
    try { $d = $LlmSer.DeserializeObject([IO.File]::ReadAllText($AgentWallFile)); if ($d -and $d['state']) { return $d } } catch {}
    return @{ state = 'unfinished'; why = "config\agent-wall.json can't be read"; open = @() }
}
function Set-AgentWall($state, $why = '', $open = @()) {
    $d = [ordered]@{ state = $state; why = [string]$why; open = @($open | Where-Object { $_ }) }
    [IO.File]::WriteAllText($AgentWallFile, ($d | ConvertTo-Json), (New-Object Text.UTF8Encoding $false))
}
# '' = Code may start; otherwise why not, in words for the page. With the fence switched off (only you can, at this PC)
# the agent runs as you and there is no wall to check.
function Get-WallProblem($cs) {
    $w = Get-AgentWall
    if (-not $w -or $w['state'] -eq 'ok' -or -not $cs.fence) { return '' }
    $t = if ($w['state'] -eq 'failed') { "the agent's wall failed its test" } else { "the agent's wall was never finished" }
    return "Code is off because $t$(if ($w['why']) { " ($($w['why']))" }). Paste the install line from the Northstar GitHub page again on your computer."
}
# What the wall can't cover, as text ("E:\ (exFAT)"). Only NTFS and ReFS keep permissions: on a memory card or stick with
# another file system every Windows user can read and change everything. A drive plugged in after setup has no rule yet,
# and Windows can refuse one on a folder of its own ('refused', from setup). What you gave the agent yourself isn't listed.
function Get-AgentDrives { @(Get-CimInstance Win32_LogicalDisk -Filter 'DriveType=2 OR DriveType=3' -ErrorAction SilentlyContinue | Where-Object { $_.FileSystem -and $_.DeviceID -ne $env:SystemDrive }) }   # no file system: an empty card slot
function Get-OpenPlaces($sb) {
    $mine = @(foreach ($g in @($sb['granted'])) { if ($g) { ([string]$g['path']).TrimEnd('\') } })
    foreach ($v in Get-AgentDrives) {
        if ($mine -contains $v.DeviceID) { continue }
        if ($v.FileSystem -notin 'NTFS', 'ReFS') { "$($v.DeviceID)\ ($($v.FileSystem))" }
        elseif (-not (Test-AgentDeny "$($v.DeviceID)\" $sb['sid'])) { "$($v.DeviceID)\ (new since setup)" }
    }
    foreach ($p in @($sb['refused'])) { if ($p -and $mine -notcontains $p -and (Test-Path -LiteralPath $p)) { "$p (Windows refused the rule)" } }
}
# Does a deny keep this user out of everything below $path? Its own entry always does. One it inherits doesn't when the
# folder also carries permissions of its own: Windows lets those win over inherited ones (seen on GitHub, C:\PostgreSQL).
function Test-AgentDeny($path, $sid) {
    try { $acl = Get-Acl -LiteralPath $path } catch { return $false }
    $rules = @($acl.GetAccessRules($true, $true, [Security.Principal.SecurityIdentifier]))
    $deny = @($rules | Where-Object { $_.AccessControlType -eq 'Deny' -and $_.IdentityReference.Value -eq $sid -and "$($_.FileSystemRights)" -match 'FullControl' -and $_.InheritanceFlags -eq 'ContainerInherit, ObjectInherit' })
    if (@($deny | Where-Object { -not $_.IsInherited }).Count) { return $true }
    return [bool]($deny.Count -and -not @($rules | Where-Object { $_.AccessControlType -eq 'Allow' -and -not $_.IsInherited }).Count)
}
# OpenCode's folders. Both the agent user and "the agent runs as you" use them, so chats survive switching.
function Get-OcDirs {
    $sb = Get-AgentSandbox
    if (-not $sb) { return @{ config = "$env:USERPROFILE\.config"; data = $null } }   # not set up: OpenCode's own defaults
    return @{ config = $AgentConfigDir; data = "$AgentHome\data"; state = "$AgentHome\state"; cache = "$AgentHome\cache" }
}
# OpenCode's system config folder (%ProgramData%\opencode), where mode.ps1 writes Northstar's OpenCode settings:
# every user may read it (OpenCode may run as the agent user), only SYSTEM and administrators may change it. Any user
# may make folders in ProgramData, so this is done at setup, before OpenCode or the agent can create it. Needs admin.
function Lock-OcSystemDir {
    $d = "$env:ProgramData\opencode"
    New-Item -ItemType Directory -Force -Path "$d\plugins" | Out-Null
    icacls $d /inheritance:r /grant:r '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-32-545:(OI)(CI)RX' /Q | Out-Null
    if ($LASTEXITCODE) { throw "could not lock $d (run this from an administrator PowerShell)" }
    icacls $d /setowner '*S-1-5-32-544' /T /C /Q | Out-Null   # someone else who made it first would still own it
    icacls "$d\*" /reset /T /C /Q | Out-Null                    # anything made before the lock takes the folder's rules
    return $d
}
# Owner-only access (SYSTEM, Administrators, the owner) plus the agent: icacls grant strings.
function Get-AclOwnerOnly($sb, $inherit, $agentRights) {
    $i = if ($inherit) { '(OI)(CI)' } else { '' }
    $g = @("*S-1-5-18:$($i)F", "*S-1-5-32-544:$($i)F", "*$($sb['ownerSid']):$($i)F")
    if ($agentRights) { $g += "*$($sb['sid']):$i$agentRights" }
    return $g
}
