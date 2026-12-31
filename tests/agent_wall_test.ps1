# Code's wall, for real: sets up the agent user on THIS computer with tools\setup-agent-user.ps1, tries to break out as
# that user, breaks the wall on purpose, repairs it, takes it all away again, and does it once more on another drive.
# It makes a Windows user, tasks, two small virtual drives and folder permissions on every drive, so it runs only on a
# computer that is thrown away afterwards: GitHub's (job "Code's wall" in .github\workflows\tests.yml), never in run.ps1.
#   powershell -File tests\agent_wall_test.ps1
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { Write-Output 'Runs only on GitHub: it adds a Windows user and changes permissions on every drive.'; exit 2 }
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
$repo = Split-Path -Parent $PSScriptRoot
function Run($file, [string[]]$more = @()) {   # $out, $code, $secs
    $t = [Diagnostics.Stopwatch]::StartNew(); $old = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
    $script:out = @(& powershell -NoProfile -ExecutionPolicy Bypass -File $file @more 2>&1 | ForEach-Object { "$_" }); $script:code = $LASTEXITCODE
    $ErrorActionPreference = $old; $script:secs = [int]$t.Elapsed.TotalSeconds
    $script:out | Where-Object { $_ -notmatch '^PASS' } | ForEach-Object { "    $_" }; "    ($(@($script:out -match '^PASS').Count) PASS, exit $code, $secs s)"
}
# As Install.cmd leaves it just before Code's part: the files in place, no project yet, no gateway task.
function Lay-Out($ns) {
    $script:eng = "$ns\Engine"; $script:proj = "$ns\Code\demo"
    New-Item -ItemType Directory -Force -Path $eng, "$ns\Studio", "$ns\Chats", "$ns\Code" | Out-Null
    Copy-Item -Path "$repo\desktop\*" -Destination $eng -Recurse -Force
    New-Item -ItemType Directory -Force -Path "$eng\logs", "$eng\secrets", "$eng\config", "$eng\tools\opencode" | Out-Null
    [IO.File]::WriteAllText("$eng\config\paths.json", (@{ code = "$ns\Code"; studio = "$ns\Studio"; chats = "$ns\Chats" } | ConvertTo-Json))
    Set-Content "$eng\secrets\opencode-password.txt" 'not-a-real-one'
    Copy-Item "$env:SystemRoot\System32\where.exe" "$eng\tools\opencode\opencode.exe"   # only read by the test, never Code itself
}
function Wall { $f = "$eng\config\agent-wall.json"; if (Test-Path -LiteralPath $f) { Get-Content -Raw -LiteralPath $f | ConvertFrom-Json } }
# Runs lines as the agent's own user, through its own task: each is name = script; the answer is a list of the names that worked.
function As-Agent($what) {
    $dir = "$eng\agent"; $o = "$dir\home\as-agent.txt"; Remove-Item -LiteralPath $o -Force -ErrorAction SilentlyContinue
    $body = '$ErrorActionPreference = "Stop"' + "`r`n" + (($what.Keys | ForEach-Object { "try { `$null = & { $($what[$_]) }; '+$_' } catch { '-$_ ' + `$_.Exception.GetBaseException().Message }" }) -join "`r`n") + "`r`n'END'"
    [IO.File]::WriteAllText("$dir\as-agent.ps1", $body)
    $run = @{ exe = 'powershell.exe'; args = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "$dir\as-agent.ps1"); cwd = "$dir\home"; log = $o; env = @{} }
    [IO.File]::WriteAllText("$dir\run.json", ($run | ConvertTo-Json -Depth 5))
    Start-ScheduledTask -TaskName 'Northstar Code Agent'
    for ($i = 0; $i -lt 60; $i++) { Start-Sleep 1; if ((Test-Path -LiteralPath $o) -and (Select-String -LiteralPath $o -Pattern '^END' -Quiet)) { break } }
    $script:did = @(Get-Content -LiteralPath $o); $did | ForEach-Object { "    $_" }
}
function Did($n) { return [bool](@($did | Where-Object { $_ -eq "+$n" }).Count) }
function Refused($n) { return [bool](@($did | Where-Object { $_ -like "-$n *denied*" }).Count) }
function In-Reach($ns) {
    New-Item -ItemType Directory -Force $proj | Out-Null
    As-Agent ([ordered]@{
        project = "[IO.File]::WriteAllText('$proj\a.txt', 'x'); Move-Item '$proj\a.txt' '$proj\b.txt'; Remove-Item '$proj\b.txt'"
        home = "[IO.File]::WriteAllText('$eng\agent\home\a.txt', 'x'); Move-Item '$eng\agent\home\a.txt' '$eng\agent\home\b.txt'; Remove-Item '$eng\agent\home\b.txt'"
        listns = "[IO.Directory]::GetFileSystemEntries('$ns')"; listengine = "[IO.Directory]::GetFileSystemEntries('$eng')"; gateway = "[IO.File]::ReadAllText('$eng\gateway.ps1')"
        password = "[IO.File]::ReadAllText('$eng\secrets\opencode-password.txt')"; newcode = "[IO.File]::WriteAllText('$ns\Code\x.txt', 'x')"
        deep = "[IO.File]::ReadAllText('C:\Other stuff\deep\note.txt')"; ntfs = "[IO.File]::ReadAllText('N:\deep\note.txt')"; listntfs = "[IO.Directory]::GetFileSystemEntries('N:\')"; makentfs = "[IO.File]::WriteAllText('N:\x.txt', 'x')"
        exfat = "[IO.File]::ReadAllText('V:\deep\note.txt')"; makec = "[IO.File]::WriteAllText('C:\x.txt', 'x')"; listc = "[IO.Directory]::GetFileSystemEntries('C:\')" })
    Check 'it can make, move and delete files in a project and in its own folder, with PowerShell''s own commands' ((Did 'project') -and (Did 'home'))
    Check 'it can''t list Northstar''s folders, read its gateway or the Code password, or put a file beside the projects' ((Refused 'listns') -and (Refused 'listengine') -and (Refused 'gateway') -and (Refused 'password') -and (Refused 'newcode'))
    Check 'it can''t read a file deep in another folder on C: or on another drive, list that drive, or make a file on either' ((Refused 'deep') -and (Refused 'ntfs') -and (Refused 'listntfs') -and (Refused 'makentfs') -and (Refused 'makec'))
    Check 'it sees the names at the top of C:, as the wall says' (Did 'listc')
    Check 'a memory card''s file system (exFAT) keeps nobody out, as the wall says' (Did 'exfat')
}

