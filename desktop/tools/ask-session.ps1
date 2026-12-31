# Asks the session in which you are signed in to Windows to open the store's key, for Northstar's own task: that one runs without a
# sign-in of its own, and Windows opens what it keeps for you only with one. The front door (northstar.exe) calls this at a start when
# the computer's security chip can't open the key (engine-room\src\session.rs). The task it makes for that is gone again right after.
param([string]$Exe, [int]$Port)
$name = 'Northstar Key'; $root = Split-Path -Parent $PSScriptRoot; $r = 1
try {
    $act = New-ScheduledTaskAction -Execute "$env:SystemRoot\System32\conhost.exe" -Argument "--headless `"$Exe`" data unlock $Port --root `"$root`""   # headless: no window appears
    $who = New-ScheduledTaskPrincipal -UserId ([Security.Principal.WindowsIdentity]::GetCurrent().Name) -LogonType Interactive -RunLevel Highest   # else it may not see whose program the front door is
    Register-ScheduledTask $name -Action $act -Principal $who -Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries) -Force -ErrorAction Stop | Out-Null
    $t = [Diagnostics.Stopwatch]::StartNew()
    while ($r -and $t.Elapsed.TotalSeconds -lt 25) {   # right after a sign-in the session may not take a task yet
        Start-ScheduledTask $name -ErrorAction Stop; Start-Sleep -Milliseconds 300
        while ((Get-ScheduledTask $name).State -in 'Running', 'Queued' -and $t.Elapsed.TotalSeconds -lt 25) { Start-Sleep -Milliseconds 200 }
        $r = [int]((Get-ScheduledTaskInfo $name).LastTaskResult -ne 0); if ($r) { Start-Sleep 2 }
    }
} finally { Unregister-ScheduledTask $name -Confirm:$false -ErrorAction SilentlyContinue }
exit $r
