# Installs Private web search (off until you turn it on in Chat or Code settings) in C:\Northstar\Engine\search:
#   - SearXNG (github.com/searxng/searxng, AGPL-3.0): a search engine that runs on this PC and asks other search engines
#     for you. Downloaded unmodified at the commit pinned below, checked against its SHA-256, in its own Python 3.11
#     environment. tools\searxng_launch.py starts it on 127.0.0.1 only.
#   - Tor (torproject.org, BSD-3-Clause), the Expert Bundle pinned below, checked against its SHA-256. Searches and page
#     reads go out through it, so search engines and sites don't see your home IP. torproject.org's download site keeps only
#     the newest version; its archive keeps every one, so the pinned one comes from there once a newer one is out.
#   - a self-test: one search and one page through Tor (check.torproject.org says whether it really is Tor).
# Nothing runs at boot: the gateway starts tools\search_helper.py on the first search and it stops after the idle time.
# Ports, all 127.0.0.1: 8890 (the helper), 8891 (SearXNG), 9052 (Tor).
#
#   powershell -ExecutionPolicy Bypass -File C:\Northstar\Engine\tools\setup-search.ps1
#   powershell -ExecutionPolicy Bypass -File C:\Northstar\Engine\tools\setup-search.ps1 -Remove   # delete it all
#
# About 150-250 MB. Re-running is safe: it reinstalls both. To move to a newer SearXNG or Tor, set the commit or version
# and its SHA-256 below (Tor: sha256sums-signed-build.txt in the release folder), run this again and check the self-test.
param([switch]$Remove, [switch]$NoTest)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$Root = Split-Path -Parent $PSScriptRoot; $Dir = "$Root\search"
$SxCommit = '83df62b08fba75f8bc54de31e44a105291cbd125'   # SearXNG master, 2026-12-23
$SxSha256 = '105a616ede551dd3daf1e62f4162b2afb811d6d493023044f2f5c526f77a80e8'   # the GitHub zip of that commit
$TorVersion = '16.0.4'   # Tor Expert Bundle of Tor Browser 16.0.4 (tor 0.4.9.18)
$TorSha256 = 'a604c095282582fb7a466a47c945715f0ea148cbe8bbfe71a070970c702dbbd9'   # tor-expert-bundle-windows-x86_64-16.0.4.tar.gz

# Downloads the pinned file from the first address that has it. Only the file with the expected SHA-256 counts, wherever it
# comes from; without one it stops and leaves what was installed as it is.
function Get-Checked([string]$what, [string[]]$from, [string]$sha256, [string]$to) {
    $why = ''
    foreach ($url in $from) {
        & curl.exe -L --fail -s -S --connect-timeout 30 -o $to $url
        if ($LASTEXITCODE) { $why = "curl exit $LASTEXITCODE"; continue }
        if ((Get-FileHash -Algorithm SHA256 -LiteralPath $to).Hash -eq $sha256) { return }
        $why = 'the file does not match its expected SHA-256'
    }
    Remove-Item -LiteralPath $to -Force -ErrorAction SilentlyContinue
    throw "$what download failed ($why): it was not installed."
}

