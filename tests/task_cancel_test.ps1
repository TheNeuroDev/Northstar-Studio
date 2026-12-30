# Live check that Cancel works for voice and music tasks. USES THE GPU: loads the voice engine, then the music
# engine, then puts back whichever engine was loaded before. About 5-10 minutes (the music engine loads slowly).
#   powershell -ExecutionPolicy Bypass -File tests\task_cancel_test.ps1 [-Base https://your-host] [-Only voice|music]
# For each: start a task, cancel it, and check that it reports "cancelled" at once, that /gw/status no longer
# counts it as busy, and that nothing is added to the archive afterwards (the engine may still finish the render).
param([string]$Base = $(if ($env:NORTHSTAR_URL) { $env:NORTHSTAR_URL.TrimEnd('/') } else { (. (Join-Path $PSScriptRoot '..\scripts\northstar-config.ps1')).publicUrl.TrimEnd('/') }),
      [string]$Only = '')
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
        Start-Sleep -Seconds 3
    }
    return $false
}
function Try-Cancel($kind, $start, $waitAfter) {
    $count = (Get '/gw/gallery').count
    $task = (Post $start.path $start.body).task
    Check ([bool]$task) "$kind task started ($task)"
    Start-Sleep -Seconds $start.delay
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $r = Post '/gw/task/cancel' @{ task = $task }
    $t = Get "/gw/task/$task"
    Check ($t.status -eq 'cancelled') "$kind cancel took effect in $($sw.ElapsedMilliseconds) ms (status $($t.status), stage was $($t.stage))"
    Check ([int](Get '/gw/status').busy -eq 0) "$kind no longer counted as busy"
    Write-Host "  waiting $waitAfter s for the engine to finish on its own..."
    Start-Sleep -Seconds $waitAfter
    Check ((Get '/gw/gallery').count -eq $count) "$kind nothing was saved after the cancel"
}

$before = Get '/gw/status'
if ($before.busy -or $before.answering -or $before.clip) { Write-Host 'Northstar is busy; try later.'; exit 2 }
. (Join-Path $PSScriptRoot 'put_back.ps1'); $was = Get-Loaded
Write-Host "loaded before: $($was.engine) $($was.profile)"
try {
    if ($Only -in '', 'voice') {
        [void](Post '/gw/use' @{ engine = 'voice'; force = $true })
        Check (Wait-Engine 'voice' 300) 'voice engine ready'
        $text = 'This is a cancel test. ' * 12
        Try-Cancel 'voice' @{ path = '/gw/voice/tts'; body = @{ text = $text }; delay = 1 } 40
    }
    if ($Only -in '', 'music') {
        [void](Post '/gw/use' @{ engine = 'music'; force = $true })
        Check (Wait-Engine 'music' 900) 'music engine ready'
        Try-Cancel 'music' @{ path = '/gw/music'; body = @{ prompt = 'calm piano test'; duration = 20; instrumental = $true }; delay = 6 } 90
    }
} finally {
    $why = Restore-Loaded $was; Check (-not $why) "what was loaded before is back ($($was.engine) $($was.profile))$(if ($why) { ": $why" })"
}
if ($fail) { Write-Host "$fail check(s) failed"; exit 1 }
Write-Host 'all ok'
