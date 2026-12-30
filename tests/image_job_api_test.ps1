# Live check of the image path through the gateway's proxy, no browser. USES THE GPU: it loads the image engine
# (Turbo profile), makes one small image, checks it was saved to the archive, moves it to the trash, then puts
# back whichever engine was loaded before. While the image renders, /gw/status must keep answering fast.
#   powershell -ExecutionPolicy Bypass -File tests\image_job_api_test.ps1 [-Base https://your-host]
param([string]$Base = $(if ($env:NORTHSTAR_URL) { $env:NORTHSTAR_URL.TrimEnd('/') } else { (. (Join-Path $PSScriptRoot '..\scripts\northstar-config.ps1')).publicUrl.TrimEnd('/') }),
      [string]$Profile = 'turbo')
$ErrorActionPreference = 'Stop'
$fail = 0
function Check($ok, $what) { Write-Host ("{0} {1}" -f $(if ($ok) { 'ok  ' } else { 'FAIL' }), $what); if (-not $ok) { $script:fail++ } }
function Get($p) { Invoke-RestMethod -UseBasicParsing -TimeoutSec 30 "$Base$p" }
function Post($p, $o) { Invoke-RestMethod -UseBasicParsing -TimeoutSec 30 -Method Post -ContentType 'application/json' -Headers @{ Origin = $Base } -Body ($o | ConvertTo-Json -Depth 6 -Compress) "$Base$p" }
function Wait-Engine($engine, $sec) {
    $end = (Get-Date).AddSeconds($sec)
    while ((Get-Date) -lt $end) {
        $s = Get '/gw/status'
        if ($s.engine -eq $engine -and $s.ready -and -not ($s.switching -and $s.switching.stage -notin 'done', 'error')) { return $true }
        if ($s.switching -and $s.switching.stage -eq 'error') { Write-Host "  switch error: $($s.switching.error)"; return $false }
        Start-Sleep -Seconds 2
    }
    return $false
}

$before = Get '/gw/status'
if ($before.busy -or $before.answering -or $before.clip) { Write-Host 'Northstar is busy; try later.'; exit 2 }
. (Join-Path $PSScriptRoot 'put_back.ps1'); $was = Get-Loaded
Write-Host "loaded before: $($was.engine) $($was.profile)"
try {
    [void](Post '/gw/use' @{ engine = 'image'; profile = $Profile; force = $true })
    Check (Wait-Engine 'image' 300) "image engine ready ($Profile)"
    $t0 = Get-Date
    $job = Post '/sdcpp/v1/img_gen' @{ prompt = 'a red apple on a wooden table, test'; negative_prompt = ''; width = 512; height = 512; seed = 42
                                     batch_count = 1; output_format = 'png'; output_compression = 100; sample_params = @{ sample_steps = 4 } }
    Check ([bool]$job.id) "job submitted through the proxy ($($job.id))"
    $worst = 0; $status = ''
    while (((Get-Date) - $t0).TotalSeconds -lt 240) {
        $sw = [Diagnostics.Stopwatch]::StartNew(); [void](Get '/gw/status'); if ($sw.ElapsedMilliseconds -gt $worst) { $worst = $sw.ElapsedMilliseconds }
        $j = Get "/sdcpp/v1/jobs/$($job.id)"; $status = [string]$j.status
        if ($status -in 'completed', 'failed', 'cancelled') { break }
        Start-Sleep -Milliseconds 1200
    }
    Check ($status -eq 'completed') "job finished: $status in $([int]((Get-Date) - $t0).TotalSeconds) s"
    Check ($worst -lt 2500) "/gw/status stayed responsive while rendering (slowest $worst ms over the tailnet)"
    $item = $null
    for ($i = 0; $i -lt 10 -and -not $item; $i++) {
        $item = @((Get '/gw/gallery').items) | Where-Object { $_.job -eq $job.id } | Select-Object -First 1
        if (-not $item) { Start-Sleep -Seconds 1 }
    }
    Check ([bool]$item) 'result saved to the archive'
    if ($item) { [void](Post '/gw/delete' @{ ids = @($item.id) }); Write-Host "  moved test image $($item.id) to the trash" }
} finally {
    $why = Restore-Loaded $was; Check (-not $why) "what was loaded before is back ($($was.engine) $($was.profile))$(if ($why) { ": $why" })"
}
if ($fail) { Write-Host "$fail check(s) failed"; exit 1 }
Write-Host 'all ok'
