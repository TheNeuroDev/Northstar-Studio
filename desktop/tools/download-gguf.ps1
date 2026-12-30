# Downloads GGUF model files from Hugging Face into <Northstar>\models, the same way the other download scripts do:
# re-runnable (finished files are skipped, partial files resume), a .done marker beside each finished file (the page
# lists a model without one as still downloading).
#   powershell -ExecutionPolicy Bypass -File C:\Northstar\Engine\tools\download-gguf.ps1 -Repo owner/Some-Model-GGUF -Files 'Q4/a-00001-of-00002.gguf','Q4/a-00002-of-00002.gguf'
# Files are saved under their own name (the repo's folder is dropped). Progress: <Northstar>\logs\model-download.log
param([Parameter(Mandatory = $true)][string]$Repo, [Parameter(Mandatory = $true)][string[]]$Files)
$Files = @($Files | ForEach-Object { $_ -split ',' } | Where-Object { $_ })   # -File passes a list as one comma-joined string
$Root = Split-Path -Parent $PSScriptRoot   # the Northstar folder (this script lives in its tools folder)
$ErrorActionPreference = 'Continue'
$Dir = "$Root\models"
$Log = "$Root\logs\model-download.log"
function Log($m) { Add-Content -Path $Log -Value "$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss') $m" }
if ($Repo -notmatch '^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$') { Log "bad repo name: $Repo"; exit 1 }
New-Item -ItemType Directory -Force -Path $Dir, (Split-Path $Log) | Out-Null
Log "=== download started: $Repo ==="
$failed = 0
# The checksum that Hugging Face publishes for each file. Without the list the files still come, and the log says they weren't compared.
$sums = @{}
try { [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; foreach ($x in @(Invoke-RestMethod -UseBasicParsing "https://huggingface.co/api/models/$Repo/tree/main?recursive=true")) { if ($x.lfs) { $sums[[string]$x.path] = ([string]$x.lfs.oid).ToLowerInvariant() } } } catch { Log "no list of checksums: $($_.Exception.Message)" }
foreach ($f in $Files) {
    if ($f -notmatch '^[A-Za-z0-9_.\-/]+\.gguf$' -or $f -match '\.\.') { Log "skip $f (not a .gguf path)"; $failed++; continue }
    $dest = Join-Path $Dir (Split-Path -Leaf $f)
    if (Test-Path "$dest.done") { Log "skip $f (done)"; continue }
    if ((Test-Path "$dest") -and -not (Test-Path "$dest.part")) { Move-Item -LiteralPath $dest "$dest.part" }   # half of it, from before halves had a name of their own: it goes on there
    Log "get  $f"
    # Abort any connection that nearly stands still (under 50 KB/s for 30 s) and resume on a fresh one (curl exit 28 = too slow).
    for ($try = 1; $try -le 300; $try++) {
        & curl.exe -L --fail --speed-limit 50000 --speed-time 30 -C - -s -S -o "$dest.part" "https://huggingface.co/$Repo/resolve/main/$f" 2>&1 | ForEach-Object { Log "     $_" }
        if ($LASTEXITCODE -eq 0 -or $LASTEXITCODE -eq 22) { break }
        Start-Sleep -Seconds 2
    }
    if ($LASTEXITCODE -eq 0 -and $sums[$f] -match '^[0-9a-f]{64}$' -and (Get-FileHash -LiteralPath "$dest.part" -Algorithm SHA256).Hash -ne $sums[$f]) { Remove-Item -LiteralPath "$dest.part"; Log "FAIL $f (damaged: its checksum doesn't match, so it was deleted)"; $failed++; continue }
    if ($LASTEXITCODE -eq 0 -and -not $sums[$f]) { Log "     $f was not compared with a checksum" }
    if ($LASTEXITCODE -eq 0) { Move-Item -LiteralPath "$dest.part" $dest -Force; New-Item -ItemType File -Force "$dest.done" | Out-Null; Log "ok   $f $([math]::Round((Get-Item $dest).Length / 1GB, 2)) GB" }
    else { Log "FAIL $f (curl exit $LASTEXITCODE)"; $failed++ }
}
Log "=== download finished: $Repo ($failed failed) ==="
exit [int]($failed -gt 0)
