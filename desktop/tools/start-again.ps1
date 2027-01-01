# Starts Northstar's task again, from outside it: stopping the task ends everything that belongs to it, also the script that asked.
# The front door (northstar.exe) calls this once after you signed in to Windows, when it was started before that and couldn't open the
# store yet (engine-room\src\data\key.rs). It waits until nothing is being made, so no picture or answer is cut off.
param([switch]$Now)
$Task = 'Northstar Gateway'
if (-not $Now) {
    $cmd = "powershell.exe -NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$PSCommandPath`" -Now"
    exit (Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = $cmd; CurrentDirectory = $env:TEMP }).ReturnValue
}
$free = 0; $until = (Get-Date).AddHours(6)
while ($free -lt 2) {
    if ((Get-Date) -gt $until) { exit 0 }   # it never came to rest, or doesn't answer: the next start opens the store
    $own = @{}; try { $own['X-Northstar-Program'] = [IO.File]::ReadAllText("$PSScriptRoot\..\secrets\program-key.txt").Trim() } catch {}   # there while the sign-in is on
    $s = try { (Invoke-WebRequest -UseBasicParsing -Uri 'http://127.0.0.1:1240/gw/status' -TimeoutSec 10 -Headers $own).Content | ConvertFrom-Json } catch { $null }
    if ($s -and [int]$s.busy -eq 0 -and [int]$s.answering -eq 0 -and -not $s.clip -and -not ($s.switching -and $s.switching.stage -notin 'done', 'error')) { $free++ } else { $free = 0 }
    Start-Sleep -Seconds 2
}
if ((Get-ScheduledTask -TaskName $Task -ErrorAction SilentlyContinue).State -ne 'Running') { exit 0 }   # started another way, or stopped meanwhile
Stop-ScheduledTask -TaskName $Task; Start-Sleep -Seconds 2; Start-ScheduledTask -TaskName $Task
