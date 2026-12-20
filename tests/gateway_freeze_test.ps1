# Checks that one slow request can't freeze the gateway for everyone else. No GPU use.
# Run it ON the host PC (through Tailscale serve a slow body may be buffered before it reaches the gateway):
#   powershell -ExecutionPolicy Bypass -File tests\gateway_freeze_test.ps1 [-Base http://127.0.0.1:1240]
# From a second machine: scp it to the host and run it there over ssh (see scripts\deploy.ps1 for the ssh target).
#
# 1. A client sends a POST body very slowly (like a phone on the relay). Meanwhile /gw/status must keep answering fast.
# 2. A normal small POST still works (the body is read ahead before the route runs).
# 3. A request proxied to an engine that isn't running fails fast with 503 instead of hanging.
param([string]$Base = 'http://127.0.0.1:1240', [int]$Seconds = 8)
$ErrorActionPreference = 'Stop'
$fail = 0
function Check($ok, $what) { Write-Host ("{0} {1}" -f $(if ($ok) { 'ok  ' } else { 'FAIL' }), $what); if (-not $ok) { $script:fail++ } }
function Timed($url, $method = 'GET', $body = $null) {
    $sw = [Diagnostics.Stopwatch]::StartNew(); $code = 0
    try {
        $p = @{ Uri = $url; Method = $method; UseBasicParsing = $true; TimeoutSec = 20; Headers = @{ Origin = $Base } }
        if ($body) { $p.Body = $body; $p.ContentType = 'application/json' }
        $code = (Invoke-WebRequest @p).StatusCode
    } catch { if ($_.Exception.Response) { $code = [int]$_.Exception.Response.StatusCode } }
    return @{ ms = $sw.ElapsedMilliseconds; code = $code }
}

# 1. Slow body.
$u = [Uri]$Base
$tcp = New-Object Net.Sockets.TcpClient($u.Host, $u.Port)
$net = $tcp.GetStream()
$len = 4000
$head = "POST /gw/voice/voices HTTP/1.1`r`nHost: $($u.Host)`r`nOrigin: $Base`r`nContent-Type: application/json`r`nContent-Length: $len`r`nConnection: close`r`n`r`n"
$hb = [Text.Encoding]::ASCII.GetBytes($head); $net.Write($hb, 0, $hb.Length); $net.Flush()
$sent = 0; $worst = 0; $n = 0; $end = (Get-Date).AddSeconds($Seconds)
while ((Get-Date) -lt $end) {
    $net.WriteByte([byte][char]' '); $net.Flush(); $sent++   # one byte at a time: the body never finishes during the test
    $t = Timed "$Base/gw/status"; $n++
    if ($t.code -ne 200) { Check $false "/gw/status answered $($t.code) while a slow upload was running" }
    if ($t.ms -gt $worst) { $worst = $t.ms }
    Start-Sleep -Milliseconds 400
}
Check ($worst -lt 1500) "/gw/status stayed fast during a slow upload ($n checks, slowest $worst ms)"
$tcp.Close()

# 2. Ordinary POST (debug log line; harmless).
$t = Timed "$Base/gw/debug" 'POST' '{"lines":["gateway_freeze_test: ordinary POST"]}'
Check ($t.code -eq 200) "ordinary POST still works ($($t.code), $($t.ms) ms)"

# 3. Proxy to the image engine: fast answer whether it is running or not.
$s = Invoke-RestMethod -UseBasicParsing "$Base/gw/status"
$t = Timed "$Base/sdcpp/v1/models/status"
if ($s.engine -eq 'image') { Check ($t.code -eq 200) "image engine status through the proxy ($($t.ms) ms)" }
else { Check ($t.code -eq 503 -and $t.ms -lt 3000) "image engine off: proxy says 503 quickly ($($t.code), $($t.ms) ms)" }

if ($fail) { Write-Host "$fail check(s) failed"; exit 1 }
Write-Host 'all ok'
