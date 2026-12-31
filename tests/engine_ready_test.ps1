# Readiness checks (desktop\gw\engines.ps1) must not hold the gateway's loop: the first check of an engine whose port
# nobody listens on yet (right after a switch) answers at once, not after Windows' ~2 s of connect retries.
# No desktop, no engines.   powershell -File tests\engine_ready_test.ps1
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Net.Http
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
function Log($m) {}
function Free-Port { $l = New-Object Net.Sockets.TcpListener([Net.IPAddress]::Loopback, 0); $l.Start(); $p = $l.LocalEndpoint.Port; $l.Stop(); $p }
# What gateway.ps1 gives the module.
$Quick = New-Object Net.Http.HttpClient; $Quick.Timeout = [TimeSpan]::FromSeconds(2)
$closed = Free-Port
$Voice = "http://127.0.0.1:$closed"; $Sd = $Voice; $Music = $Voice; $Llm = $Voice; $Code = $Voice
. (Join-Path $PSScriptRoot '..\desktop\gw\engines.ps1')
$open = Free-Port
$l = New-Object Net.HttpListener; $l.Prefixes.Add("http://127.0.0.1:$open/"); $l.Start()
try {
    # Once without a watch: the first call also loads what it uses, which took 0.6 s on a busy computer. Waiting out
    # Windows' retries would show in every call.
    $null = Ping "http://127.0.0.1:$closed/health"
    $sw = [Diagnostics.Stopwatch]::StartNew(); $c = Ping "http://127.0.0.1:$closed/health"; $ms = $sw.ElapsedMilliseconds
    Check "a closed port answers 0 at once ($ms ms)" ($c -eq 0 -and $ms -lt 500)
    $sw.Restart(); $r = Engine-Ready 'code'; $ms = $sw.ElapsedMilliseconds
    Check "the first check of an engine that isn't up yet doesn't wait ($ms ms)" ($r -eq $false -and $ms -lt 500)
    # A stand-in engine that answers once, on its own thread (Ping waits on this one).
    $srv = [powershell]::Create().AddScript({ param($l) $c = $l.GetContextAsync(); if ($c.Wait(5000)) { $c.Result.Response.StatusCode = 200; $c.Result.Response.Close() } }).AddArgument($l)
    $h = $srv.BeginInvoke()
    $code = Ping "http://127.0.0.1:$open/health"; [void]$srv.EndInvoke($h)
    Check "an open port still gets its real answer ($code)" ($code -eq 200)
    Check 'Port-Listening sees an open port' (Port-Listening "http://127.0.0.1:$open/")
} finally { $l.Stop() }
if ($fails) { "$fails failed"; exit 1 } else { 'all ok' }
