# Starts OpenCode for Northstar Code. Run by the scheduled task "Northstar Code Agent" (as the NorthstarAgent user)
# or "Northstar Code (you)" (as you, the fence switched off); mode.ps1 writes run.json next to this file first:
#   { exe, args: [...], cwd, log, env: { NAME: value } }   (env holds OpenCode's own password and add-on keys)
# Runs until OpenCode exits, so stopping the task stops OpenCode.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Web.Extensions
# As you, but without admin rights: Windows gives this task all of an administrator's, whatever its "Limited" says
# (drop-admin.ps1, copied next to this file). If they can't be dropped the agent does not start.
if (Test-Path -LiteralPath "$PSScriptRoot\drop-admin.ps1") {
    . "$PSScriptRoot\drop-admin.ps1"
    if (Test-IsElevated) {
        try {
            $id = [NsRights]::Start("powershell.exe -NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$PSCommandPath`"", $PSScriptRoot)
            $c = [Diagnostics.Process]::GetProcessById($id); $null = $c.Handle; $c.WaitForExit(); exit $c.ExitCode
        } catch {
            [IO.File]::WriteAllText("$PSScriptRoot\launch-error.txt", "$(Get-Date -Format s) not started: could not give up administrator rights: $($_.Exception.Message)")
            exit 5
        }
    }
}
$r = (New-Object System.Web.Script.Serialization.JavaScriptSerializer).DeserializeObject([IO.File]::ReadAllText((Join-Path $PSScriptRoot 'run.json')))
foreach ($k in $r['env'].Keys) { [Environment]::SetEnvironmentVariable($k, [string]$r['env'][$k], 'Process') }
$p = Start-Process -FilePath $r['exe'] -ArgumentList @($r['args']) -WorkingDirectory $r['cwd'] -NoNewWindow -PassThru `
    -RedirectStandardOutput $r['log'] -RedirectStandardError "$($r['log']).err"
$p.WaitForExit()
