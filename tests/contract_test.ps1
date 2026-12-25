# Runs tests\contract.js (what the page may count on from any gateway) against the real gateway.ps1: a scratch copy on a
# spare port, with empty folders of its own.   powershell -File tests\contract_test.ps1 [node.exe or bun.exe]
# Safe next to a running Northstar, like voice_control_test.ps1: no leftover-process clean-up, no power sampler.
param([string]$Node = '')
$ErrorActionPreference = 'Stop'
if (-not $Node) { $Node = (Get-Command node -ErrorAction SilentlyContinue).Source }
if (-not $Node) { 'skipped: no Node found'; exit 0 }
$tmp = Join-Path $env:TEMP "ns-contract-$([guid]::NewGuid().ToString('N').Substring(0, 8))"; $root = "$tmp\Engine"; $u8 = New-Object Text.UTF8Encoding $false
$l = New-Object Net.Sockets.TcpListener ([Net.IPAddress]::Loopback, 0); $l.Start(); $port = $l.LocalEndpoint.Port; $l.Stop()
$gw = $null; $code = 1
try {
    New-Item -ItemType Directory -Force $tmp | Out-Null
    Copy-Item -LiteralPath (Join-Path (Split-Path -Parent $PSScriptRoot) 'desktop') -Destination $root -Recurse
    Get-ChildItem -LiteralPath "$root\config" -Filter '*.json' | Remove-Item
    [IO.File]::WriteAllText("$root\config\paths.json", (@{ code = "$tmp\Code"; studio = "$tmp\Studio"; chats = "$tmp\Chats" } | ConvertTo-Json), $u8)
    $src = [IO.File]::ReadAllText("$root\gateway.ps1"); $first = "`$ErrorActionPreference = 'Stop'"
    $swap = [ordered]@{ '$Port   = 1240' = "`$Port   = $port"; '"http://+:$Port/"' = '"http://127.0.0.1:$Port/"' }
    foreach ($k in $swap.Keys) { if (-not $src.Contains($k)) { throw "gateway.ps1 no longer has: $k" }; $src = $src.Replace($k, $swap[$k]) }
    [IO.File]::WriteAllText("$root\gateway.ps1", $src.Insert($src.IndexOf($first), "function Get-CimInstance { }`r`n"), $u8)
    $en = [IO.File]::ReadAllText("$root\gw\energy.ps1"); $go = '$EnergyHandle = $EnergyPs.BeginInvoke()'
    if (-not $en.Contains($go)) { throw "energy.ps1 no longer has: $go" }
    [IO.File]::WriteAllText("$root\gw\energy.ps1", $en.Replace($go, ''), $u8)
    $gw = Start-Process powershell.exe -ArgumentList "-NoProfile -NonInteractive -ExecutionPolicy Bypass -File `"$root\gateway.ps1`"" -RedirectStandardOutput "$tmp\out.txt" -RedirectStandardError "$tmp\err.txt" -WindowStyle Hidden -PassThru
    $up = $false; $until = (Get-Date).AddSeconds(90)
    while (-not $up -and (Get-Date) -lt $until -and -not $gw.HasExited) { try { $up = [bool](Invoke-WebRequest -UseBasicParsing "http://127.0.0.1:$port/gw/status" -TimeoutSec 10) } catch { Start-Sleep -Milliseconds 400 } }
    if (-not $up) { "the gateway did not start: $([IO.File]::ReadAllText("$tmp\err.txt"))" }
    else { & $Node (Join-Path $PSScriptRoot 'contract.js') "http://127.0.0.1:$port"; $code = $LASTEXITCODE }
    if ($code) { 'gateway log:'; Get-Content "$root\logs\gateway.log" -Tail 15 -ErrorAction SilentlyContinue | ForEach-Object { "  $_" } }
} finally {
    if ($gw -and -not $gw.HasExited) { & taskkill.exe /PID $gw.Id /T /F 2>$null | Out-Null }   # only the one started here
    Start-Sleep -Milliseconds 500; Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
exit $code
