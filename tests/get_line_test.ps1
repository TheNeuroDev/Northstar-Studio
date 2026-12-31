# The install line for real: downloads Northstar with the line in the README, installs it, changes its version and back,
# and removes it, for this account and for one without administrator rights. It changes the computer and stands in for the
# NVIDIA driver, so it runs only on GitHub (job "Install line" in .github\workflows\tests.yml), never in run.ps1.
#   powershell -File tests\get_line_test.ps1 -Commit <the full commit to test, pushed>
# The engines, voice and Clip are skipped (gigabytes). What GitHub can't show:
# a person's own Windows with its permission window, SmartScreen or Smart App Control.
param([Parameter(Mandatory = $true)][string]$Commit)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { Write-Output 'Runs only on GitHub: it installs and removes Northstar.'; exit 2 }
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
$repo = Split-Path -Parent $PSScriptRoot
$line = [regex]::Match([IO.File]::ReadAllText("$repo\README.md"), '(?m)^\s*irm https://\S+/get\.ps1 \| iex\s*$').Value.Trim().Replace('/main/', "/$Commit/")
$more = "& ([scriptblock]::Create((irm https://raw.githubusercontent.com/TheNeuroDev/Northstar-Studio/$Commit/get.ps1)))"
$setup = "$env:LOCALAPPDATA\Northstar\Setup"
# GitHub's own computers share addresses, which use up the questions its API answers without a sign-in. get.ps1 has no part in this.
$auth = "`$PSDefaultParameterValues['Invoke-RestMethod:Headers'] = @{ Authorization = 'Bearer ' + `$env:GH_TOKEN }; "
# Runs a command line with Enter pressed whenever it asks, and stops it when it takes too long. $out, $code
$enter = "$env:RUNNER_TEMP\enter.txt"; [IO.File]::WriteAllText($enter, "`r`n" * 50)
function Go($command, [int]$secs = 240) {
    [IO.File]::WriteAllText("$env:RUNNER_TEMP\go.cmd", "@echo off`r`n$command`r`nexit /b %errorlevel%`r`n")
    $p = Start-Process cmd.exe "/c `"$env:RUNNER_TEMP\go.cmd`"" -RedirectStandardInput $enter -RedirectStandardOutput "$env:RUNNER_TEMP\go.txt" -RedirectStandardError "$env:RUNNER_TEMP\go.err" -NoNewWindow -PassThru; $null = $p.Handle
    $late = -not $p.WaitForExit($secs * 1000); if ($late) { Start-Process taskkill.exe "/F /T /PID $($p.Id)" -NoNewWindow -Wait }
    $script:code = if ($late) { -1 } else { $p.ExitCode }
    $script:out = [string](Get-Content -Raw "$env:RUNNER_TEMP\go.txt") + [string](Get-Content -Raw "$env:RUNNER_TEMP\go.err")
    ($out.Trim() -split "`r?`n") | ForEach-Object { "    $_" }
    if ($late) { "  FAIL stopped after $secs s"; $script:fails++ }
}
# What a person pastes, in a new window's shell where scripts are switched off, as on a new Windows.
function Paste($what, $shell = 'powershell', $before = '') {
    $env:PASTE = "$auth$before`n$what"
    Go "$shell -NoProfile -ExecutionPolicy Restricted -Command `"iex `$env:PASTE`""
}
function Marked($dir) { @(Get-ChildItem -LiteralPath $dir -Recurse -File -Force | Where-Object { Get-Item -LiteralPath $_.FullName -Stream Zone.Identifier -ErrorAction SilentlyContinue }) }
function Version($eng) { ([IO.File]::ReadAllText("$eng\VERSION") -split ' ')[0] }
function Alive { try { Invoke-RestMethod 'http://127.0.0.1:1240/gw/health' -TimeoutSec 60 } catch { $null } }
function Hashes($files) { @($files | ForEach-Object { (Get-FileHash -LiteralPath $_).Hash }) -join ' ' }

