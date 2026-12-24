# The Magnitude bridge (desktop\tools\magnitude-bridge.ps1) against a fake Magnitude: paths, the model name swap,
# streaming, /health before and after the first answer, size limit, chunked bodies, a caller hanging up.
# No desktop, no GPU, no Magnitude, no network.   powershell -ExecutionPolicy Bypass -File tests\magnitude_bridge_test.ps1
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Net.Http
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
function Free-Port { $l = New-Object Net.Sockets.TcpListener([Net.IPAddress]::Loopback, 0); $l.Start(); $p = $l.LocalEndpoint.Port; $l.Stop(); return $p }
$bridge = Join-Path (Split-Path -Parent $PSScriptRoot) 'desktop\tools\magnitude-bridge.ps1'
$ID = 'hf:example/Test-Model-GGUF/Test-Model-Q4_K_M.gguf'

# A fake Magnitude: records each request, answers like its API (a stream comes in 3 parts, 400 ms apart).
$up = Free-Port; $port = Free-Port
$Log = [hashtable]::Synchronized(@{ reqs = [System.Collections.ArrayList]::Synchronized((New-Object System.Collections.ArrayList)); aborted = 0; stop = $false })
$fake = [PowerShell]::Create()
[void]$fake.AddScript({
    param($port, $Log)
    $l = New-Object Net.Sockets.TcpListener([Net.IPAddress]::Loopback, $port); $l.Start()
    while (-not $Log.stop) {
        if (-not $l.Pending()) { Start-Sleep -Milliseconds 20; continue }
        $c = $l.AcceptTcpClient(); $s = $c.GetStream(); $s.ReadTimeout = 5000
        try {
            $buf = New-Object byte[] 4194304; $got = 0; $end = -1
            while ($end -lt 0) { $n = $s.Read($buf, $got, $buf.Length - $got); if ($n -le 0) { break }; $got += $n
                $t = [Text.Encoding]::ASCII.GetString($buf, 0, $got); $end = $t.IndexOf("`r`n`r`n") }
            $head = [Text.Encoding]::ASCII.GetString($buf, 0, $end); $len = 0
            if ($head -match '(?im)^content-length:\s*(\d+)') { $len = [int]$Matches[1] }
            while ($got -lt $end + 4 + $len) { $n = $s.Read($buf, $got, $buf.Length - $got); if ($n -le 0) { break }; $got += $n }
            $body = [Text.Encoding]::UTF8.GetString($buf, $end + 4, $len)
            $line = ($head -split "`r`n")[0] -split ' '
            [void]$Log.reqs.Add(@{ method = $line[0]; path = $line[1]; head = $head; body = $body })
            $send = { param($code, $type, $text) $b = [Text.Encoding]::UTF8.GetBytes($text)
                $h = [Text.Encoding]::ASCII.GetBytes("HTTP/1.1 $code X`r`nContent-Type: $type`r`nContent-Length: $($b.Length)`r`nConnection: close`r`n`r`n"); $s.Write($h, 0, $h.Length); $s.Write($b, 0, $b.Length) }
            if ($line[1] -eq '/health') { & $send 200 'application/json' '{"status":"ok"}' }
            elseif ($body -match '"stream"\s*:\s*true') {
                $h = [Text.Encoding]::ASCII.GetBytes("HTTP/1.1 200 OK`r`nContent-Type: text/event-stream`r`nConnection: close`r`n`r`n"); $s.Write($h, 0, $h.Length)
                try {
                    $parts = if ($body -match 'long story') { 1..20 } else { 1..3 }
                    foreach ($i in $parts) { $b = [Text.Encoding]::UTF8.GetBytes("data: {""part"":$i}`n`n"); $s.Write($b, 0, $b.Length); $s.Flush(); Start-Sleep -Milliseconds 400 }
                    $b = [Text.Encoding]::UTF8.GetBytes("data: [DONE]`n`n"); $s.Write($b, 0, $b.Length)
                } catch { $Log.aborted++ }
            }
            elseif ($line[1] -like '/inference/*') { & $send 200 'application/json' '{"choices":[{"message":{"content":"hello"}}]}' }
            else { & $send 404 'application/json' '{"error":"no"}' }
        } catch {} finally { try { $c.Close() } catch {} }
    }
    $l.Stop()
}).AddArgument($up).AddArgument($Log)

