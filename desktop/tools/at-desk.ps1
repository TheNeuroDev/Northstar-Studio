# Starts one program on the desktop of whoever sits at this computer, for Northstar's own account. Northstar's task starts
# before anybody signs in and has no desktop of its own: a window that it opened itself would be seen by nobody, and Windows
# could not ask it for permission. A task of the moment does it instead, and is gone as soon as it has started.
#   . at-desk.ps1; Start-AtDesk 'explorer.exe' '"C:\Northstar"'       '' when it runs, else why not, in plain words
# -High: with administrator rights, when Northstar has them itself. The name doesn't begin with "Northstar": the uninstaller
# ends everything that does.
function Start-AtDesk([string]$exe, [string]$arguments, [switch]$High) {
    $name = "At the desk $([guid]::NewGuid().ToString('N').Substring(0, 8))"
    try {
        $a = New-ScheduledTaskAction -Execute $exe -Argument $arguments
        $p = New-ScheduledTaskPrincipal -UserId ([Security.Principal.WindowsIdentity]::GetCurrent().Name) -LogonType Interactive -RunLevel $(if ($High) { 'Highest' } else { 'Limited' })
        $s = New-ScheduledTaskSettingsSet -ExecutionTimeLimit 0 -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries
        Register-ScheduledTask -TaskName $name -Action $a -Principal $p -Settings $s -ErrorAction Stop | Out-Null
        Start-ScheduledTask -TaskName $name -ErrorAction Stop
        $r = 267011   # "has not run yet"
        for ($i = 0; $i -lt 50 -and ($r -eq 267011 -or $r -eq 267045); $i++) { Start-Sleep -Milliseconds 100; $r = [long](Get-ScheduledTaskInfo -TaskName $name -ErrorAction Stop).LastTaskResult }
        # 0: over already. 1: Explorer, which hands its window to the one that runs. 267009: running. 0x800710E0: nobody is signed in.
        if ($r -in 0, 1, 267009) { return '' }
        return "Windows did not start it (code $r). Is somebody signed in at this computer?"
    } catch { return "Windows did not start it: $($_.Exception.GetBaseException().Message)" }
    finally { Unregister-ScheduledTask -TaskName $name -Confirm:$false -ErrorAction SilentlyContinue }   # what runs already goes on
}