'== two small drives: NTFS (N:) and exFAT (V:), like a memory card'
$dp = foreach ($d in @('N', 'ntfs'), @('V', 'exfat')) { "create vdisk file=`"$env:RUNNER_TEMP\wall-$($d[0]).vhd`" maximum=300 type=expandable"; 'attach vdisk'; 'create partition primary'; "format fs=$($d[1]) quick"; "assign letter=$($d[0])" }
[IO.File]::WriteAllLines("$env:RUNNER_TEMP\dp.txt", [string[]]$dp); & diskpart.exe /s "$env:RUNNER_TEMP\dp.txt" | Select-String 'error|success' | ForEach-Object { "    $_" }
foreach ($d in 'C:\Other stuff\deep', 'N:\deep', 'V:\deep') { New-Item -ItemType Directory -Force $d | Out-Null; Set-Content "$d\note.txt" 'x' }

# A folder with a permission of its own for everyone, as some installers leave: that beats a rule it only inherits.
New-Item -ItemType Directory -Force 'C:\Open to all' | Out-Null; & icacls.exe 'C:\Open to all' /grant '*S-1-1-0:(OI)(CI)M' /Q | Out-Null

''; '== first set-up, no project yet, gateway not running'
Lay-Out 'C:\Northstar'
Run "$eng\tools\setup-agent-user.ps1"; $first = $secs
Check 'every probe passed' ($code -eq 0 -and ($out -match '^RESULT PASS'))
Check 'the gateway''s probes say they were skipped, not passed' (@($out -match '^SKIP').Count -eq 5)
Check 'it says it is still working on a full drive' ([bool]($out -match 'keeping the agent out of C:') -and [bool]($out -match 'still working on C:|C:\\ done'))
Check 'the exFAT drive is named as not covered, and only that' (@($out -match '^NOTE').Count -eq 1 -and ($out -match '^NOTE  not covered: V:\\ \(exFAT\)') -and (Wall).state -eq 'ok' -and "$((Wall).open)" -eq 'V:\ (exFAT)')
In-Reach 'C:\Northstar'

''; '== the test alone, with the gateway running and a project there'
$gw = Start-Process powershell.exe -ArgumentList "-NoProfile -NonInteractive -ExecutionPolicy Bypass -File `"$eng\gateway.ps1`"" -WindowStyle Hidden -PassThru
for ($i = 0; $i -lt 90; $i++) { Start-Sleep 1; try { $null = Invoke-RestMethod 'http://127.0.0.1:1240/gw/health' -TimeoutSec 3; break } catch {} }
Run "$eng\tools\agent-sandbox-test.ps1"
Check 'every probe passed, the gateway''s too' ($code -eq 0 -and ($out -match '^RESULT PASS') -and -not ($out -match '^SKIP'))
$st = Invoke-RestMethod 'http://127.0.0.1:1240/gw/status'
Check 'the gateway counts Code as installed' ($st.installed.code -eq $true -and $st.code_wall -eq '')

''; '== the gateway''s rights: what it really has, not what its task asks for'
$a = New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$eng\gateway.ps1`""
Register-ScheduledTask -TaskName 'Northstar Gateway' -Action $a -Principal (New-ScheduledTaskPrincipal -UserId "$env:COMPUTERNAME\$env:USERNAME" -LogonType S4U -RunLevel Highest) | Out-Null
"    Windows asks before giving admin rights (EnableLUA): $((Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System').EnableLUA)"
Run "$eng\tools\setup-no-admin.ps1"
$h = Invoke-RestMethod 'http://127.0.0.1:1240/gw/health' -TimeoutSec 60
Check 'the task asks for normal rights, and the gateway says it has an administrator''s' ((Get-ScheduledTask 'Northstar Gateway').Principal.RunLevel -eq 'Limited' -and $h.admin -eq $true)
Check 'so the script doesn''t say "without admin rights"' ($code -eq 3 -and ($out -match 'Windows gave it administrator rights') -and -not ($out -match '^ok:'))
Run "$eng\tools\setup-no-admin.ps1" @('-Undo')
Check '-Undo: as admin, and it says so' ($code -eq 0 -and ($out -match '^ok: .*running as admin'))

''; '== set up again when nothing is wrong: no drive is written a second time'
Run "$eng\tools\setup-agent-user.ps1"
Check "it passes, much sooner ($secs s, the first took $first s)" ($code -eq 0 -and -not ($out -match 'keeping the agent out of') -and $secs -lt $first / 2)

''; '== a hole in the wall'
& icacls.exe 'C:\Other stuff' /inheritance:r /grant '*S-1-5-32-545:(OI)(CI)M' '*S-1-5-32-544:(OI)(CI)F' /Q | Out-Null
Run "$eng\tools\agent-sandbox-test.ps1"
Check 'the test fails and says where' ($code -eq 1 -and ($out -match '^FAIL  deny  write in C:\\Other stuff') -and (Wall).state -eq 'failed')
Run "$eng\mode.ps1" @('workspace')
Check 'Code doesn''t start' ($code -eq 1 -and "$out" -match 'Code is off because the agent''s wall failed its test')
Start-Sleep 31   # the gateway looks again at what is installed every 30 s
$st = Invoke-RestMethod 'http://127.0.0.1:1240/gw/status'
Check 'and the gateway no longer counts it as installed, and says why' ($st.installed.code -eq $false -and $st.code_wall -match 'failed its test')
$no = try { $null = Invoke-WebRequest -UseBasicParsing -Method Post -ContentType 'application/json' -Body '{}' -Headers @{ Origin = 'http://127.0.0.1:1240' } 'http://127.0.0.1:1240/gw/code/settings/start'; 200 } catch { [int]$_.Exception.Response.StatusCode }
Check 'nor does the page''s Start get it going' ($no -eq 409)
Run "$eng\tools\setup-agent-user.ps1"
Check 'setting it up again repairs it' ($code -eq 0 -and (Wall).state -eq 'ok')

''; '== taking it all away'
Stop-ScheduledTask 'Northstar Gateway'; Stop-Process -Id $gw.Id -Force -ErrorAction SilentlyContinue
$sid = (Get-LocalUser NorthstarAgent).SID.Value
Run "$eng\tools\uninstall.ps1" @('-Yes')
$left = @(foreach ($d in 'C:\', 'D:\', 'N:\', $env:PUBLIC, 'C:\Other stuff', 'C:\Northstar') { if ((Get-Acl -LiteralPath $d).GetAccessRules($true, $true, [Security.Principal.SecurityIdentifier]) | Where-Object { $_.IdentityReference.Value -eq $sid }) { $d } })
Check "no rule for the agent is left$(if ($left) { ': ' + ($left -join ', ') })" (-not $left -and -not (Get-LocalUser NorthstarAgent -ErrorAction SilentlyContinue))

''; '== Northstar on another drive'
Lay-Out 'N:\Northstar'
Run "$eng\tools\setup-agent-user.ps1"
Check 'every probe passed' ($code -eq 0 -and ($out -match '^RESULT PASS'))
In-Reach 'N:\Northstar'
''
if ($fails) { "FAILED: $fails"; exit 1 }
'all passed'