$shell = (Get-Process -Id $PID).Path
$out = [IO.Path]::GetTempFileName()
$hide = @{}; if ($IsWindows -ne $false) { $hide.WindowStyle = 'Hidden' }   # PowerShell 7 elsewhere has no window style
$proc = Start-Process -FilePath $shell -PassThru @hide -RedirectStandardOutput $out -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $bridge,
    '-Port', $port, '-Upstream', "http://127.0.0.1:$up", '-Model', $ID, '-Aliases', 'northstar-chat,northstar-code', '-MaxBodyMb', '1', '-Ctx', '32768')
$fakeRun = $fake.BeginInvoke()   # after the bridge: a process started later inherits this listener on Windows, and the port would stay open once the fake stops
$http = New-Object System.Net.Http.HttpClient((New-Object System.Net.Http.HttpClientHandler -Property @{ UseProxy = $false })); $http.Timeout = [TimeSpan]::FromSeconds(30)
$Base = "http://127.0.0.1:$port"
function Post($path, $json, $headers) {
    $m = New-Object System.Net.Http.HttpRequestMessage([System.Net.Http.HttpMethod]::Post, "$Base$path")
    $m.Content = New-Object System.Net.Http.StringContent($json, [Text.Encoding]::UTF8, 'application/json')
    if ($headers) { foreach ($k in $headers.Keys) { [void]$m.Headers.TryAddWithoutValidation($k, $headers[$k]) } }
    return $http.SendAsync($m).GetAwaiter().GetResult()
}
function Last { return $Log.reqs[$Log.reqs.Count - 1] }