"== the README's line: $line"
Check 'the README has the line' ($line -match '^irm ')
if (Test-Path "$env:SystemRoot\System32\nvidia-smi.exe") { throw 'this computer has an NVIDIA driver' }
Paste $line
Check 'it says what it will do, and that the files match GitHub''s list' ($out -match 'Nothing is installed until you press Enter' -and $out -match 'All \d+ files match')
Check 'the installer starts, shows its plan and stops without an NVIDIA card' ($out -match 'Northstar install: plan' -and $out -match 'Nothing changed:' -and $out -match 'No NVIDIA driver found')
Check 'nothing is installed: no folder, no task' (-not (Test-Path 'C:\Northstar') -and -not (Get-ScheduledTask 'Northstar*' -ErrorAction SilentlyContinue))
$n = @(Get-ChildItem $setup -Recurse -File -Force).Count
Check "none of the $n files is marked as downloaded from the internet" ($n -gt 300 -and -not (Marked $setup).Count)
Set-Content "$env:TEMP\marked.cmd" 'x'; Set-Content "$env:TEMP\marked.cmd" -Stream Zone.Identifier "[ZoneTransfer]`r`nZoneId=3"
New-Item -ItemType Directory "$env:TEMP\marks" | Out-Null; Move-Item "$env:TEMP\marked.cmd" "$env:TEMP\marks\"
Check '(this test sees such a mark when there is one)' ((Marked "$env:TEMP\marks").Count -eq 1)
Check 'only its own folder is left' (@(Get-ChildItem (Split-Path $setup)).Count -eq 1)

"== PowerShell 7, options, a user folder with a space and an apostrophe"
$real = $env:LOCALAPPDATA; $env:LOCALAPPDATA = "$env:RUNNER_TEMP\Jo O'Brien\Local"; New-Item -ItemType Directory -Force $env:LOCALAPPDATA | Out-Null
Paste "$more -Version $Commit -Plan -Skip clip,code -Folder D:\Elsewhere" 'pwsh'
Check 'the plan has the options, and nothing changed' ($out -match 'Nothing changed \(plan only\)' -and $out -match 'clip\s+skipped' -and $out -match 'code\s+skipped' -and $out -match 'D:\\Elsewhere\\Engine')
Check 'the files are in that folder' (Test-Path -LiteralPath "$env:LOCALAPPDATA\Northstar\Setup\Install.cmd")
$env:LOCALAPPDATA = $real

"== a download that isn't what GitHub lists, and a version that isn't there"
$was = Hashes "$setup\Install.cmd"
$bad = @'
function Invoke-WebRequest { param([switch]$UseBasicParsing, $Uri, $OutFile)
    Microsoft.PowerShell.Utility\Invoke-WebRequest -UseBasicParsing $Uri -OutFile $OutFile
    Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
    $z = [IO.Compression.ZipFile]::Open($OutFile, 'Update'); $e = $z.Entries | Where-Object FullName -like '*/WHERE' | Select-Object -First 1
    if ('WHERE' -eq 'extra.txt') { $e = $z.CreateEntry(($z.Entries[0].FullName -replace '/.*', '') + '/extra.txt') }
    $s = $e.Open(); [void]$s.Seek(0, 'End'); $s.WriteByte(35); $s.Dispose(); $z.Dispose() }
'@
foreach ($f in 'scripts/install.ps1', 'Install.cmd', 'extra.txt') {
    Paste "$more -Version $Commit -Plan" 'powershell' $bad.Replace('WHERE', $f)
    Check "a changed or added file is refused: $f" ($out -match 'not what GitHub lists for this version' -and $out -notmatch 'Northstar install: plan')
}
Paste "$more -Version v99.0.0"
Check 'an unknown version is refused in plain words' ($out -match 'Nothing was installed or changed\. There is no version "v99\.0\.0"' -and $out -notmatch 'Northstar install: plan')
Check 'the files from before are still there' ((Hashes "$setup\Install.cmd") -eq $was -and @(Get-ChildItem (Split-Path $setup)).Count -eq 1)

