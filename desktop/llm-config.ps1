# C:\AI\llm-config.ps1 - which model llama-server runs for Chat and for Code. Dot-sourced by mode.ps1 and gateway.ps1.
#
# C:\AI\config\chat-model.json and C:\AI\config\code-model.json (copy desktop\config\*-model.example.json; only
# 'gguf' is required: Northstar ships no model and prefers none. Missing fields fall back to neutral values below):
#   name        label shown in Northstar and OpenCode
#   gguf        model file;  mmproj  vision projector ("" = none; defaults to none when gguf is set)
#   ctx         context tokens;  cpu_moe  MoE expert layers kept on the CPU;  kv_type  KV-cache type (q8_0, f16, ...)
#   extra_args  appended to llama-server's command line (e.g. speculative-decoding flags)
#   server      llama-server.exe to use (e.g. a newer llama.cpp build)
# Chat and Code share one llama-server process (aliases northstar-chat,northstar-code) when all of these match, so switching
# between them is instant; otherwise switching reloads llama-server with the other model.
Add-Type -AssemblyName System.Web.Extensions
$NorthstarRoot = $PSScriptRoot   # the Northstar folder (llm-config.ps1 lives in it)
$LlmCfgDir = "$NorthstarRoot\config"
$LlmModels = "$NorthstarRoot\models"
$LlmStateFile = "$NorthstarRoot\logs\llm-state.json"   # {sig, aliases, role, pid, oc} of the llama-server mode.ps1 started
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
function Get-LlmCfg($role) {   # 'chat' | 'code'
    $c = Get-LlmDefault
    $d = Read-LlmFile $role
    if ($d) {
        if ($d.ContainsKey('gguf') -and $d['gguf'] -and -not $d.ContainsKey('mmproj')) { $c.mmproj = '' }
        foreach ($k in @($c.Keys)) { if ($d.ContainsKey($k) -and $null -ne $d[$k]) { $c[$k] = $d[$k] } }
        if ($d.ContainsKey('gguf') -and $d['gguf'] -and -not $d['name']) { $c.name = [IO.Path]::GetFileNameWithoutExtension([string]$c.gguf) }
    }
    foreach ($k in 'name', 'gguf', 'mmproj', 'kv_type', 'extra_args', 'server') { $c[$k] = [string]$c[$k] }
    $c.ctx = [int]$c.ctx; $c.cpu_moe = [int]$c.cpu_moe
    return $c
}
# Everything that needs a different llama-server process.
function Get-LlmSig($c) { "$($c.server)|$($c.gguf)|$($c.mmproj)|$($c.ctx)|$($c.cpu_moe)|$($c.kv_type)|$($c.extra_args)" }
function Get-LlmArgs($c, $aliases, $port) {
    $a = "-m `"$($c.gguf)`" -a $aliases -ngl 99 --n-cpu-moe $($c.cpu_moe) -c $($c.ctx) -ctk $($c.kv_type) -ctv $($c.kv_type) --jinja -fa on " +
         "--parallel 1 --temp 0.6 --top-p 0.95 --top-k 20 --min-p 0 --host 127.0.0.1 --port $port"
    if ($c.mmproj) { $a += " --mmproj `"$($c.mmproj)`"" }
    if ($c.extra_args) { $a += " $($c.extra_args)" }
    return $a
}
# The running llama-server's state, or $null if mode.ps1 didn't start the one that's running (or none runs).
function Get-LlmState {
    if (-not (Test-Path -LiteralPath $LlmStateFile)) { return $null }
    try { $s = $LlmSer.DeserializeObject([IO.File]::ReadAllText($LlmStateFile)) } catch { return $null }
    $p = Get-Process -Id ([int]$s['pid']) -ErrorAction SilentlyContinue
    if (-not $p -or $p.ProcessName -ne 'llama-server') { return $null }
    return $s
}
function Save-LlmState($s) {
    New-Item -ItemType Directory -Force -Path (Split-Path $LlmStateFile) | Out-Null
    [IO.File]::WriteAllText($LlmStateFile, $LlmSer.Serialize($s))
}
function Set-LlmRole($role) { $s = Get-LlmState; if ($s) { $s['role'] = $role; Save-LlmState $s } }

