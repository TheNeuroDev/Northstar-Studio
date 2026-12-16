# Starts OpenCode for Northstar Code. Run by the scheduled task "Northstar Code Agent" (as the NorthstarAgent user)
# or "Northstar Code (you)" (as you, the fence switched off); mode.ps1 writes run.json next to this file first:
#   { exe, args: [...], cwd, log, env: { NAME: value } }   (env holds OpenCode's own password and add-on keys)
# Runs until OpenCode exits, so stopping the task stops OpenCode.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Web.Extensions
$r = (New-Object System.Web.Script.Serialization.JavaScriptSerializer).DeserializeObject([IO.File]::ReadAllText((Join-Path $PSScriptRoot 'run.json')))
foreach ($k in $r['env'].Keys) { [Environment]::SetEnvironmentVariable($k, [string]$r['env'][$k], 'Process') }
$p = Start-Process -FilePath $r['exe'] -ArgumentList @($r['args']) -WorkingDirectory $r['cwd'] -NoNewWindow -PassThru `
    -RedirectStandardOutput $r['log'] -RedirectStandardError "$($r['log']).err"
$p.WaitForExit()
