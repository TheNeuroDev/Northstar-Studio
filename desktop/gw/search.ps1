# Private web search (off by default; settings in config\search.json, read by Get-SearchSettings in llm-config.ps1).
# Chat's searches and the Code agent's web_search / web_fetch tools (tools\northstar-search.js) come here; the work is
# done by tools\search_helper.py on 127.0.0.1:8890, which this file starts on the first search and which stops by itself
# when idle. It runs SearXNG (127.0.0.1:8891) and, on the Tor route, Tor (127.0.0.1:9052). Installed by
# tools\setup-search.ps1. Search words and page addresses are never logged here.
#   GET  /gw/search               settings + installed + whether the helper runs + where Code searches now (answers at once)
#   POST /gw/search               {enabled?, route?, proxy?, proxyPages?, preview?, fetch?, chatPages?, engines?, idleStopMin?, timeoutSec?, perMinute?}
#   GET  /gw/search/status        the helper's own state (starting, ready, error; Tor's progress); never starts it
#   POST /gw/search/query         {q, n?}             one search; 503 {starting: true} while it starts, with how far it is: ask again
#                                 An answer without results has a sentence (error or note) and reason, one word: the list is
#                                 at the top of tools\search_helper.py. From here come off, setup, starting, timeout, broken
#   POST /gw/search/fetch         {url, max_chars?}   one page as plain text
#   POST /gw/search/stop          stops the helper, SearXNG and Tor
#   POST /gw/agent/search, /gw/agent/fetch   the same two for the Code agent's tools: its Windows user may make these
#                                 requests only while Private web search is on and Code's Web search / Read web pages
#                                 switch is on (Test-AgentSearchCall, used by routes.ps1)
# Dot-sourced by gateway.ps1; uses its $Root, $Json, $Utf8, Send, Send-Json, Read-Json, Park, Port-Listening, Log.

$SearchHelper = 'http://127.0.0.1:8890'
$SearchHttp = New-Object System.Net.Http.HttpClient; $SearchHttp.Timeout = [TimeSpan]::FromSeconds(130)
$SearchPy = "$Root\search\.venv\Scripts\python.exe"
$SearchKeyFile = "$Root\secrets\search-helper-key.txt"
$SearchStart = @{ proc = $null; at = [datetime]::MinValue }

