# Dot-sourced by the live tests that use the GPU: remember what was loaded, put exactly that back afterwards.
#   . (Join-Path $PSScriptRoot 'put_back.ps1'); $before = Get-Loaded; try { ... } finally { Restore-Loaded $before }
# Needs $Base. Restore-Loaded returns '' or what went wrong.
function Get-Loaded { $s = Invoke-RestMethod -UseBasicParsing -TimeoutSec 30 "$Base/gw/status"; return @{ engine = [string]$s.engine; profile = [string]$s.profile; talk = [bool]$s.talk } }
function Restore-Loaded($b, [int]$seconds = 400) {
    $send = { param($p, $o) try { [void](Invoke-RestMethod -UseBasicParsing -TimeoutSec 60 -Method Post -ContentType 'application/json' -Headers @{ Origin = $Base } -Body ($o | ConvertTo-Json -Compress) "$Base$p"); '' } catch { "$_" } }
    $now = Get-Loaded; if ($now.engine -eq $b.engine -and $now.profile -eq $b.profile -and $now.talk -eq $b.talk) { return '' }
    $why = if ($b.engine -eq 'off') { & $send '/gw/unload' @{ force = $true } } else { & $send '/gw/use' @{ engine = $(if ($b.talk) { 'talk' } else { $b.engine }); profile = $b.profile; force = $true } }
    if ($why) { return $why }
    for ($end = (Get-Date).AddSeconds($seconds); (Get-Date) -lt $end; Start-Sleep -Seconds 2) {
        $s = Invoke-RestMethod -UseBasicParsing -TimeoutSec 30 "$Base/gw/status"; if ($s.switching -and $s.switching.stage -eq 'error') { return [string]$s.switching.error }
        if ($s.switching -and $s.switching.stage -ne 'done') { continue }
        if ($s.engine -eq $b.engine -and ($b.engine -eq 'off' -or $s.ready) -and (-not $b.profile -or $s.profile -eq $b.profile)) { return '' }
    }
    return "still $($s.engine) after $seconds s"
}
