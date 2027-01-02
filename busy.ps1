# An antivirus that is on: what the install line does before and after the fix. Windows' own one stands in for other makers'.
$new = '773a72c2b86932964dc86ed14b08152c96872f63'; $old = '49fdeefc52a0f2ef96b908f3c30802bdc0cea9cd'
$ErrorActionPreference = 'Continue'
foreach ($p in @((Get-MpPreference).ExclusionPath)) { if ($p) { "exception removed: $p"; Remove-MpPreference -ExclusionPath $p } }
Set-MpPreference -DisableRealtimeMonitoring $false -DisableScriptScanning $false -DisableBehaviorMonitoring $false -DisableIOAVProtection $false; Start-Service WinDefend -ErrorAction SilentlyContinue; Start-Sleep 15
Get-MpComputerStatus | Format-List AMRunningMode, RealTimeProtectionEnabled, AntivirusEnabled, AntivirusSignatureVersion, OnAccessProtectionEnabled | Out-String
# The test pattern every antivirus knows, in two halves so that this file isn't one.
$e1 = 'X5O!P%@AP[4\PZX54(P^)7CC)7}$EICAR-STANDARD'; $e2 = '-ANTIVIRUS-TEST-FILE!$H+H*'
$t = "$env:LOCALAPPDATA\eicar-try.txt"; try { [IO.File]::WriteAllText($t, $e1 + $e2); Start-Sleep 2; $null = [IO.File]::ReadAllText($t); 'RESULT the antivirus is NOT on here' } catch { "RESULT the antivirus is on: $($_.Exception.GetBaseException().Message) ($('{0:X8}' -f $_.Exception.GetBaseException().HResult))" }
$setup = "$env:LOCALAPPDATA\Northstar"
[IO.File]::WriteAllBytes("$env:RUNNER_TEMP\pattern.bin", [byte[]]@([Text.Encoding]::ASCII.GetBytes($e1 + $e2) | ForEach-Object { $_ -bxor 90 }))   # scrambled, so that only the unpacked file is one
# What the pasted line does, with one file of the download turned into that pattern as it arrives.
function Line($sha, $file) {
    $g = (Invoke-WebRequest -UseBasicParsing "https://raw.githubusercontent.com/TheNeuroDev/Northstar-Studio/$sha/get.ps1").Content
    $pre = "function Tamper(`$z) { Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem; `$a = [IO.Compression.ZipFile]::Open(`$z, 'Update'); `$e = `$a.Entries | Where-Object FullName -like '*/$file'; if (`$e) { `$n = `$e.FullName; `$e.Delete(); `$s = `$a.CreateEntry(`$n).Open(); `$b = [byte[]]@([IO.File]::ReadAllBytes('$env:RUNNER_TEMP\pattern.bin') | ForEach-Object { `$_ -bxor 90 }); `$s.Write(`$b, 0, `$b.Length); `$s.Dispose() } else { 'not in the download: $file' }; `$a.Dispose() }`n"
    if ($file) { $g = $g.Replace("`nfunction Get-Northstar(", "`n$pre`nfunction Get-Northstar(").Replace('Add-Type -AssemblyName System.IO.Compression.FileSystem', 'Tamper "$new\northstar.zip"; Add-Type -AssemblyName System.IO.Compression.FileSystem') }
    $g = $g.Replace("Get-Northstar `$Version `$Options", "Get-Northstar '$sha' @('-Plan')"); [IO.File]::WriteAllText("$env:RUNNER_TEMP\l.ps1", $g)
    "== $($sha.Substring(0, 7)), blocked: $file"
    $o = (& powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$env:RUNNER_TEMP\l.ps1" 2>&1 | ForEach-Object { "$_" }); $o | Where-Object { $_.Trim() } | Select-Object -First 9 | ForEach-Object { "RESULT   $_" }
    "RESULT   left behind: $(@(Get-ChildItem $setup -ErrorAction SilentlyContinue | ForEach-Object Name) -join ', ')"
}
Line $old 'tests/get_line_test.ps1'
Line $new 'tests/get_line_test.ps1'
Line $new 'desktop/gateway.ps1'
Line $new 'desktop/web/index.html'
Line $new ''
'== every file that ships, looked through'
$mp = @(Get-ChildItem "$env:ProgramData\Microsoft\Windows Defender\Platform\*\MpCmdRun.exe" -ErrorAction SilentlyContinue | Sort-Object FullName)[-1].FullName; if (-not $mp) { $mp = "$env:ProgramFiles\Windows Defender\MpCmdRun.exe" }
& $mp -Scan -ScanType 3 -File "$setup\Setup" -DisableRemediation 2>&1 | Select-Object -Last 4 | ForEach-Object { "RESULT   ships: $_" }; "RESULT   exit $LASTEXITCODE"
New-Item -ItemType Directory "$env:RUNNER_TEMP\all" -Force | Out-Null; curl.exe -sSL -o "$env:RUNNER_TEMP\o.zip" "https://codeload.github.com/TheNeuroDev/Northstar-Studio/zip/$old"; Expand-Archive "$env:RUNNER_TEMP\o.zip" "$env:RUNNER_TEMP\all" -Force
& $mp -Scan -ScanType 3 -File "$env:RUNNER_TEMP\all" -DisableRemediation 2>&1 | Select-Object -Last 4 | ForEach-Object { "RESULT   whole repo at 49fdeef: $_" }; "RESULT   exit $LASTEXITCODE"
Get-MpThreatDetection | ForEach-Object { "RESULT   seen: $($_.Resources -join ' ') $($_.ActionSuccess)" }
'== the install for real, with it on'
Copy-Item "$env:SystemRoot\System32\where.exe" "$env:SystemRoot\System32\nvidia-smi.exe"
& cmd.exe /c "`"$setup\Setup\Install.cmd`" -Yes -With none < nul" 2>&1 | Select-Object -Last 6 | ForEach-Object { "RESULT   $_" }
try { "RESULT   the page answers: $((Invoke-WebRequest -UseBasicParsing 'http://127.0.0.1:1240/' -TimeoutSec 60).StatusCode)" } catch { "RESULT   the page doesn't answer: $_" }
"RESULT   gone from C:\Northstar\Engine: $(@(Get-ChildItem "$setup\Setup\desktop" -Recurse -File | Where-Object { -not (Test-Path ($_.FullName.Replace("$setup\Setup\desktop", 'C:\Northstar\Engine'))) } | ForEach-Object Name) -join ', ')"
exit 0