function Search-Installed {
    return [bool]((Test-Path -LiteralPath $SearchPy) -and (Test-Path -LiteralPath "$Root\search\tor\tor\tor.exe") -and
        @(Get-ChildItem -LiteralPath "$Root\search" -Directory -Filter 'searxng-*' -ErrorAction SilentlyContinue).Count -gt 0)
}
function Test-AgentSearchCall($m, $path) {
    if ($m -ne 'POST' -or $path -notin '/gw/agent/search', '/gw/agent/fetch') { return $false }
    $s = Get-SearchSettings
    if (-not $s.enabled) { return $false }
    $cs = Get-CodeSettings
    if ($path -eq '/gw/agent/search') { return [bool]$cs.websearch }
    return [bool]($cs.webfetch -and $s.fetch)
}
# Starts the helper unless it runs or was started in the last 15 s (it listens within a second or two of starting).
function Start-SearchHelper {
    if (Port-Listening $SearchHelper) { return }
    $p = $SearchStart.proc
    if ($p -and -not $p.HasExited -and ((Get-Date) - $SearchStart.at).TotalSeconds -lt 15) { return }
    if (-not (Search-Installed)) { return }
    # One string with quotes: Start-Process joins an argument array with spaces and would split a path that has one.
    $SearchStart.proc = Start-Process -FilePath $SearchPy -WindowStyle Hidden -PassThru `
        -ArgumentList "-I `"$Root\tools\search_helper.py`" --root `"$Root`""
    $SearchStart.at = Get-Date
    Log 'search: starting the private search helper'
}
# When the gateway starts (after an update, too): a helper that still runs is the program from before, and may not know how the new files start
# SearXNG. It ends, with what it started. The next search starts it anew.
function Stop-OldSearchHelper {
    if (-not (Port-Listening $SearchHelper)) { return }
    foreach ($p in @(Get-CimInstance Win32_Process -Filter "Name LIKE 'python%'" -ErrorAction SilentlyContinue)) {
        $c = [string]$p.CommandLine
        $mine = @('search_helper.py', 'searxng_launch.py' | Where-Object { $c.IndexOf("$Root\tools\$_", [StringComparison]::OrdinalIgnoreCase) -ge 0 }).Count
        if ($mine) { Stop-Process -Id $p.ProcessId -Force -ErrorAction SilentlyContinue; Log "search: a helper from before this start ended ($($p.ProcessId))" }
    }
}
function Search-SettingsOut {
    $s = Get-SearchSettings
    $o = [ordered]@{}; foreach ($k in $s.Keys) { $o[$k] = $s[$k] }
    $o['installed'] = Search-Installed
    # Where the running workspace searches: 'off' (not running), 'usual' or 'private'. OpenCode takes a change at its next
    # start only, so codeWaits = it still runs with other search settings than these. No note (started before this
    # version): taken as 'usual', so the page never calls it private without knowing.
    $f = "$Root\logs\opencode-search.txt"; $sig = ''
    if (Engine-Ready 'ws') { $sig = 'usual'; if (Test-Path -LiteralPath $f) { $sig = [IO.File]::ReadAllText($f).Trim() } }
    $o['code'] = $(if (-not $sig) { 'off' } elseif ($sig -like 'private*') { 'private' } else { 'usual' })
    $o['codeWaits'] = [bool]($sig -and $sig -ne (Get-SearchCodeSig $s))
    $o['running'] = [bool](Port-Listening $SearchHelper)
    $o['allEngines'] = $SearchEngines
    $o['setup'] = "powershell -ExecutionPolicy Bypass -File $Root\tools\setup-search.ps1"
    return $o
}
# One request to the helper, answered when it completes. $obj $null = GET.
function Search-Forward($ctx, $path, $obj, [switch]$NoStart, [switch]$Always) {
    $s = Get-SearchSettings
    if ($null -ne $obj -and -not $Always -and -not $s.enabled) { Send-Json $ctx 409 @{ error = 'Private web search is off. Turn it on in Chat settings or Code > Settings.'; reason = 'off' }; return }
    if (-not (Search-Installed)) { Send-Json $ctx 409 @{ error = 'Private web search is not installed on your computer yet.'; setup = $true; reason = 'setup' }; return }
    if (-not (Port-Listening $SearchHelper) -or -not (Test-Path -LiteralPath $SearchKeyFile)) {
        if ($NoStart) { Send-Json $ctx 200 @{ stage = 'off'; error = ''; route = $s.route }; return }
        Start-SearchHelper
        Send-Json $ctx 503 @{ starting = $true; stage = 'starting'; error = 'Private search is starting.'; reason = 'starting' }; return
    }
    $method = if ($null -eq $obj) { [System.Net.Http.HttpMethod]::Get } else { [System.Net.Http.HttpMethod]::Post }
    $msg = New-Object System.Net.Http.HttpRequestMessage($method, "$SearchHelper$path")
    if ($null -ne $obj) { $msg.Content = New-Object System.Net.Http.StringContent($Json.Serialize($obj), $Utf8, 'application/json') }
    $task = $null
    try {
        [void]$msg.Headers.TryAddWithoutValidation('X-Northstar-Key', ([IO.File]::ReadAllText($SearchKeyFile)).Trim())
        $task = $SearchHttp.SendAsync($msg)
    } catch {}
    if (-not $task) { Send-Json $ctx 503 @{ error = "Couldn't reach private search on your computer. Nothing was sent."; reason = 'broken' }; return }
    Park $ctx $task ${function:Search-Done} $null 130
}
function Search-Done($ctx, $task, $st, $late) {
    if ($late -or $task.Status -ne 'RanToCompletion' -or -not $task.Result) { Send-Json $ctx 504 @{ error = "Private search didn't answer in time. Nothing else was tried."; reason = 'timeout' }; return }
    $r = $task.Result
    Send $ctx ([int]$r.StatusCode) ($r.Content.ReadAsByteArrayAsync().Result) 'application/json; charset=utf-8'
}
function Handle-Search($ctx, $m, $path) {
    if ($path -eq '/gw/search') {
        if ($m -eq 'POST') {
            $d = Read-Json $ctx
            $s = Merge-SearchSettings (Get-SearchSettings) $d
            if ($d['proxy'] -is [string] -and $d['proxy'] -and -not (Test-SearchProxy $d['proxy'])) {
                Send-Json $ctx 400 @{ error = 'Use a proxy address like socks5h://127.0.0.1:1080 (socks5h, socks5, http or https, with a port).' }; return $true
            }
            if ($d['route'] -eq 'proxy' -and $s.route -ne 'proxy') { Send-Json $ctx 400 @{ error = 'Enter the proxy address first.' }; return $true }
            try { Save-SearchSettings $s } catch { Send-Json $ctx 500 @{ error = "Couldn't save the settings: $($_.Exception.Message)" }; return $true }
            Log "search settings: enabled=$($s.enabled) route=$($s.route) preview=$($s.preview) fetch=$($s.fetch) engines=$(@($s.engines) -join ',')"
        } elseif ($m -ne 'GET') { Send-Json $ctx 405 @{ error = 'method' }; return $true }
        Send-Json $ctx 200 (Search-SettingsOut); return $true
    }
    if ($m -eq 'GET' -and $path -eq '/gw/search/status') { Search-Forward $ctx '/status' $null -NoStart; return $true }
    if ($m -ne 'POST') { return $false }
    switch ($path) {
        { $_ -in '/gw/search/query', '/gw/agent/search' } {
            $d = Read-Json $ctx
            $n = if ($d['n'] -is [int]) { [int]$d['n'] } else { 8 }
            Search-Forward $ctx '/search' @{ q = ([string]$d['q']); n = $n }; return $true
        }
        { $_ -in '/gw/search/fetch', '/gw/agent/fetch' } {
            $d = Read-Json $ctx
            $mc = if ($d['max_chars'] -is [int]) { [int]$d['max_chars'] } else { 12000 }
            Search-Forward $ctx '/fetch' @{ url = ([string]$d['url']); max_chars = $mc }; return $true
        }
        '/gw/search/stop' {
            if (Port-Listening $SearchHelper) { Search-Forward $ctx '/stop' @{} -NoStart -Always; return $true }
            Send-Json $ctx 200 @{ ok = $true }; return $true
        }
    }
    return $false
}
