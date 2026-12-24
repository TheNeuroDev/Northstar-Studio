# C:\Northstar\Engine\tools\magnitude-bridge.ps1 - puts Magnitude (magnitude.dev) where llama-server would be, so Chat, Code
# (OpenCode) and Clip reach it at the same address with the same model names. mode.ps1 starts it when northstar.json
# says "llmEngine": "magnitude" (Manage > Chat & Code engine) and stops it with the other engines.
#   powershell -NoProfile -ExecutionPolicy Bypass -File magnitude-bridge.ps1 -Port 8099 -Upstream http://127.0.0.1:10100 -Model <Magnitude ID>
# What it does to each request on 127.0.0.1:<Port>:
#   /v1/messages[/count_tokens]       -> <Upstream>/inference/anthropic/v1/messages[...]   (Anthropic style)
#   /v1/<rest>, /chat/completions ... -> <Upstream>/inference/v1/<rest>                     (OpenAI style)
#   the body's top-level "model" (northstar-chat / northstar-code, as llama-server's aliases) -> -Model
#   chat_template_kwargs.enable_thinking = false (llama.cpp's way to skip thinking) -> reasoning_effort "none" instead (Magnitude refuses both)
#   GET /health    503 until the model has answered once (mode.ps1 sends that first request), then Magnitude's /health
#   GET /v1/models the aliases, like llama-server;  GET /props  the context size Northstar was given (-Ctx) and no vision
# A plain TCP listener (no http.sys), so it needs no URL reservation or admin rights. Loopback only, like llama-server.
# Each connection carries one request ("Connection: close"); answers stream through as they come, and a caller that
# hangs up ends the upstream request, so Magnitude stops writing.
param(
    [int]$Port = 8099,
    [string]$Upstream = 'http://127.0.0.1:10100',
    [Parameter(Mandatory = $true)][string]$Model,
    [string]$Aliases = 'northstar-chat,northstar-code',
    [int]$MaxBodyMb = 64,
    [int]$Ctx = 0
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Net.Http
if ($Model -notmatch '^[A-Za-z0-9][A-Za-z0-9._:/@+=~-]{0,299}$') { Write-Output "bad model id: $Model"; exit 1 }
$Upstream = $Upstream.TrimEnd('/')
function Say($m) { Write-Output "$((Get-Date).ToString('s')) $m" }

# Shared with the request runspaces.
$S = [hashtable]::Synchronized(@{ warm = $false; upstream = $Upstream; model = $Model; aliases = @($Aliases -split ',' | Where-Object { $_ })
                                   maxBody = [long]$MaxBodyMb * 1MB; ctx = $Ctx })
$S.http = New-Object System.Net.Http.HttpClient((New-Object System.Net.Http.HttpClientHandler -Property @{ UseProxy = $false; AutomaticDecompression = 'None' }))
$S.http.Timeout = [TimeSpan]::FromHours(3)

$Handle = {
    param($client, $S)
    $ErrorActionPreference = 'Stop'   # a runspace starts at Continue, where a failing .Result only gives $null
    $ns = $null; $up = $null; $resp = $null
    $enc = [Text.Encoding]::UTF8
    try {
        $client.NoDelay = $true
        $ns = $client.GetStream(); $ns.ReadTimeout = 60000; $ns.WriteTimeout = 120000
        function Send-Head($code, $reason, $type, [long]$len) {
            $h = "HTTP/1.1 $code $reason`r`nContent-Type: $type`r`nCache-Control: no-store`r`nConnection: close`r`n"
            if ($len -ge 0) { $h += "Content-Length: $len`r`n" }
            $b = [Text.Encoding]::ASCII.GetBytes($h + "`r`n"); $ns.Write($b, 0, $b.Length)
        }
        function Send-Json($code, $reason, $text) {
            $b = $enc.GetBytes($text); Send-Head $code $reason 'application/json; charset=utf-8' $b.Length; $ns.Write($b, 0, $b.Length); $ns.Flush()
        }
        function Send-Error($code, $reason, $msg) {
            Send-Json $code $reason ('{"error":{"code":' + $code + ',"message":' + (ConvertTo-Json ([string]$msg) -Compress) + ',"type":"northstar_bridge"}}')
        }
        # The request head: up to 64 KB, ending in an empty line.
        $buf = New-Object byte[] 65536; $got = 0; $end = -1
        while ($end -lt 0) {
            if ($got -ge $buf.Length) { Send-Error 431 'Request Header Fields Too Large' 'request head too big'; return }
            $n = $ns.Read($buf, $got, $buf.Length - $got); if ($n -le 0) { return }
            $from = [Math]::Max(0, $got - 3); $got += $n
            for ($i = $from; $i -le $got - 4; $i++) { if ($buf[$i] -eq 13 -and $buf[$i + 1] -eq 10 -and $buf[$i + 2] -eq 13 -and $buf[$i + 3] -eq 10) { $end = $i; break } }
        }
        $lines = [Text.Encoding]::ASCII.GetString($buf, 0, $end) -split "`r`n"
        $first = $lines[0] -split ' '
        if ($first.Count -lt 3) { Send-Error 400 'Bad Request' 'bad request line'; return }
        $method = $first[0].ToUpperInvariant(); $target = $first[1]
        $hd = @{}
        foreach ($l in $lines[1..($lines.Count - 1)]) { $c = $l.IndexOf(':'); if ($c -gt 0) { $hd[$l.Substring(0, $c).Trim().ToLowerInvariant()] = $l.Substring($c + 1).Trim() } }
        # The body: what came with the head, then the rest by Content-Length, or decoded from chunks.
        $rest = New-Object IO.MemoryStream; $rest.Write($buf, $end + 4, $got - $end - 4); $rest.Position = 0
        $body = New-Object IO.MemoryStream
        $readByte = { $b = $rest.ReadByte(); if ($b -lt 0) { $one = New-Object byte[] 1; if ($ns.Read($one, 0, 1) -le 0) { throw 'connection closed' }; $b = $one[0] }; $b }
        $readN = { param([long]$count)
            $tmp = New-Object byte[] 65536
            while ($count -gt 0) {
                $want = [int][Math]::Min($tmp.Length, $count)
                $n = $rest.Read($tmp, 0, $want); if ($n -le 0) { $n = $ns.Read($tmp, 0, $want) }
                if ($n -le 0) { throw 'connection closed' }
                if ($body.Length + $n -gt $S.maxBody) { throw 'too-big' }
                $body.Write($tmp, 0, $n); $count -= $n
            } }
        $readLine = { $sb = New-Object Text.StringBuilder; while ($true) { $b = & $readByte; if ($b -eq 10) { break }; if ($b -ne 13) { [void]$sb.Append([char]$b) }; if ($sb.Length -gt 4096) { throw 'bad chunk' } }; $sb.ToString() }
        try {
            if ($hd['transfer-encoding'] -match 'chunked') {
                while ($true) {
                    $size = [Convert]::ToInt64((& $readLine).Split(';')[0].Trim(), 16)
                    if ($size -eq 0) { while ((& $readLine) -ne '') {}; break }
                    & $readN $size; [void](& $readLine)
                }
            } elseif ($hd['content-length']) {
                $len = [long]$hd['content-length']
                if ($len -gt $S.maxBody) { throw 'too-big' }
                & $readN $len
            }
        } catch {
            if ("$_" -eq 'too-big') { Send-Error 413 'Payload Too Large' 'That request is too big.' } else { Send-Error 400 'Bad Request' "could not read the request body: $_" }
            return
        }
        $q = $target.IndexOf('?'); $path = if ($q -ge 0) { $target.Substring(0, $q) } else { $target }; $query = if ($q -ge 0) { $target.Substring($q) } else { '' }

        # Answered here.
        if ($method -eq 'GET' -and $path -in '/health', '/v1/health') {
            if (-not $S.warm) { Send-Json 503 'Service Unavailable' '{"error":{"code":503,"message":"Loading model","type":"unavailable_error"}}'; return }
            $ok = $false; try { $t = $S.http.GetAsync("$($S.upstream)/health"); $ok = $t.Wait(5000) -and $t.Result.IsSuccessStatusCode } catch {}
            if ($ok) { Send-Json 200 'OK' '{"status":"ok"}' } else { Send-Json 503 'Service Unavailable' '{"error":{"code":503,"message":"Magnitude is not answering","type":"unavailable_error"}}' }
            return
        }
        if ($method -eq 'GET' -and $path -in '/v1/models', '/models') {
            $data = @($S.aliases | ForEach-Object { '{"id":' + (ConvertTo-Json $_ -Compress) + ',"object":"model","owned_by":"northstar","meta":{"engine":"magnitude","model":' + (ConvertTo-Json $S.model -Compress) + '}}' })
            Send-Json 200 'OK' ('{"object":"list","data":[' + ($data -join ',') + ']}'); return
        }
        if ($method -eq 'GET' -and $path -eq '/props') {   # Chat reads the context size and whether it can attach images here
            Send-Json 200 'OK' ('{"n_ctx":' + $S.ctx + ',"default_generation_settings":{"n_ctx":' + $S.ctx + '},"modalities":{"vision":false},"engine":"magnitude"}'); return
        }
        # Passed on to Magnitude.
        $to = $null
        if ($path -like '/v1/messages*') { $to = '/inference/anthropic' + $path }
        elseif ($path -like '/v1/*') { $to = '/inference' + $path }
        elseif ($path -in '/chat/completions', '/completions', '/embeddings', '/responses') { $to = '/inference/v1' + $path }
        if (-not $to) { Send-Error 404 'Not Found' "$path is not available with Magnitude"; return }
        $bytes = $body.ToArray()
        if ($bytes.Length -and ($hd['content-type'] -match 'json' -or -not $hd['content-type'])) {
            # Swap the model name. Parsed, not searched with a pattern: "model" can also appear inside the messages.
            try {
                $text = $enc.GetString($bytes)
                if ($S.ser) { $ser = New-Object System.Web.Script.Serialization.JavaScriptSerializer; $ser.MaxJsonLength = [int]::MaxValue; $ser.RecursionLimit = 512; $d = $ser.DeserializeObject($text) }
                else { $d = ConvertFrom-Json $text -AsHashtable }   # PowerShell 7 (no System.Web.Extensions there)
                if ($d -is [System.Collections.IDictionary]) {
                    $d['model'] = $S.model
                    $k = $d['chat_template_kwargs']
                    if ($k -is [System.Collections.IDictionary] -and $k.ContainsKey('enable_thinking')) {
                        if ($k['enable_thinking'] -eq $false -and -not $d.ContainsKey('reasoning_effort')) { $d['reasoning_effort'] = 'none' }
                        # Magnitude refuses a request that has both (400 "reasoning_effort conflicts").
                        if ($d.ContainsKey('reasoning_effort')) { [void]$k.Remove('enable_thinking'); if (-not $k.Count) { [void]$d.Remove('chat_template_kwargs') } }
                    }
                    $out = if ($S.ser) { $ser.Serialize($d) } else { ConvertTo-Json $d -Depth 100 -Compress }
                    $bytes = $enc.GetBytes($out)
                }
            } catch {}   # not JSON after all: passed on as it is
        }
        $msg = New-Object System.Net.Http.HttpRequestMessage((New-Object System.Net.Http.HttpMethod($method)), "$($S.upstream)$to$query")
        if ($bytes.Length -or $method -in 'POST', 'PUT', 'PATCH') {
            $msg.Content = New-Object System.Net.Http.ByteArrayContent(, $bytes)
            $msg.Content.Headers.ContentType = [System.Net.Http.Headers.MediaTypeHeaderValue]::Parse($(if ($hd['content-type']) { $hd['content-type'] } else { 'application/json' }))
        }
        foreach ($h in 'accept', 'anthropic-version', 'anthropic-beta') { if ($hd[$h]) { [void]$msg.Headers.TryAddWithoutValidation($h, $hd[$h]) } }
        try { $resp = $S.http.SendAsync($msg, [System.Net.Http.HttpCompletionOption]::ResponseHeadersRead).GetAwaiter().GetResult() }
        catch { Send-Error 502 'Bad Gateway' "Magnitude is not answering at $($S.upstream) (is it running?)"; return }
        $code = [int]$resp.StatusCode
        if ($code -ge 200 -and $code -lt 300 -and $to -match '/(chat/)?completions$|/messages$|/responses$') { $S.warm = $true }
        $type = if ($resp.Content.Headers.ContentType) { $resp.Content.Headers.ContentType.ToString() } else { 'application/json' }
        $len = if ($resp.Content.Headers.ContentLength -ne $null) { [long]$resp.Content.Headers.ContentLength } else { -1 }
        Send-Head $code $resp.ReasonPhrase $type $len; $ns.Flush()
        $up = $resp.Content.ReadAsStreamAsync().GetAwaiter().GetResult()
        $chunk = New-Object byte[] 8192
        while (($n = $up.Read($chunk, 0, $chunk.Length)) -gt 0) { $ns.Write($chunk, 0, $n); $ns.Flush() }   # throws when the caller has gone
    } catch {
    } finally {
        if ($up) { try { $up.Dispose() } catch {} }
        if ($resp) { try { $resp.Dispose() } catch {} }   # ends the upstream request if it is still running
        try { $client.Close() } catch {}
    }
}

$S.ser = $true; try { Add-Type -AssemblyName System.Web.Extensions } catch { $S.ser = $false }
$iss = [System.Management.Automation.Runspaces.InitialSessionState]::CreateDefault()
$pool = [RunspaceFactory]::CreateRunspacePool(1, 16, $iss, $Host); $pool.Open()
$jobs = New-Object System.Collections.ArrayList
$listener = New-Object System.Net.Sockets.TcpListener([System.Net.IPAddress]::Loopback, $Port)
try { $listener.Start() } catch { Say "cannot listen on 127.0.0.1:${Port}: $($_.Exception.Message)"; exit 1 }
Say "listening on 127.0.0.1:$Port -> $Upstream, model $Model (aliases $Aliases)"
while ($true) {
    $task = $listener.AcceptTcpClientAsync()
    while (-not $task.Wait(1000)) {
        for ($i = $jobs.Count - 1; $i -ge 0; $i--) { $j = $jobs[$i]; if ($j.h.IsCompleted) { try { [void]$j.ps.EndInvoke($j.h) } catch {}; $j.ps.Dispose(); $jobs.RemoveAt($i) } }
    }
    $ps = [PowerShell]::Create(); $ps.RunspacePool = $pool
    [void]$ps.AddScript($Handle).AddArgument($task.Result).AddArgument($S)
    [void]$jobs.Add(@{ ps = $ps; h = $ps.BeginInvoke() })
}
