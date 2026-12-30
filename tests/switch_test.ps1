# Live: switch the GPU through every engine and image profile and time each switch. USES THE GPU (minutes).
#   powershell -ExecutionPolicy Bypass -File tests\switch_test.ps1 [-Base https://your-host] [-Steps image:turbo,voice,music]
# Each step is engine or engine:profile. Puts back what was loaded before.
param([string]$Base = $(if ($env:NORTHSTAR_URL) { $env:NORTHSTAR_URL.TrimEnd('/') } else { (. (Join-Path $PSScriptRoot '..\scripts\northstar-config.ps1')).publicUrl.TrimEnd('/') }),
      [string[]]$Steps = @('image', 'voice', 'music'))
$fail = 0
. (Join-Path $PSScriptRoot 'put_back.ps1'); $was = Get-Loaded
foreach ($step in $Steps) {
    $engine, $profile = $step -split ':'
    $body = @{ engine = $engine; profile = $profile; force = $true } | ConvertTo-Json -Compress
    $t0 = Get-Date
    try { [void](Invoke-RestMethod -UseBasicParsing "$Base/gw/use" -Method Post -ContentType 'application/json' -Headers @{ Origin = $Base } -Body $body) } catch { Write-Host "FAIL $step use: $_"; $fail++; continue }
    do {
        Start-Sleep -Milliseconds 1500
        $st = Invoke-RestMethod -UseBasicParsing "$Base/gw/status"
        $sw = $st.switching; $busy = $sw -and $sw.stage -notin 'done', 'error'
    } while (($busy -or -not $st.ready) -and ((Get-Date) - $t0).TotalSeconds -lt 900)
    $ok = $st.engine -eq $engine -and $st.ready -and (-not $profile -or $st.profile -eq $profile)
    if (-not $ok) { $fail++ }
    Write-Host ("{0} {1} in {2}s (engine={3} ready={4} profile={5} error={6})" -f $(if ($ok) { 'ok  ' } else { 'FAIL' }), $step, [int]((Get-Date) - $t0).TotalSeconds, $st.engine, $st.ready, $st.profile, $sw.error)
}
$why = Restore-Loaded $was; if ($why) { $fail++; Write-Host "FAIL putting back $($was.engine) $($was.profile): $why" } else { Write-Host "ok   what was loaded before is back ($($was.engine) $($was.profile))" }
if ($fail) { Write-Host "$fail switch(es) failed"; exit 1 }
Write-Host 'all ok'
