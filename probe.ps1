param($Part, $Mode)
$ErrorActionPreference = 'Continue'; $ProgressPreference = 'SilentlyContinue'
$w = "$env:TEMP\sac"; New-Item -ItemType Directory -Force $w | Out-Null
"Windows $((Get-CimInstance Win32_OperatingSystem).Version); SAC state: $((Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\CI\Policy' -ErrorAction SilentlyContinue).VerifiedAndReputablePolicyState)"
$ex = 'C:\Windows\schemas\CodeIntegrity\ExamplePolicies'; (Get-ChildItem $ex -ErrorAction SilentlyContinue).Name -join ', '
$src = "$ex\SmartAppControl.xml"
if (-not (Test-Path $src)) { 'no SmartAppControl.xml here'; exit 1 }
Copy-Item $src "$w\p.xml"; attrib -r "$w\p.xml"
"options: " + ((([xml](Get-Content "$w\p.xml" -Raw)).SiPolicy.Rules.Rule.Option) -join ' | ')
Set-CIPolicyIdInfo -FilePath "$w\p.xml" -PolicyName 'LikeSmartAppControl' -ResetPolicyID
if ($Mode -eq 'audit') { Set-RuleOption -FilePath "$w\p.xml" -Option 3 }
$x = [xml](Get-Content "$w\p.xml" -Raw); foreach ($n in @($x.SiPolicy.Rules.Rule | Where-Object { $_.Option -like '*Conditional Windows Lockdown*' })) { [void]$n.ParentNode.RemoveChild($n) }; $x.Save("$w\p.xml")
"options now: " + (($x.SiPolicy.Rules.Rule.Option) -join ' | ')
$id = ([xml](Get-Content "$w\p.xml" -Raw)).SiPolicy.PolicyID
ConvertFrom-CIPolicy -XmlFilePath "$w\p.xml" -BinaryFilePath "$w\$id.cip" | Out-Null
appidtel.exe start; Start-Sleep 3
auditpol /set /subcategory:"{0CCE9226-69AE-11D9-BED3-505054503030}" /success:enable | Out-Null   # Filtering Platform Connection: 5154 listen, 5158 bind
# The engine folder as an install leaves it, before the policy is on.
New-Item -ItemType Directory -Force C:\Northstar | Out-Null; Copy-Item desktop C:\Northstar\Engine -Recurse
"deploy: " + (CiTool.exe --update-policy "$w\$id.cip" -json | Out-String).Trim()
"active: " + (((CiTool.exe -lp -json | Out-String | ConvertFrom-Json).Policies | Where-Object { $_.IsEnforced -or $_.FriendlyName -like 'Like*' } | ForEach-Object { "$($_.FriendlyName) enforced=$($_.IsEnforced) authorized=$($_.IsAuthorized)" }) -join '; ')
$from = Get-Date
# Does it catch anything? A program nobody has ever seen, made here.
$src2 = 'public class P { public static void Main() { System.Console.WriteLine("own program ran ' + [guid]::NewGuid() + '"); } }'
Add-Type -TypeDefinition $src2 -OutputAssembly "$w\control.exe" -OutputType ConsoleApplication
try { & "$w\control.exe" } catch { "control: $($_.Exception.Message)" }
. C:\Northstar\Engine\tools\install-state.ps1
if ($Part -eq 'old') {
    Remove-Item C:\Northstar\Engine -Recurse -Force; Copy-Item old\desktop C:\Northstar\Engine -Recurse; New-Item -ItemType Directory -Force C:\Northstar\Engine\logs | Out-Null
    foreach ($f in 'install-ffmpeg', 'setup-audio', 'setup-clip') { $o = powershell -NoProfile -ExecutionPolicy Bypass -File "C:\Northstar\Engine\tools\$f.ps1" 2>&1; "$f exit $LASTEXITCODE"; $o | Select-Object -Last 3 }
    Set-Content C:\Northstar\Engine\install-old.txt x
} elseif ($Part -eq 'gateway') {
    $p = Start-Process powershell.exe '-NoProfile -NonInteractive -ExecutionPolicy Bypass -File C:\Northstar\Engine\gateway.ps1' -PassThru -WindowStyle Hidden; Start-Sleep 40
    foreach ($u in 'whoami', 'status', 'setup', 'health') { try { "$u " + [int](Invoke-WebRequest -UseBasicParsing "http://127.0.0.1:1240/gw/$u" -TimeoutSec 30).StatusCode } catch { "$u $($_.Exception.Message)" } }
    Get-Content C:\Northstar\Engine\logs\gateway.log -Tail 12
} else {
Set-InstallPart $Part 'waiting'
powershell -NoProfile -ExecutionPolicy Bypass -File C:\Northstar\Engine\tools\install-parts.ps1 -Kind parts 2>&1 | Out-Null
}
"PART: " + (Get-Content "C:\Northstar\Engine\install\$Part.json" -Raw)
if (Test-Path C:\Northstar\Engine\logs\clip-setup.log) { '--- clip-setup.log'; Get-Content C:\Northstar\Engine\logs\clip-setup.log | Where-Object { $_ -match '^>|^exit|block|polic' } }
if ($Part -eq 'clip') {
    $base = (Get-ChildItem C:\Northstar\Engine\tools\python -Recurse -Filter python.exe | Select-Object -First 1).FullName; "base python: $base $((Get-AuthenticodeSignature $base).Status)"
    $py = 'C:\Northstar\Engine\clip\.venv\Scripts\python.exe'
    '--- python, everything a job loads'; & $py -I -c "import autoclip.cli, faster_whisper, mediapipe, cv2, scenedetect, ctranslate2, onnxruntime; from autoclip.pipeline import export, ingest, runner; print('loads')" 2>&1 | Select-Object -Last 5
    '--- launchers'; Get-ChildItem C:\Northstar\Engine\clip\.venv\Scripts\*.exe | ForEach-Object { "$($_.Name) $($_.Length) $((Get-AuthenticodeSignature $_.FullName).Status) $((Get-FileHash $_.FullName).Hash.Substring(0,16))" }
}
if ($Part -eq 'music') {
    $env:PATH = "C:\Northstar\Engine\tools\ffmpeg\bin;$env:PATH"; $env:PYTHONUTF8 = '1'
    $p = Start-Process cmd.exe '/c "C:\Northstar\Engine\audio\ace-step\.venv\Scripts\python.exe -u -c "from acestep.api_server import main; main()" --host 127.0.0.1 --port 8001 > C:\music.log 2>&1"' -WorkingDirectory C:\Northstar\Engine\audio\ace-step -PassThru -WindowStyle Hidden
    for ($i = 0; $i -lt 100; $i++) { try { "music answers after $i s: " + (Invoke-WebRequest -UseBasicParsing http://127.0.0.1:8001/health -TimeoutSec 5).Content.Substring(0, 80); break } catch { Start-Sleep 1 } }; Get-Content C:\music.log -Tail 15; taskkill /PID $p.Id /T /F | Out-Null
}
if ($Part -eq 'voice') {
    foreach ($s in @(@('voice', 'voice_server.py'), @('speech', 'speech_server.py'))) { $py = "C:\Northstar\Engine\audio\$($s[0])\.venv\Scripts\python.exe"; $p = Start-Process $py "-I C:\Northstar\Engine\audio\$($s[1])" -PassThru -NoNewWindow; Start-Sleep 25; taskkill /PID $p.Id /T /F | Out-Null }
}
if ($Part -eq 'llm') { $p = Start-Process C:\Northstar\Engine\llama.cpp\llama-server.exe '--host 127.0.0.1 --port 8099' -PassThru -NoNewWindow; Start-Sleep 10; taskkill /PID $p.Id /T /F | Out-Null }
if ($Part -eq 'image') { $p = Start-Process C:\Northstar\Engine\sd\sd-server.exe '--listen-ip 127.0.0.1 --listen-port 1234' -PassThru -NoNewWindow; Start-Sleep 10; taskkill /PID $p.Id /T /F | Out-Null }
Start-Sleep 5
'=== WOULD BE BLOCKED (3076 audit, 3077 enforced)'
$ev = @(Get-WinEvent -FilterHashtable @{ LogName = 'Microsoft-Windows-CodeIntegrity/Operational'; Id = 3076, 3077; StartTime = $from } -ErrorAction SilentlyContinue)
$ev | ForEach-Object { $d = @{}; ([xml]$_.ToXml()).Event.EventData.Data | ForEach-Object { $d[$_.Name] = $_.'#text' }; "$($_.Id) $(($d['File Name'] -replace '^\\Device\\HarddiskVolume\d+', '') ) <- $(Split-Path -Leaf $d['Process Name'])" } | Group-Object | Sort-Object Count -Descending | Select-Object -First 80 | ForEach-Object { "$($_.Count)x $($_.Name)" }
"total events $($ev.Count); all ids: " + ((Get-WinEvent -FilterHashtable @{ LogName = 'Microsoft-Windows-CodeIntegrity/Operational'; StartTime = $from } -ErrorAction SilentlyContinue | Group-Object Id | ForEach-Object { "$($_.Name)=$($_.Count)" }) -join ' ')
'=== LISTENS AND BINDS under C:\Northstar'
Get-WinEvent -FilterHashtable @{ LogName = 'Security'; Id = 5154, 5158; StartTime = $from } -ErrorAction SilentlyContinue | ForEach-Object { $d = @{}; ([xml]$_.ToXml()).Event.EventData.Data | ForEach-Object { $d[$_.Name] = $_.'#text' }; if ($d.Application -match 'northstar|python|uv' -or ($_.Id -eq 5154 -and $d.SourceAddress -notmatch '^127|^::1')) { "$($_.Id) proto $($d.Protocol) $($d.SourceAddress) $(if ($_.Id -eq 5154) { $d.SourcePort }) $(Split-Path -Leaf $d.Application)" } } | Group-Object | Sort-Object Count -Descending | Select-Object -First 40 | ForEach-Object { "$($_.Count)x $($_.Name)" }

'=== RULES Windows made because it asked'; Get-NetFirewallRule -Direction Inbound | Where-Object { $_.Name -match 'Query User' } | ForEach-Object { "$($_.DisplayName) $($_.Action)" }