try {
    $up200 = $false; for ($i = 0; $i -lt 60 -and -not $up200; $i++) { Start-Sleep -Milliseconds 250; try { $up200 = $http.GetAsync("$Base/v1/models").Result.IsSuccessStatusCode } catch {} }
    Check 'the bridge starts and listens' $up200
    $r = $http.GetAsync("$Base/health").Result; Check '/health is 503 until the model has answered (page shows loading)' ([int]$r.StatusCode -eq 503)
    $m = $http.GetAsync("$Base/v1/models").Result.Content.ReadAsStringAsync().Result
    Check '/v1/models lists the aliases, like llama-server' ($m -match '"id":"northstar-chat"' -and $m -match '"id":"northstar-code"')

    $r = Post '/v1/chat/completions' '{"model":"northstar-chat","messages":[{"role":"user","content":"write {\"model\":\"keep-me\"} as text"}],"temperature":0.7,"chat_template_kwargs":{"enable_thinking":false}}'
    $q = Last
    Check 'OpenAI requests go to /inference/v1' ([int]$r.StatusCode -eq 200 -and $q.path -eq '/inference/v1/chat/completions')
    Check 'the model name becomes the Magnitude ID' ($q.body -match ('"model":"' + [regex]::Escape($ID) + '"'))
    Check 'a "model" inside the messages is left alone' ($q.body -match 'keep-me')
    Check 'thinking off asks Magnitude for no reasoning, in one way only (it refuses two)' ($q.body -match '"reasoning_effort":"none"' -and $q.body -notmatch 'enable_thinking|chat_template_kwargs' -and $q.body -match '"temperature":0.7')
    Check 'the answer comes back' ($r.Content.ReadAsStringAsync().Result -match 'hello')
    $r = $http.GetAsync("$Base/health").Result; Check '/health is 200 after the first answer' ([int]$r.StatusCode -eq 200)

    # Streaming: the first part arrives long before the last.
    $m = New-Object System.Net.Http.HttpRequestMessage([System.Net.Http.HttpMethod]::Post, "$Base/v1/chat/completions")
    $m.Content = New-Object System.Net.Http.StringContent('{"model":"northstar-code","stream":true,"messages":[]}', [Text.Encoding]::UTF8, 'application/json')
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $r = $http.SendAsync($m, [System.Net.Http.HttpCompletionOption]::ResponseHeadersRead).Result
    $rd = New-Object IO.StreamReader($r.Content.ReadAsStreamAsync().Result)
    $firstAt = -1; $all = ''
    while ($null -ne ($ln = $rd.ReadLine())) { if ($firstAt -lt 0 -and $ln -like 'data:*') { $firstAt = $sw.ElapsedMilliseconds }; $all += $ln + "`n" }
    $total = $sw.ElapsedMilliseconds
    Check "a stream comes through as it is written (first part at $firstAt ms, done at $total ms)" ($firstAt -ge 0 -and $total - $firstAt -ge 600 -and $all -match '\[DONE\]' -and $r.Content.Headers.ContentType.MediaType -eq 'text/event-stream')

    $r = Post '/v1/messages' '{"model":"northstar-code","max_tokens":5,"messages":[]}' @{ 'anthropic-version' = '2023-06-01' }
    $q = Last
    Check 'Anthropic requests go to /inference/anthropic/v1/messages' ([int]$r.StatusCode -eq 200 -and $q.path -eq '/inference/anthropic/v1/messages' -and $q.head -match 'anthropic-version: 2023-06-01')

    # A chunked request body (some clients send one) is put back together.
    $c = New-Object Net.Sockets.TcpClient('127.0.0.1', $port); $s = $c.GetStream()
    $j = '{"model":"northstar-chat","messages":[]}'
    $raw = "POST /v1/chat/completions HTTP/1.1`r`nHost: x`r`nContent-Type: application/json`r`nTransfer-Encoding: chunked`r`n`r`n" + ('{0:x}' -f 10) + "`r`n" + $j.Substring(0, 10) + "`r`n" + ('{0:x}' -f ($j.Length - 10)) + "`r`n" + $j.Substring(10) + "`r`n0`r`n`r`n"
    $b = [Text.Encoding]::ASCII.GetBytes($raw); $s.Write($b, 0, $b.Length)
    $ans = (New-Object IO.StreamReader($s)).ReadToEnd(); $c.Close()
    Check 'a chunked request body arrives whole' ($ans -match '^HTTP/1.1 200' -and (Last).body -match [regex]::Escape($ID))

    $code = 0; try { $code = [int](Post '/v1/chat/completions' ('{"model":"northstar-chat","messages":[{"role":"user","content":"' + ('x' * 1100000) + '"}]}')).StatusCode } catch { $code = -1 }   # -1: cut off while still sending
    $n = $Log.reqs.Count
    Check "a request over the size limit is refused and not passed on ($code)" ($code -in 413, -1 -and (Last).body -notmatch 'xxxxx')
    $r = $http.GetAsync("$Base/slots").Result; Check 'a llama.cpp-only path says so (404)' ([int]$r.StatusCode -eq 404)
    $p = $http.GetAsync("$Base/props").Result.Content.ReadAsStringAsync().Result
    Check 'Chat reads the context size and no vision from /props' ($p -match '"n_ctx":32768' -and $p -match '"vision":false')

    # A caller that hangs up mid-answer ends the request to Magnitude.
    $c = New-Object Net.Sockets.TcpClient('127.0.0.1', $port); $s = $c.GetStream()
    $j = '{"model":"northstar-chat","stream":true,"messages":[{"role":"user","content":"long story"}]}'
    $b = [Text.Encoding]::ASCII.GetBytes("POST /v1/chat/completions HTTP/1.1`r`nHost: x`r`nContent-Type: application/json`r`nContent-Length: $($j.Length)`r`n`r`n$j"); $s.Write($b, 0, $b.Length)
    $tmp = New-Object byte[] 512; [void]$s.Read($tmp, 0, $tmp.Length); $c.Close()
    $gone = $false; for ($i = 0; $i -lt 40 -and -not $gone; $i++) { Start-Sleep -Milliseconds 250; $gone = $Log.aborted -gt 0 }
    Check 'a caller hanging up stops the answer upstream' $gone

    $Log.stop = $true; for ($i = 0; $i -lt 100 -and -not $fakeRun.IsCompleted; $i++) { Start-Sleep -Milliseconds 100 }
    $r = $null; try { $r = Post '/v1/chat/completions' '{"model":"northstar-chat","messages":[]}' } catch { "  (send failed: $($_.Exception.InnerException.InnerException.Message))" }; $t = if ($r) { $r.Content.ReadAsStringAsync().Result } else { '' }
    Check "Magnitude not running: a plain 502 ($([int]$r.StatusCode))" ([int]$r.StatusCode -eq 502 -and $t -match 'not answering')

    # Magnitude just started: its port is open but the API says 404 for a while (Wait-MagnitudeApi in mode.ps1).
    $ast = [System.Management.Automation.Language.Parser]::ParseFile((Resolve-Path (Join-Path $PSScriptRoot '..\desktop\mode.ps1')), [ref]$null, [ref]$null)
    foreach ($f in $ast.FindAll({ param($x) $x -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $x.Name -eq 'Wait-MagnitudeApi' }, $true)) { . ([scriptblock]::Create($f.Extent.Text)) }
    $cold = Free-Port; $Cs = [hashtable]::Synchronized(@{ n = 0; okFrom = 4; listFrom = 0; stop = $false })
    $slow = [PowerShell]::Create()
    [void]$slow.AddScript({
        param($port, $Cs)
        $l = New-Object Net.Sockets.TcpListener([Net.IPAddress]::Loopback, $port); $l.Start()
        while (-not $Cs.stop) {
            if (-not $l.Pending()) { Start-Sleep -Milliseconds 20; continue }
            $c = $l.AcceptTcpClient(); $s = $c.GetStream(); $s.ReadTimeout = 5000
            try { [void]$s.Read((New-Object byte[] 8192), 0, 8192); $Cs.n++
                $code = if ($Cs.n -ge $Cs.okFrom) { 200 } else { 404 }
                $t = if ($Cs.listFrom -and $Cs.n -ge $Cs.listFrom) { '{"data":[{"id":"hf:a/b/c.gguf"}]}' } else { '{"data":[]}' }
                $b = [Text.Encoding]::ASCII.GetBytes("HTTP/1.1 $code X`r`nContent-Type: application/json`r`nContent-Length: $($t.Length)`r`nConnection: close`r`n`r`n$t"); $s.Write($b, 0, $b.Length)
            } catch {} finally { $c.Close() }
        }
        $l.Stop()
    }).AddArgument($cold).AddArgument($Cs)
    $slowRun = $slow.BeginInvoke()
    try {
        $w = Wait-MagnitudeApi $cold 30; Check "waits while Magnitude's API still says 404 ($($Cs.n) requests)" ($w -eq $true -and $Cs.n -eq 4)
        $Cs.n = 0; $Cs.okFrom = 1; $Cs.listFrom = 3; $w = Wait-MagnitudeApi $cold 30 'hf:a/b/c.gguf'; Check "waits until the model is in Magnitude's list ($($Cs.n) requests)" ($w -eq $true -and $Cs.n -eq 3)
        $w = Wait-MagnitudeApi $cold 30 'hf:not/there.gguf' 2; Check 'a model that never shows up does not wait forever' ($w -eq $true)
        $Cs.okFrom = 1000000; $w = Wait-MagnitudeApi $cold 2; Check 'gives up when the API never comes' ($w -eq $false)
    } finally { $Cs.stop = $true; try { [void]$slow.EndInvoke($slowRun) } catch {}; $slow.Dispose() }
} finally {
    $Log.stop = $true
    if ($proc -and -not $proc.HasExited) { Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue }
    try { [void]$fake.EndInvoke($fakeRun) } catch {}; $fake.Dispose()
    if ($fails) { "  bridge log:"; Get-Content $out -ErrorAction SilentlyContinue | ForEach-Object { "    $_" } }
    Remove-Item $out -Force -ErrorAction SilentlyContinue
}
if ($fails) { "$fails check(s) failed"; exit 1 } else { 'all checks passed'; exit 0 }
