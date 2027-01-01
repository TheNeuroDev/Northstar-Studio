# Sets up Northstar's Code mode on the desktop (run as the Windows user that runs the gateway, from an admin
# PowerShell; safe to run again, also to move from OpenCode 1 to 2):
#   - OpenCode 2 (MIT) in C:\Northstar\Engine\tools\opencode: the version pinned below, checked against its SHA-256
#   - OpenCode's system config folder %ProgramData%\opencode, where Northstar writes its settings (mode.ps1
#     Sync-OpenCodeConfig): only administrators may change it, so a project or the agent can't loosen them
#   - a random password for your Code sign-in in C:\Northstar\Engine\secrets\opencode-password.txt (if there is none yet)
#   - the projects folder C:\Northstar\Code
#   - optional, only when Tailscale is installed: tailscale serve https://<desktop>.ts.net:8443 -> Northstar's sign-in
#     gate 127.0.0.1:4097 -> OpenCode 4096. Without it Code works at this PC (http://127.0.0.1:1240 opens the gate directly).
#   powershell -ExecutionPolicy Bypass -File C:\Northstar\Engine\tools\setup-code.ps1
# To move to a newer OpenCode: check its release notes (the settings Northstar writes, plugins and the API it uses),
# set $Version and $Sha256 from the release page, run this again, then Restart workspace in Code > Settings.
$Root = Split-Path -Parent $PSScriptRoot   # the Northstar folder (this script lives in its tools folder)
. "$Root\llm-config.ps1"   # Get-NorthstarPaths: where Code projects live
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$Version = '2.5.1'
$Sha256 = '0072544b2a8bc9c8abbd866c7989bf41e70e8ff003b077acec8edbe63e7fe430'   # opencode-windows-x64.zip of that release
$Dir = "$Root\tools\opencode"
New-Item -ItemType Directory -Force -Path $Dir, "$Root\secrets", (Get-NorthstarPaths).code | Out-Null

$have = if (Test-Path "$Dir\opencode.exe") { "$(& "$Dir\opencode.exe" --version 2>$null)".Trim() -replace '^[^\d]*', '' } else { '' }
if ($have -ne $Version) {
    if (Get-Process opencode -ErrorAction SilentlyContinue) { throw 'OpenCode is running: stop the Code workspace first (mode.ps1 stop, or close Code), then run this again.' }
    $zip = Join-Path $env:TEMP "opencode-$Version-windows-x64.zip"
    & curl.exe -L --fail -s -S -o $zip "https://github.com/anomalyco/opencode/releases/download/v$Version/opencode-windows-x64.zip"
    if ($LASTEXITCODE) { throw "OpenCode download failed (curl exit $LASTEXITCODE)" }
    if ((Get-FileHash -Algorithm SHA256 $zip).Hash -ne $Sha256) { Remove-Item $zip -Force; throw 'The OpenCode download does not match its expected SHA-256: nothing was installed.' }
    $tmp = "$Dir.new"; if (Test-Path $tmp) { Remove-Item $tmp -Recurse -Force }
    Expand-Archive -Path $zip -DestinationPath $tmp -Force
    $exe = Get-ChildItem $tmp -Recurse -Filter opencode.exe | Select-Object -First 1
    if (-not $exe) { throw 'opencode.exe not found in the download' }
    if ($have) { New-Item -ItemType Directory -Force "$Root\archive" | Out-Null; Copy-Item "$Dir\opencode.exe" "$Root\archive\opencode-$have.exe" -Force -ErrorAction SilentlyContinue }   # the old one, for a rollback
    # Copy, not move: a copy takes this folder's rights (the agent user may run it); a moved file keeps the old ones.
    Copy-Item $exe.FullName "$Dir\opencode.exe" -Force
    Remove-Item $tmp -Recurse -Force; Remove-Item $zip -Force
    # The sign-in gate runs on a copy of this binary; mode.ps1 copies it again when it differs.
    Get-Process northstar-gate -ErrorAction SilentlyContinue | Stop-Process -Force
}
Write-Output ("opencode " + (& "$Dir\opencode.exe" --version))

$sys = Lock-OcSystemDir   # llm-config.ps1
Write-Output "locked $sys (administrators change it, everyone else reads)"

$pwFile = "$Root\secrets\opencode-password.txt"
if (-not (Test-Path $pwFile)) {
    $chars = 'abcdefghjkmnpqrstuvwxyzABCDEFGHJKMNPQRSTUVWXYZ23456789'
    $rng = New-Object System.Security.Cryptography.RNGCryptoServiceProvider
    $b = New-Object byte[] 20; $rng.GetBytes($b)
    Set-Content -Path $pwFile -Value (-join ($b | ForEach-Object { $chars[$_ % $chars.Length] })) -NoNewline
}

# Phones and laptops on your tailnet (optional): serve only, never funnel.
$ts = "${env:ProgramFiles}\Tailscale\tailscale.exe"
if (Test-Path -LiteralPath $ts) {
    $ErrorActionPreference = 'Continue'   # a message from tailscale on stderr must not stop the setup (PowerShell 5.1)
    & $ts serve --bg --https=8443 http://127.0.0.1:4097 | Out-Null   # the gate (mode.ps1 code/gate starts it)
    if ($LASTEXITCODE) { Write-Output 'note: tailscale serve for port 8443 failed (Tailscale signed out, or HTTPS certificates off). Code still works at this PC; run this again once Tailscale is set up.' }
    else { Write-Output 'tailnet: https port 8443' }
} else { Write-Output 'no Tailscale: Code works at this PC only (http://127.0.0.1:1240). Install Tailscale and run this again to reach it from your phone or laptop.' }
Write-Output 'ok code workspace set up'
