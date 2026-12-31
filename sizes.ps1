param([string]$Part)
$ErrorActionPreference = 'Continue'; $ProgressPreference = 'SilentlyContinue'
Copy-Item "$env:SystemRoot\System32\where.exe" "$env:SystemRoot\System32\nvidia-smi.exe"
$eng = 'D:\N\Northstar\Engine'
function Net { $i = (Get-NetRoute -DestinationPrefix '0.0.0.0/0' | Sort-Object RouteMetric | Select-Object -First 1).ifIndex; (Get-NetAdapter -InterfaceIndex $i | Get-NetAdapterStatistics).ReceivedBytes }
function Free { (Get-PSDrive D).Free }
if ($Part -eq 'code') { $null = 1 } else {
    New-Item -ItemType Directory -Force $eng | Out-Null; Copy-Item desktop\* $eng -Recurse -Force
    . "$eng\tools\install-state.ps1"; Set-InstallPart $Part 'waiting' }
$lines = [Collections.Generic.HashSet[string]]::new(); $n0 = Net; $f0 = Free; $t = [Diagnostics.Stopwatch]::StartNew()
$p = if ($Part -eq 'code') { Start-Process powershell.exe "-NoProfile -ExecutionPolicy Bypass -File scripts\install.ps1 -Yes -Skip engines,audio,clip -Folder D:\N\Northstar" -PassThru -NoNewWindow } else { Start-Process powershell.exe "-NoProfile -ExecutionPolicy Bypass -File $eng\tools\install-parts.ps1" -PassThru -NoNewWindow }
$null = $p.Handle
while ($t.Elapsed.TotalMinutes -lt 30) {
    foreach ($f in Get-ChildItem "$eng\install\run-*.err" -ErrorAction SilentlyContinue) { try { $s = [IO.File]::Open($f.FullName, 'Open', 'Read', 'ReadWrite, Delete'); $x = (New-Object IO.StreamReader $s).ReadToEnd(); $s.Dispose(); foreach ($m in [regex]::Matches($x, 'Downloading \S+ \([\d.]+[KMG]iB\)')) { $null = $lines.Add($m.Value) } } catch {} }
    try { $x = [IO.File]::ReadAllText("$eng\install\$Part.json") | ConvertFrom-Json; if ($x.total -gt 20MB -and $x.text -notmatch ':') { $null = $lines.Add("FILE $($x.text) $([Math]::Round($x.total / 1e6)) MB") }; $st = $x.state } catch {}
    if ($Part -eq 'code') { if ($st -in 'ok', 'failed') { break } } elseif ($p.HasExited) { break }
    Start-Sleep -Milliseconds 250
}
$n1 = Net; $f1 = Free
"MEASURED $Part`: $([Math]::Round(($n1 - $n0) / 1e6)) MB received, $([Math]::Round(($f0 - $f1) / 1e9, 2)) GB of disk, $([int]$t.Elapsed.TotalSeconds) s"
Get-Content "$eng\install\$Part.json"
$lines | Sort-Object
foreach ($d in 'tools\uv-cache', 'tools\python', 'tools\ffmpeg', 'audio', 'clip', 'cad', 'sd', 'llama.cpp', 'tools\opencode', 'install') { if (Test-Path "$eng\$d") { "DIR $d $([Math]::Round((Get-ChildItem "$eng\$d" -Recurse -File -Force | Measure-Object Length -Sum).Sum / 1e9, 2)) GB" } }
Get-ChildItem $eng -Recurse -File -Force -ErrorAction SilentlyContinue | Where-Object { $_.Length -gt 80MB -and $_.FullName -notmatch 'uv-cache' } | Sort-Object Length -Descending | Select-Object -First 14 | ForEach-Object { "BIG $([Math]::Round($_.Length / 1e6)) MB $($_.FullName.Substring($eng.Length))" }
if (Test-Path "$eng\tools\uv-cache") { $c = [Diagnostics.Stopwatch]::StartNew(); [IO.Directory]::Delete("\\?\$eng\tools\uv-cache", $true); "CACHE gone in $([Math]::Round($c.Elapsed.TotalSeconds, 1)) s, disk now $([Math]::Round(($f0 - (Free)) / 1e9, 2)) GB" }
foreach ($l in 'audio-setup.log', 'clip-setup.log', 'cad-setup.log') { if (Test-Path "$eng\logs\$l") { "== $l"; Get-Content "$eng\logs\$l" | Where-Object { $_ -match 'nvidia|torch|ctranslate|onnx|cuda' } | Select-Object -Last 40 } }
exit 0