# Where Northstar keeps its files: C:\AI\config\paths.json {code, studio, chats} (every field optional).
#   code    Northstar Code thread folders (one folder per thread; OpenCode is fenced to the open one)
#   studio  Studio outputs: images, video, voice, music, thumbnails, gallery.jsonl
#   chats   Chat history (c_*.json)
# Moving a folder = move it on disk, then point this file at the new place and restart the gateway.
function Get-NorthstarPaths {
    $p = [ordered]@{ code = 'C:\Northstar\Code'; studio = 'C:\Northstar\Studio'; chats = 'C:\Northstar\Chats' }   # since 2026-11-18 (everything Northstar lives in C:\Northstar)
    $f = "$LlmCfgDir\paths.json"
    if (Test-Path -LiteralPath $f) {
        try {
            $d = $LlmSer.DeserializeObject([IO.File]::ReadAllText($f))
            foreach ($k in @($p.Keys)) { if ($d -and $d.ContainsKey($k) -and [string]$d[$k]) { $p[$k] = ([string]$d[$k]).TrimEnd('\') } }
        } catch {}
    }
    return $p
}

# Your own settings: C:\AI\config\northstar.json (copy config\northstar.example.json). Not in git.
#   publicHost  the desktop's tailnet name (https://<publicHost>/ is the page)
#   opencodeDb  OpenCode's database, only needed when the gateway runs without a user profile
function Get-NorthstarCfg {
    $f = "$LlmCfgDir\northstar.json"
    if (Test-Path -LiteralPath $f) { try { $d = $LlmSer.DeserializeObject([IO.File]::ReadAllText($f)); if ($d) { return $d } } catch {} }
    return @{}
}

# C:\AI\config\models.json: your image/video model profiles and the model sd-server preloads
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

# C:\AI\config\code-settings.json: what the Code agent (OpenCode) may do. The page's Code > Settings tab writes it;
# mode.ps1 (Sync-OpenCodeConfig) turns it into OpenCode's permissions and MCP add-ons. Not in git.
#   websearch  true|false      web search tool (OpenCode's built-in, Exa's hosted search, no key)   default true
#   webfetch   true|false      read web pages and links the user pastes                             default true
#   bash       'ask'|'allow'   shell commands ask the user first, or run without asking             default 'ask'
#                              ('allow' also lets commands reach files outside the project: the fence only covers file tools)
#   explain    true|false      the agent must explain each shell command in plain words first     default true
#   fence      true|false      the agent's file tools stay in the project folder (external_directory) default true
#   github     true|false      GitHub add-on (GitHub's MCP server, read-only): browse repos without cloning.
#                              Needs a token in C:\AI\secrets\github-token.txt (docs/SECRETS.md)   default false
#   mcp        { name: {...} } MCP add-ons, passed to OpenCode's "mcp" config (Build-OcMcp below):
#                              type 'remote' + url (the page adds these), or 'local' + command (only by
#                              editing this file: a local add-on runs as you, outside the project fence).
#                              "enabled" is the page's toggle. Every add-on reaches outside this PC.
$CodeSettingsFile = "$LlmCfgDir\code-settings.json"
$CodeGithubToken  = "$NorthstarRoot\secrets\github-token.txt"
function Get-CodeSettings {
    $c = [ordered]@{ websearch = $true; webfetch = $true; bash = 'ask'; explain = $true; fence = $true; github = $false; mcp = [ordered]@{} }
    if (Test-Path -LiteralPath $CodeSettingsFile) {
        try {
            $d = $LlmSer.DeserializeObject([IO.File]::ReadAllText($CodeSettingsFile))
            foreach ($k in 'websearch', 'webfetch', 'explain', 'fence', 'github') { if ($d -and $d.ContainsKey($k) -and $null -ne $d[$k]) { $c[$k] = [bool]$d[$k] } }
            if ($d -and $d['bash'] -in 'ask', 'allow') { $c.bash = [string]$d['bash'] }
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
    if ($name -notmatch '^[A-Za-z][A-Za-z0-9_-]{0,39}$') { return 'Name: letters, numbers, - and _ only, starting with a letter (40 at most).' }
    if ($name -eq 'github' -or $cs.mcp.Contains($name)) { return "There is already an add-on called $name." }
    $u = $null
    if (-not [Uri]::TryCreate([string]$url, [UriKind]::Absolute, [ref]$u)) { return 'Address: paste the full server address, starting with https://' }
    if ($u.UserInfo) { return 'Address: leave the user name and password out. Put a key in secrets instead (docs/SECRETS.md).' }
    if ($u.Scheme -eq 'http' -and -not $u.IsLoopback) { return 'Address: use https:// (plain http is only allowed for a server on this PC).' }
    if ($u.Scheme -notin 'https', 'http') { return 'Address: paste the full server address, starting with https://' }
    return ''
}
# OpenCode's "mcp" block, the add-on permission rules and the key variables, from code-settings.json.
#   returns @{ mcp = {name: entry}; perm = {"name_*": 'allow'|'ask'}; env = {VAR: token file} }
function Build-OcMcp($cs) {
    $mcp = [ordered]@{}; $perm = [ordered]@{}; $vars = [ordered]@{}
    # GitHub add-on: GitHub's own MCP server, read-only, token from the environment. Off without a token.
    $mcp['github'] = [ordered]@{
        type = 'remote'; url = 'https://api.githubcopilot.com/mcp/'; enabled = [bool]($cs.github -and (Test-Path -LiteralPath $CodeGithubToken))
        oauth = $false; headers = [ordered]@{ Authorization = 'Bearer {env:NORTHSTAR_GITHUB_TOKEN}'; 'X-MCP-Readonly' = 'true'; 'X-MCP-Toolsets' = 'repos,issues,pull_requests' }
    }
    foreach ($k in $cs.mcp.Keys) {
        $e = [ordered]@{}; foreach ($f in $cs.mcp[$k].Keys) { $e[$f] = $cs.mcp[$k][$f] }
        if ($e['type'] -eq 'remote' -and (Test-Path -LiteralPath (Get-McpTokenFile $k))) {
            $h = [ordered]@{}; if ($e['headers'] -is [System.Collections.IDictionary]) { foreach ($f in $e['headers'].Keys) { $h[$f] = $e['headers'][$f] } }
            if (-not $h.Contains('Authorization')) { $h['Authorization'] = 'Bearer {env:' + (Get-McpTokenEnv $k) + '}'; $vars[(Get-McpTokenEnv $k)] = Get-McpTokenFile $k }
            $e['headers'] = $h
        }
        $mcp[$k] = $e
        $perm["${k}_*"] = $(if (Test-McpBuiltin $k $e) { 'allow' } else { 'ask' })
    }
    return @{ mcp = $mcp; perm = $perm; env = $vars }
}
function Save-CodeSettings($c) {
    $tmp = "$CodeSettingsFile.tmp"
    [IO.File]::WriteAllText($tmp, ($c | ConvertTo-Json -Depth 10), (New-Object Text.UTF8Encoding $false))
    Move-Item -LiteralPath $tmp -Destination $CodeSettingsFile -Force
}