"== install, use it, go to another version (main) and back with the line"
Copy-Item "$env:SystemRoot\System32\where.exe" "$env:SystemRoot\System32\nvidia-smi.exe"   # stands in for the driver's program
$few = '-Yes -Skip engines,audio,clip,code'; $ns = 'D:\Somewhere\Northstar'; $eng = "$ns\Engine"
Paste "$more -Version $Commit $few -Folder $ns"
Check 'Northstar is in the folder that was asked for, and answers' ((Test-Path "$eng\gateway.ps1") -and (Alive) -and $Commit.StartsWith((Version $eng)))
$files = "$ns\Studio\picture.png", "$ns\Chats\chat.json", "$ns\Code\demo\a.txt", "$eng\models\m.gguf", "$eng\secrets\s.txt", "$eng\config\chat-model.json"
foreach ($f in $files) { New-Item -ItemType Directory -Force (Split-Path $f) | Out-Null; [IO.File]::WriteAllText($f, "{ `"mine`": `"$(Split-Path $f -Leaf)`" }") }
$h = Hashes $files
Paste "$more -Version main $few -Folder $ns"
Check 'another version goes over it, and your settings, chats, creations, models and passwords are the same files' (-not $Commit.StartsWith((Version $eng)) -and (Alive) -and (Hashes $files) -eq $h)
Paste "$more -Version $Commit $few"   # no -Folder
Check 'the line finds that folder by itself, and makes no second Northstar' ($Commit.StartsWith((Version $eng)) -and -not (Test-Path 'C:\Northstar'))
Check 'it answers, says it is the new version, and your files are still the same' ("$((Invoke-WebRequest -UseBasicParsing 'http://127.0.0.1:1240/gw/ui.js').Content)" -match (Version $eng) -and (Hashes $files) -eq $h)

"== remove it with the Uninstall.cmd the line put there"
Go "`"$setup\Uninstall.cmd`" -Yes"
Check 'Northstar, its task and the downloaded files are gone' ($out -match 'Northstar is removed' -and -not (Test-Path $eng) -and -not (Test-Path (Split-Path $setup)) -and -not (Get-ScheduledTask 'Northstar*' -ErrorAction SilentlyContinue))
Check 'your files are still there' ((Test-Path $files[0]) -and (Test-Path $files[1]) -and (Test-Path $files[2]) -and (Test-Path "$ns\models-kept\m.gguf"))

"== 'No' in Windows' permission window"
$no = "$env:RUNNER_TEMP\no"; New-Item -ItemType Directory $no | Out-Null
$t = [IO.File]::ReadAllText("$repo\Install.cmd").Replace('fltmc >nul 2>&1', 'cmd /c exit 1').Replace('Start-Process -Verb RunAs -FilePath $env:ns', "throw 'The operation was canceled by the user.'; Write-Host ")
[IO.File]::WriteAllText("$no\Install.cmd", $t)
Go "`"$no\Install.cmd`""
Check 'it ends with a plain sentence, no red error, and nothing runs' ($code -eq 1 -and $out -match 'Windows gave no permission .* so nothing was installed\.' -and $out -notmatch 'canceled|At line|plan'); "    (exit $code)"

"== an account without administrator rights, with an administrator's password typed in"
$pw = "Ns-$([guid]::NewGuid())"; $jo = 'ns-jo'
New-LocalUser $jo -Password (ConvertTo-SecureString $pw -AsPlainText -Force) | Out-Null; Add-LocalGroupMember -SID 'S-1-5-32-545' -Member $jo
$cred = New-Object Management.Automation.PSCredential("$env:COMPUTERNAME\$jo", (ConvertTo-SecureString $pw -AsPlainText -Force)); $sid = (Get-LocalUser $jo).SID.Value
$box = 'C:\ns-box'; New-Item -ItemType Directory $box | Out-Null; & icacls.exe $box /grant "*${sid}:(OI)(CI)M" /Q | Out-Null
# What this account pastes: the line itself. Its Install.cmd then asks Windows for permission.
[IO.File]::WriteAllText("$box\line.ps1", "`$PSDefaultParameterValues['Invoke-RestMethod:Headers'] = @{ Authorization = 'Bearer ' + [IO.File]::ReadAllText('$box\t') }`r`n$more -Version $Commit -Plan`r`n'user: ' + [Security.Principal.WindowsIdentity]::GetCurrent().Name")
[IO.File]::WriteAllText("$box\t", $env:GH_TOKEN); Copy-Item $enter $box
$p = Start-Process cmd.exe "/c powershell -NoProfile -ExecutionPolicy Bypass -File $box\line.ps1 < $box\enter.txt > $box\out.txt 2>&1" -Credential $cred -LoadUserProfile -WorkingDirectory $box -PassThru
if (-not $p.WaitForExit(120000)) { "    still waiting at Windows' permission (nobody is here to answer)"; & taskkill.exe /F /T /PID $p.Id 2>&1 | Out-Null }
Remove-Item "$box\t"; Get-Content "$box\out.txt" | ForEach-Object { "    $_" }
"    this computer's permission window (EnableLUA): $((Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System').EnableLUA)"
$joSetup = "C:\Users\$jo\AppData\Local\Northstar\Setup"
Check 'the line works in its normal window, and the files are in its own folder' (Test-Path "$joSetup\Install.cmd")
Check 'it installed nothing by itself' (-not (Test-Path 'C:\Northstar') -and -not (Get-ScheduledTask 'Northstar*' -ErrorAction SilentlyContinue))
# Nobody can sign in to this computer, so the task that starts Northstar at sign-in can't run. This stands in for it: it
# runs the same command as that account, from when the port is reserved for it, and again whenever it was stopped.
[IO.File]::WriteAllText("$box\signed-in.ps1", "while (Test-Path '$box\in') { if ((netsh http show urlacl 'url=http://+:1240/' | Out-String) -match '$jo') { powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -File D:\Jo\Northstar\Engine\gateway.ps1 }; Start-Sleep 1 }")
Set-Content "$box\in" 'x'; $in = Start-Process powershell.exe "-NoProfile -ExecutionPolicy Bypass -File $box\signed-in.ps1" -Credential $cred -LoadUserProfile -WorkingDirectory $box -PassThru
# What Windows starts once the password is typed: the same file, as the administrator, with -For.
Go "`"$joSetup\Install.cmd`" -For $sid -Yes -Skip engines,audio,clip -Folder D:\Jo\Northstar" 1200   # with Code: its wall is set up for the owner
$g = Get-ScheduledTask 'Northstar Gateway' -ErrorAction SilentlyContinue
# The gateway answers only the account it belongs to, so that account asks.
[IO.File]::WriteAllText("$box\ask.ps1", "Invoke-RestMethod http://127.0.0.1:1240/gw/health -TimeoutSec 60 | ConvertTo-Json -Depth 5 | Set-Content $box\health.json")
$null = (Start-Process powershell.exe "-NoProfile -ExecutionPolicy Bypass -File $box\ask.ps1" -Credential $cred -LoadUserProfile -WorkingDirectory $box -PassThru).WaitForExit(90000)
$a = Get-Content -Raw "$box\health.json" -ErrorAction SilentlyContinue | ConvertFrom-Json
if (-not $a) { 'its log:'; Get-Content 'D:\Jo\Northstar\Engine\logs\gateway.log' -Tail 20 }
$alien = try { $null = Invoke-WebRequest -UseBasicParsing 'http://127.0.0.1:1240/gw/status' -TimeoutSec 20; 200 } catch { [int]$_.Exception.Response.StatusCode }
"    its task: $($g.Principal.UserId), $($g.Principal.LogonType), $($g.Principal.RunLevel), $($g.Triggers | ForEach-Object { $_.CimClass.CimClassName })"
Remove-Item "$box\in"
Check 'the plan names both accounts' ($out -match "for\s+\S*\\$jo, who is signed in here \($env:USERNAME only gives permission\)\. Northstar starts when they sign in")
Check 'Northstar runs as the account that asked, not as the administrator' ("$($g.Principal.UserId)" -match "$jo`$" -and "$($g.Triggers[0].CimClass.CimClassName)" -match 'Logon' -and $a -and (Invoke-CimMethod (Get-CimInstance Win32_Process -Filter "ProcessId=$($a.pid)") -MethodName GetOwnerSid).Sid -eq $sid)
Check 'it answers that account, and not the administrator' ($a -and $alien -eq 403)
Check 'and without administrator rights' ($a.admin -eq $false -and $out -match 'ok\s+rights')
Check 'Code is set up for it, and its wall held' ($out -match 'ok\s+code' -and $out -match 'RESULT PASS' -and $out -notmatch "the gateway isn't running")
Check 'the shortcuts are on that account''s Desktop and Start menu, none on the administrator''s' ((Test-Path "C:\Users\$jo\Desktop\Northstar.lnk") -and (Test-Path "C:\Users\$jo\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Northstar.lnk") -and -not (Test-Path "$([Environment]::GetFolderPath('Desktop'))\Northstar.lnk"))
Go "`"$joSetup\Uninstall.cmd`" -For $sid -Yes"
Check 'removing it clears that account''s shortcuts and downloaded files' ($out -match 'Northstar is removed' -and -not (Test-Path $joSetup) -and -not (Test-Path 'D:\Jo\Northstar\Engine') -and -not (Test-Path "C:\Users\$jo\Desktop\Northstar.lnk"))

if ($fails) { "$fails failed"; exit 1 }
'all ok'
