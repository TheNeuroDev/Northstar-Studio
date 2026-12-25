# C:\Northstar\Engine\gw\llmstream.ps1 - dot-sourced by C:\Northstar\Engine\gateway.ps1 (shares its variables and functions).
# ---------------- Chat answers that survive a dropped connection ----------------
# A phone that locks, switches apps or changes network drops its connection mid-answer. So the answer is read
# from llama-server by a background "pump" that keeps every SSE line in memory, and the page reads it from here,
# reconnecting with ?from=<lines it already has>. The answer only stops early on /gw/llm/stop, or when the same
# chat starts another one. (HttpListener ignores write errors here, so a vanished reader can't be noticed.)
#   POST /gw/llm/start?id=<id>                   body = the chat completion request; header X-Northstar-Chat
#   GET  /gw/llm/stream/<id>?from=N&c=<client>   SSE: the data: lines from line N on, ": ping" every 8 s
#   POST /gw/llm/stop {id}
# Debug log for Chat (no message text): what the page saw (POST /gw/debug) beside what the gateway saw, per device.
$ChatLogFile = "$LogDir\chat-debug.log"
function Chat-Log($who, $msg) {
    try {
        if ((Test-Path $ChatLogFile) -and (Get-Item $ChatLogFile).Length -gt 3MB) { Move-Item $ChatLogFile "$ChatLogFile.old" -Force }
        [IO.File]::AppendAllText($ChatLogFile, "$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss.fff') [$who] $msg`r`n", $Utf8)
    } catch {}
}
function Caller($ctx) {   # the device's tailnet address (tailscale serve adds it), else 'local'.
    # X-Forwarded-For is set by the client and can be forged: a hint for the log, never an identity.
    $f = [string]$ctx.Request.Headers['X-Forwarded-For']
    if ($f -match '^[0-9a-fA-F.:]{3,45}$') { return "$f (unverified)" }
    return 'local'
}
$Streams = @{}
$StreamPool = [RunspaceFactory]::CreateRunspacePool(1, 24)
$StreamPool.Open()
$PumpScript = {
    param($ctx, $target, $st, $max)
    $end = 'data: [DONE]'
    $fail = { param($msg) 'data: ' + (ConvertTo-Json -Compress @{ error = @{ message = [string]$msg } }) }
    $cut = 'The model stopped before finishing. Press Regenerate to try again.'
    $rd = $null; $r = $null
    try {
        $ms = New-Object IO.MemoryStream
        $bodyOk = $false; $tooBig = $false
        # Capped while copying (limit: northstar.json bodyMaxMb), so a lying Content-Length or a chunked stream
        # cannot fill the gateway's memory.
        try {
            if ($ctx.Request.ContentLength64 -gt $max) { $tooBig = $true }
            else {
                $in = $ctx.Request.InputStream; $cbuf = New-Object byte[] 262144; $total = [long]0
                while (($n = $in.Read($cbuf, 0, $cbuf.Length)) -gt 0) {
                    $total += $n
                    if ($total -gt $max) { $tooBig = $true; break }
                    $ms.Write($cbuf, 0, $n)
                }
                $bodyOk = $ms.Length -gt 0
            }
        } catch {}
        $b = [Text.Encoding]::UTF8.GetBytes($(if ($tooBig) { '{"error":"That request is too big."}' } elseif ($bodyOk) { '{"ok":true}' } else { '{"error":"empty request"}' }))
        try {
            $ctx.Response.StatusCode = $(if ($tooBig) { 413 } elseif ($bodyOk) { 202 } else { 400 }); $ctx.Response.ContentType = 'application/json'
            $ctx.Response.OutputStream.Write($b, 0, $b.Length)
        } catch {}
        try { $ctx.Response.Close() } catch {}
        if ($tooBig) { throw 'The request was too big.' }
        if (-not $bodyOk) { throw 'The request did not arrive.' }
        $w = [Net.HttpWebRequest]::Create([string]$target)
        $w.Method = 'POST'; $w.ContentType = 'application/json'; $w.KeepAlive = $false; $w.Proxy = $null
        $w.Timeout = 10800000; $w.ReadWriteTimeout = 10800000; $w.ServicePoint.Expect100Continue = $false
        $w.ContentLength = $ms.Length
        $st.req = $w
        if ($st.cancel) { throw 'stopped' }
        $o = $w.GetRequestStream(); $ms.WriteTo($o); $o.Close()
        $r = $w.GetResponse()
        $rd = New-Object IO.StreamReader($r.GetResponseStream(), [Text.Encoding]::UTF8)
        $sawDone = $false
        while ($null -ne ($line = $rd.ReadLine())) {
            if (-not $line.StartsWith('data:')) { continue }
            if ($line.Substring(5).Trim() -eq '[DONE]') { $sawDone = $true; continue }
            [void]$st.lines.Add($line)
        }
        if (-not $sawDone -and -not $st.cancel) { $end = & $fail $cut }
    } catch {
        if (-not $st.cancel) {
            $e = $_.Exception
            while ($e.InnerException -and $e -isnot [Net.WebException]) { $e = $e.InnerException }
            $msg = $(if ($st.lines.Count) { $cut } else { 'The chat model is not running.' })
            if ($e -is [Net.WebException] -and $e.Response) {
                $msg = "The model answered HTTP $([int]$e.Response.StatusCode)"
                try {
                    $t = (New-Object IO.StreamReader($e.Response.GetResponseStream(), [Text.Encoding]::UTF8)).ReadToEnd()
                    $j = $t | ConvertFrom-Json; if ($j.error.message) { $msg = $j.error.message }
                } catch {}
            }
            $end = & $fail $msg
        }
    } finally {
        $w2 = $st.req; if ($w2) { try { $w2.Abort() } catch {} }
        try { if ($rd) { $rd.Dispose() } } catch {}
        [void]$st.lines.Add($end)
        $st.ended = [DateTime]::UtcNow; $st.req = $null
        $st.done = $true      # last: readers take this as "lines is complete"
    }
}
$StreamReadScript = {
    param($ctx, $st, $from, $client, $turn)
    $res = $ctx.Response
    try {
        $res.ContentType = 'text/event-stream'; $res.Headers['Cache-Control'] = 'no-store'; $res.Headers['X-Accel-Buffering'] = 'no'
        $res.SendChunked = $true
        # A phone that stops reading is cut off after 2 minutes, so it can't hold a slot for good; it reconnects where it left off.
        $put = { param($s) $b = [Text.Encoding]::UTF8.GetBytes($s)
            if (-not $res.OutputStream.WriteAsync($b, 0, $b.Length).Wait(120000)) { $res.Abort(); throw 'the client stopped reading' }
            $res.OutputStream.Flush() }
        & $put ": ok`n`n"
        $last = [DateTime]::UtcNow
        while ($st.readers[$client] -eq $turn) {      # a newer connection from the same page replaces this one
            $done = $st.done; $n = $st.lines.Count
            if ($from -lt $n) {
                $sb = New-Object Text.StringBuilder
                while ($from -lt $n) { [void]$sb.Append($st.lines[$from]).Append("`n`n"); $from++ }
                & $put $sb.ToString(); $last = [DateTime]::UtcNow
            } elseif ($done) { break }
            else {
                if (([DateTime]::UtcNow - $last).TotalSeconds -gt 8) { & $put ": ping`n`n"; $last = [DateTime]::UtcNow }
                Start-Sleep -Milliseconds 60
            }
        }
    } catch {} finally { try { $res.Close() } catch {} }
}
function Stop-LlmStream($st) {
    if ($st.done) { return }
    $st.cancel = $true
    $w = $st.req; if ($w) { try { $w.Abort() } catch {} }      # closes the upstream request: llama-server stops
}
function Start-LlmJob($script, $argList, $chat) {
    $ps = [PowerShell]::Create()
    $ps.RunspacePool = $StreamPool
    [void]$ps.AddScript($script)
    foreach ($a in $argList) { [void]$ps.AddArgument($a) }
    [void]$LlmJobs.Add(@{ ps = $ps; handle = $ps.BeginInvoke(); chat = $chat })
}
function Handle-LlmStream($ctx, $m, $path) {
    $req = $ctx.Request
    if ($m -eq 'POST' -and $path -eq '/gw/llm/start') {
        $id = [string]$req.QueryString['id']
        if ($id -notmatch '^s_[A-Za-z0-9]{8,40}$' -or $Streams.ContainsKey($id)) { Send-Json $ctx 400 @{ error = 'bad stream id' }; return $true }
        $chat = [string]$req.Headers['X-Northstar-Chat']
        if ($chat -notmatch '^c_[A-Za-z0-9]{6,40}$') { $chat = $null }
        foreach ($k in @($Streams.Keys)) {
            $s = $Streams[$k]
            if ($s.done) { if (([DateTime]::UtcNow - $s.ended).TotalMinutes -gt 60) { $Streams.Remove($k) } }
            elseif ($chat -and $s.chat -eq $chat) { Stop-LlmStream $s }
        }
        $st = [hashtable]::Synchronized(@{ chat = $chat; lines = [Collections.ArrayList]::Synchronized((New-Object Collections.ArrayList))
                done = $false; ended = $null; cancel = $false; req = $null; readers = [hashtable]::Synchronized(@{}) })
        $Streams[$id] = $st
        Chat-Log (Caller $ctx) "start $id"
        Start-LlmJob $PumpScript @($ctx, "$Llm/v1/chat/completions", $st, $BodyMax) $chat
        return $true
    }
    if ($m -eq 'GET' -and $path -match '^/gw/llm/stream/(s_[A-Za-z0-9]{8,40})$') {
        $sid = $Matches[1]; $st = $Streams[$sid]
        if (-not $st) { Chat-Log (Caller $ctx) "read of unknown $sid"; Send-Json $ctx 404 @{ error = 'That answer is no longer on your computer. Press Regenerate.' }; return $true }
        $from = 0; [void][int]::TryParse([string]$req.QueryString['from'], [ref]$from); if ($from -lt 0) { $from = 0 }
        $client = [string]$req.QueryString['c']; if ($client -notmatch '^[A-Za-z0-9]{1,24}$') { $client = 'x' }
        $turn = [int]$st.readers[$client] + 1; $st.readers[$client] = $turn
        Chat-Log (Caller $ctx) "read $sid from=$from have=$($st.lines.Count) done=$($st.done) connection=$turn"
        Start-LlmJob $StreamReadScript @($ctx, $st, $from, $client, $turn) $null
        return $true
    }
    if ($m -eq 'POST' -and $path -eq '/gw/llm/stop') {
        $d = Read-Json $ctx; $st = $Streams[[string]$d['id']]
        Chat-Log (Caller $ctx) "stop $([string]$d['id'] -replace '[^A-Za-z0-9_]', '')"
        if ($st) { Stop-LlmStream $st }
        Send-Json $ctx 200 @{ ok = $true }; return $true
    }
    return $false
}
function Handle-Debug($ctx) {      # {lines: [text]}: at most 64 KB, one log line each
    if ($ctx.Request.ContentLength64 -gt 65536 -or $ctx.Request.ContentLength64 -lt 0) { Send-Json $ctx 413 @{ error = 'too big' }; return }
    $who = Caller $ctx; $d = Read-Json $ctx; $n = 0
    foreach ($l in @($d['lines'])) {
        if ($n++ -ge 200) { break }
        $t = ([string]$l) -replace '[\x00-\x1f\x7f]', ' '
        Chat-Log $who ('page ' + $t.Substring(0, [Math]::Min(400, $t.Length)))
    }
    Send-Json $ctx 200 @{ ok = $true }
}