function Stop-Search {
    # The helper and what it started (SearXNG, Tor) must be gone before files are replaced. A venv's python.exe starts
    # the real Python as a child, so match the scripts on the command line too, not only programs in this folder.
    $mine = { param($p) ($p.ExecutablePath -and $p.ExecutablePath.StartsWith("$Dir\", [StringComparison]::OrdinalIgnoreCase)) -or ([string]$p.CommandLine -match 'search_helper\.py|searxng_launch\.py') }
    foreach ($p in @(Get-CimInstance Win32_Process -ErrorAction SilentlyContinue | Where-Object { & $mine $_ })) {
        Stop-Process -Id $p.ProcessId -Force -ErrorAction SilentlyContinue
    }
    Start-Sleep -Milliseconds 500
}

if ($Remove) {
    Stop-Search
    if (Test-Path -LiteralPath $Dir) { Remove-Item -LiteralPath $Dir -Recurse -Force }
    Remove-Item -LiteralPath "$Root\secrets\search-helper-key.txt" -Force -ErrorAction SilentlyContinue
    Write-Host 'Private web search removed. Its setting (config\search.json) stays, and does nothing without it.'
    exit 0
}

$Uv = "$Root\tools\uv\uv.exe"
if (-not (Test-Path -LiteralPath $Uv)) { throw "uv not found at $Uv (setup-audio.ps1 installs it)" }
$env:UV_PYTHON_INSTALL_DIR = "$Root\tools\python"; $env:UV_CACHE_DIR = "$Root\tools\uv-cache"
Stop-Search
New-Item -ItemType Directory -Force $Dir | Out-Null

Write-Host '1/4 Python 3.11 environment'
if (-not (Test-Path -LiteralPath "$Dir\.venv\Scripts\python.exe")) { & $Uv venv --python 3.11 "$Dir\.venv"; if ($LASTEXITCODE) { throw 'uv venv failed' } }
$Py = "$Dir\.venv\Scripts\python.exe"

Write-Host "2/4 SearXNG ($($SxCommit.Substring(0, 7)))"
$zip = Join-Path $env:TEMP "searxng-$SxCommit.zip"
Get-Checked 'SearXNG' "https://github.com/searxng/searxng/archive/$SxCommit.zip" $SxSha256 $zip
foreach ($old in @(Get-ChildItem -LiteralPath $Dir -Directory -Filter 'searxng-*')) { Remove-Item -LiteralPath $old.FullName -Recurse -Force }
$tmp = "$Dir\unpack"; if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp -Recurse -Force }
New-Item -ItemType Directory -Force $tmp | Out-Null
# Without utils\templates: Linux web server templates (not used here) whose names have a ':', which Windows refuses, so
# Expand-Archive gave up on the whole zip. Windows' own tar.exe by full path: another tar on the path may not read zips.
& "$env:SystemRoot\System32\tar.exe" -xf $zip -C $tmp --exclude '*/utils/templates'; if ($LASTEXITCODE) { throw 'unpacking SearXNG failed (tar.exe)' }
$src = Get-ChildItem -LiteralPath $tmp -Directory | Select-Object -First 1
if (-not $src -or -not (Test-Path -LiteralPath "$($src.FullName)\searx\webapp.py")) { throw 'SearXNG not found in the download' }
Move-Item -LiteralPath $src.FullName "$Dir\searxng-$($SxCommit.Substring(0, 12))"
Remove-Item -LiteralPath $tmp -Recurse -Force; Remove-Item $zip -Force
$req = "$Dir\searxng-$($SxCommit.Substring(0, 12))\requirements.txt"
& $Uv pip install --python $Py -r $req; if ($LASTEXITCODE) { throw 'installing SearXNG''s requirements failed' }

Write-Host "3/4 Tor $TorVersion"
$tgz = Join-Path $env:TEMP "tor-expert-bundle-windows-x86_64-$TorVersion.tar.gz"
Get-Checked 'Tor' @("https://dist.torproject.org/torbrowser/$TorVersion/tor-expert-bundle-windows-x86_64-$TorVersion.tar.gz",
    "https://archive.torproject.org/tor-package-archive/torbrowser/$TorVersion/tor-expert-bundle-windows-x86_64-$TorVersion.tar.gz") $TorSha256 $tgz
if (Test-Path -LiteralPath "$Dir\tor") { Remove-Item -LiteralPath "$Dir\tor" -Recurse -Force }
New-Item -ItemType Directory -Force "$Dir\tor" | Out-Null
& "$env:SystemRoot\System32\tar.exe" -xzf $tgz -C "$Dir\tor"; if ($LASTEXITCODE) { throw 'unpacking Tor failed (tar.exe)' }
Remove-Item $tgz -Force
if (-not (Test-Path -LiteralPath "$Dir\tor\tor\tor.exe")) { throw 'tor.exe not found in the download' }

if ($NoTest) { Write-Host 'Installed (self-test skipped).'; exit 0 }
Write-Host '4/4 self-test: one search and one page, through your chosen route (Tor unless you picked another). Tor''s first start can take some minutes.'
& $Py -I "$Root\tools\search_helper.py" --root $Root --selftest
if ($LASTEXITCODE) { throw 'The self-test failed: see the lines above. Nothing is turned on.' }
Write-Host 'Done. Turn on Private web search in Chat settings or Code > Settings.'
