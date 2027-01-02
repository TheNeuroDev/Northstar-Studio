# Quick post-deploy check of the live gateway (no GPU work): each read-only endpoint must answer 200.
#   powershell -ExecutionPolicy Bypass -File tests\smoke.ps1
param([string]$Base = $(if ($env:NORTHSTAR_URL) { $env:NORTHSTAR_URL.TrimEnd('/') } else { (. (Join-Path $PSScriptRoot '..\scripts\northstar-config.ps1')).publicUrl.TrimEnd('/') }))
$ErrorActionPreference = 'Stop'
$fail = 0
$checks = [ordered]@{
    '/'                              = 'Northstar Studio'
    '/gw/status'                     = '"engine"'
    '/gw/health'                     = '"status"'
    '/gw/gallery'                    = '"items"'
    '/gw/chats'                      = '"chats"'
    '/gw/code/projects'              = '"projects"'
    '/gw/energy'                     = '"rate"'
    '/gw/energy/details?range=today' = '"studio"'
}
foreach ($p in $checks.Keys) {
    try {
        $r = Invoke-WebRequest -UseBasicParsing -TimeoutSec 15 "$Base$p"
        $ok = $r.StatusCode -eq 200 -and $r.Content.Contains($checks[$p])
    } catch { $r = $_.Exception.Response; $ok = $r -and [int]$r.StatusCode -eq 401 -and [string]$r.Headers['x-northstar-login'] }   # its sign-in is on: then it says no more than that, to anyone
    Write-Host ("{0} {1}" -f $(if ($ok) { 'ok  ' } else { 'FAIL' }), $p)
    if (-not $ok) { $fail++ }
}
if ($fail) { Write-Host "$fail check(s) failed"; exit 1 }
Write-Host 'all ok'
