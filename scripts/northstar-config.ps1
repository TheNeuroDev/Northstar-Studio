# Loads your personal settings for the laptop-side scripts from northstar.config.json (repo root).
# northstar.config.json is in .gitignore: copy northstar.config.example.json to northstar.config.json and fill it in.
#   $Northstar = . (Join-Path $PSScriptRoot 'northstar-config.ps1')
$f = Join-Path (Split-Path -Parent $PSScriptRoot) 'northstar.config.json'
if (-not (Test-Path -LiteralPath $f)) {
    throw "northstar.config.json not found next to README.md. Copy northstar.config.example.json to northstar.config.json and fill in your values."
}
$c = Get-Content -LiteralPath $f -Raw | ConvertFrom-Json
foreach ($k in 'desktopSsh', 'publicUrl') {
    if (-not $c.$k -or "$($c.$k)" -match 'YOUR-') { throw "northstar.config.json: set '$k' to your own value first." }
}
# desktopRoot: the Northstar folder on the desktop (gateway.ps1 and friends). Default C:\Northstar\Engine.
$dRoot = if ($c.desktopRoot) { "$($c.desktopRoot)".TrimEnd('\') } else { 'C:\Northstar\Engine' }
if ($dRoot -notmatch '^[A-Za-z]:\\[A-Za-z0-9_.\\-]*$') { throw "northstar.config.json: desktopRoot must be a plain folder path like C:\Northstar\Engine (no spaces or quotes), not '$dRoot'." }
$c | Add-Member -NotePropertyName desktopRoot -NotePropertyValue $dRoot -Force
if (-not $c.laptopRoot) { $c | Add-Member -NotePropertyName laptopRoot -NotePropertyValue 'C:\Northstar' -Force }
# desktopLocal: these scripts are running on the desktop itself, so they act on it directly instead of over SSH.
# True when desktopSsh is 'local', or names this PC (its name, localhost, or one of its IP addresses, e.g. its Tailscale IP).
$sshHost = ("$($c.desktopSsh)" -split '@')[-1]
$isLocal = ($c.desktopSsh -eq 'local') -or ($sshHost -in @('localhost', '127.0.0.1', '::1', $env:COMPUTERNAME)) -or
    (@(Get-NetIPAddress -ErrorAction SilentlyContinue | ForEach-Object IPAddress) -contains $sshHost)
$c | Add-Member -NotePropertyName desktopLocal -NotePropertyValue ([bool]$isLocal) -Force
# On the desktop itself the scripts use its own address: with Code's agent user set up, the gateway refuses programs on
# this PC that come in through the tailnet name (gw\agentguard.ps1), and deploy.ps1's checks would all fail.
if ($isLocal) { $c.publicUrl = 'http://127.0.0.1:1240' }
return $c
