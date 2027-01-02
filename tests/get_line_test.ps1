# The install line for real: downloads Northstar with the line in the README, installs it, changes its version and back,
# and removes it, for this account and for one without administrator rights. It changes the computer and stands in for the
# NVIDIA driver, so it runs only on GitHub (job "Install line" in .github\workflows\tests.yml), never in run.ps1.
#   powershell -File tests\get_line_test.ps1 -Commit <the full commit to test, pushed>
# Voice, music, Clip and pictures are left out (gigabytes, and pictures need a graphics card's driver). The install itself may
# fetch no engine at all; then Chat's and Code are ticked and installed for real while the test uses the page. What GitHub can't show: a person's own Windows with its permission
# window, SmartScreen or Smart App Control, and a real restart (the test stops everything and starts what Windows would).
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
Check 'it says which version, that the files match GitHub''s list, and gives no instructions' ($out -match 'Northstar \S+ \([0-9a-f]{7}\), from github\.com/' -and $out -match 'All \d+ files match' -and $out -notmatch '(?i)click yes|you are done|press next')
Check 'the installer starts, and stops without an NVIDIA card' ($out -match 'Nothing changed:' -and $out -match 'No NVIDIA driver found')
Check 'nothing is installed: no folder, no task' (-not (Test-Path 'C:\Northstar') -and -not (Get-ScheduledTask 'Northstar*' -ErrorAction SilentlyContinue))
$n = @(Get-ChildItem $setup -Recurse -File -Force).Count
Check "none of the $n files is marked as downloaded from the internet" ($n -gt 100 -and -not (Marked $setup).Count)
Set-Content "$env:TEMP\marked.cmd" 'x'; Set-Content "$env:TEMP\marked.cmd" -Stream Zone.Identifier "[ZoneTransfer]`r`nZoneId=3"
New-Item -ItemType Directory "$env:TEMP\marks" | Out-Null; Move-Item "$env:TEMP\marked.cmd" "$env:TEMP\marks\"
Check '(this test sees such a mark when there is one)' ((Marked "$env:TEMP\marks").Count -eq 1)
Check 'only its own folder is left' (@(Get-ChildItem (Split-Path $setup)).Count -eq 1)

"== PowerShell 7, options, a user folder with a space and an apostrophe"
$real = $env:LOCALAPPDATA; $env:LOCALAPPDATA = "$env:RUNNER_TEMP\Jo O'Brien\Local"; New-Item -ItemType Directory -Force $env:LOCALAPPDATA | Out-Null
Paste "$more -Version $Commit -Plan -With clip,code -Folder D:\Elsewhere" 'pwsh'
Check 'the plan has the options, and nothing changed' ($out -match 'Nothing changed \(plan only\)' -and $out -match 'clip\s+installed while' -and $out -match 'code\s+installed while' -and $out -match 'music\s+waits for a tick' -and $out -match 'D:\\Elsewhere\\Engine')
Check 'the files are in that folder' (Test-Path -LiteralPath "$env:LOCALAPPDATA\Northstar\Setup\Install.cmd")
$env:LOCALAPPDATA = $real

"== a download that isn't what GitHub lists, and a version that isn't there"
$was = Hashes "$setup\Install.cmd"
$bad = @'
function Tamper($OutFile) {
    Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
    $z = [IO.Compression.ZipFile]::Open($OutFile, 'Update'); $e = $z.Entries | Where-Object FullName -like '*/WHERE' | Select-Object -First 1
    if ('WHERE' -eq 'extra.txt') { $e = $z.CreateEntry(($z.Entries[0].FullName -replace '/.*', '') + '/extra.txt') }
    $s = $e.Open(); [void]$s.Seek(0, 'End'); $s.WriteByte(35); $s.Dispose(); $z.Dispose() }
'@
# The same line, with this done to the download between its arrival and the check.
$spoilt = $more.Replace('/get.ps1))', '/get.ps1).Replace(''Add-Type -AssemblyName System.IO.Compression.FileSystem'', ''Tamper "$new\northstar.zip"; Add-Type -AssemblyName System.IO.Compression.FileSystem''))')
# The same with GitHub's API refusing every question, as it does after 60 an hour from one internet address: the files are
# checked all the same. And without files.sha256, as for a version from before there was one.
$srv = Start-Process powershell.exe '-NoProfile -Command "$s = New-Object Net.Sockets.TcpListener ([Net.IPAddress]::Loopback), 8123; $s.Start(); while ($true) { $c = $s.AcceptTcpClient(); $t = $c.GetStream(); $b = New-Object byte[] 4096; [void]$t.Read($b, 0, 4096); $o = [Text.Encoding]::ASCII.GetBytes(\"HTTP/1.1 403 Forbidden`r`nContent-Length: 2`r`nConnection: close`r`n`r`n{}\"); $t.Write($o, 0, $o.Length); $c.Close() }"' -WindowStyle Hidden -PassThru; Start-Sleep 3
function With([string]$line, [string]$a, [string]$b) { $line.Replace('/get.ps1).', "/get.ps1).Replace('$a', '$b').").Replace('/get.ps1))', "/get.ps1).Replace('$a', '$b'))") }
$refused = With $more 'https://api.github.com/' 'http://127.0.0.1:8123/'; $spoiltRefused = With $spoilt 'https://api.github.com/' 'http://127.0.0.1:8123/'; $unlisted = With $more '/files.sha256' '/there-is-none'
foreach ($f in 'scripts/install.ps1', 'Install.cmd', 'extra.txt', 'files.sha256') {
    foreach ($l in $spoilt, $spoiltRefused) {
        Paste "$l -Version $Commit -Plan" 'powershell' $bad.Replace('WHERE', $f)
        Check "a changed or added file is refused: $f$(if ($l -eq $spoiltRefused) { ', also when GitHub answers no questions' })" ($out -match "not what GitHub lists for this version \($([regex]::Escape($f))\)" -and $out -notmatch 'Northstar install: plan')
    }
}
Paste "$refused -Version $Commit -Plan"
Check 'GitHub answers no questions: every file is checked, and the line goes on' ($out -match "Northstar $Commit \($($Commit.Substring(0, 7))\)" -and $out -match 'All \d+ files match GitHub''s list' -and $out -match 'Northstar install: plan')
Paste "$refused -Plan"
Check 'and it finds the newest version' ($out -match 'Northstar (main|v[\d.]+) \([0-9a-f]{7}\), from github\.com/')
Paste "$unlisted -Version $Commit -Plan"
Check 'a version without a list of its own is checked against GitHub''s' ($out -match 'All \d+ files match GitHub''s list' -and $out -match 'Northstar install: plan')
Paste "$(With $unlisted 'https://api.github.com/' 'http://127.0.0.1:8123/') -Version $Commit -Plan"
Check 'and with no list at all nothing is installed' ($out -match 'Nothing was installed or changed\. GitHub is too busy to list this version''s files, so they can''t be checked' -and $out -notmatch 'Northstar install: plan')

# An antivirus that refuses a file, and one that takes it away again. Its name is said, and the files from before stay.
function Only { @(Get-ChildItem (Split-Path $setup)).Count -eq 1 -and (Hashes "$setup\Install.cmd") -eq $was }
Paste "$spoilt -Version $Commit -Plan" 'powershell' "function Tamper(`$z) { `$d = (Split-Path `$z) + '\files\Northstar-Studio-$Commit\desktop'; [void](New-Item -ItemType Directory `$d); icacls.exe `$d /deny '*S-1-1-0:(WD)' | Out-Null }"
Check 'a file that is refused on this PC: its name, and that nothing changed' ($out -match "Nothing was installed or changed\. This PC blocked one of Northstar's files: desktop/[^\s:]+\. Most likely that was your antivirus" -and $out -notmatch 'Access to the path|Northstar install: plan' -and (Only))
$taken = With $more '$got = @(' 'Remove-Item "$new\files\*\desktop\gateway.ps1"; $got = @('
Paste "$taken -Version $Commit -Plan"
Check 'a file that is taken away again: the same' ($out -match "Nothing was installed or changed\. One of Northstar's files is gone right after it arrived: desktop/gateway\.ps1\. Most likely that was your antivirus" -and $out -notmatch 'Northstar install: plan' -and (Only))
# What was blocked last time can't be deleted yet.
[void](New-Item -ItemType Directory "$setup-new"); $hold = [IO.File]::Open("$setup-new\held", 'Create', 'ReadWrite', 'None')
Paste "$more -Version $Commit -Plan"
Check 'a folder left from a blocked try doesn''t stop the next one' ($out -match 'Northstar install: plan' -and $out -notmatch 'Nothing was installed'); $hold.Dispose(); Remove-Item "$setup-new" -Recurse -Force
# Only what a PC runs. (A test that came with it was taken for a virus once, and the install stopped.)
$top = @(Get-ChildItem $setup -Force | ForEach-Object Name) + @(Get-ChildItem "$setup\scripts" -Force | ForEach-Object { "scripts/$($_.Name)" })
Check 'no tests, guides or tools for working on Northstar come with it' (-not (Compare-Object $top @('desktop', 'files.sha256', 'Install.cmd', 'LICENSE', 'northstar-icon.ico', 'scripts', 'THIRD-PARTY-NOTICES.md', 'Uninstall.cmd', 'scripts/install.ps1', 'scripts/start-install.ps1'))); "    $($top -join ', ')"
foreach ($l in $more, $refused) { Paste "$l -Version v99.0.0"; Check 'an unknown version is refused in plain words' ($out -match 'Nothing was installed or changed\. There is no version "v99\.0\.0"' -and $out -notmatch 'Northstar install: plan') }
Stop-Process -Id $srv.Id -Force
Check 'the files from before are still there' ((Hashes "$setup\Install.cmd") -eq $was -and @(Get-ChildItem (Split-Path $setup)).Count -eq 1)

"== install, use it, go to another version (main) and back with the line"
Copy-Item "$env:SystemRoot\System32\where.exe" "$env:SystemRoot\System32\nvidia-smi.exe"   # stands in for the driver's program
$few = '-Yes -With none'; $ns = 'D:\Somewhere\Northstar'; $eng = "$ns\Engine"
Paste "$more -Version $Commit $few -Folder $ns"
Check 'Northstar is in the folder that was asked for, and answers' ((Test-Path "$eng\gateway.ps1") -and (Alive) -and $Commit.StartsWith((Version $eng)))
$files = "$ns\Studio\picture.png", "$ns\Chats\chat.json", "$ns\Code\demo\a.txt", "$eng\models\m.gguf", "$eng\secrets\s.txt", "$eng\config\chat-model.json"
foreach ($f in $files) { New-Item -ItemType Directory -Force (Split-Path $f) | Out-Null; [IO.File]::WriteAllText($f, "{ `"mine`": `"$(Split-Path $f -Leaf)`" }") }
$h = Hashes $files
# Another version: main, or the commit before when this one is main. (One from before Dec 31's -With has -Skip.)
$gh = @{ Authorization = "Bearer $env:GH_TOKEN" }; $api = 'https://api.github.com/repos/TheNeuroDev/Northstar-Studio'
$other = [string]@(Invoke-RestMethod "$api/commits?sha=main&per_page=1" -Headers $gh)[0].sha
$other = if ($other -eq $Commit) { [string]@((Invoke-RestMethod "$api/commits/$Commit" -Headers $gh).parents)[0].sha } else { 'main' }
$there = (Invoke-WebRequest -UseBasicParsing "https://raw.githubusercontent.com/TheNeuroDev/Northstar-Studio/$other/scripts/install.ps1").Content
Paste "$more -Version $other $(if ($there -match '\[string\[\]\]\$With') { $few } else { '-Yes -Skip engines,audio,clip,code' }) -Folder $ns"
Check 'another version goes over it, and your settings, chats, creations, models and passwords are the same files' (-not $Commit.StartsWith((Version $eng)) -and (Alive) -and (Hashes $files) -eq $h)
Paste "$more -Version $Commit $few"   # no -Folder
Check 'the line finds that folder by itself, and makes no second Northstar' ($Commit.StartsWith((Version $eng)) -and -not (Test-Path 'C:\Northstar'))
Check 'it answers, says it is the new version, and your files are still the same' ("$((Invoke-WebRequest -UseBasicParsing 'http://127.0.0.1:1240/gw/ui.js').Content)" -match (Version $eng) -and (Hashes $files) -eq $h)

"== remove it with the Uninstall.cmd the line put there"
Go "`"$setup\Uninstall.cmd`" -Yes"
Check 'it says what it is doing where it takes long' ($out -match 'it is done when it says so here' -and $out -match 'deleting \S+Engine\.\.\.')
Check 'Northstar, its task and the downloaded files are gone' ($out -match 'Northstar is removed' -and -not (Test-Path $eng) -and -not (Test-Path (Split-Path $setup)) -and -not (Get-ScheduledTask 'Northstar*' -ErrorAction SilentlyContinue))
Check 'your files are still there' ((Test-Path $files[0]) -and (Test-Path $files[1]) -and (Test-Path $files[2]) -and (Test-Path "$ns\models-kept\m.gguf"))

"== 'No' in Windows' permission window"
# The files of a normal window: here every window has administrator rights already, so these are told that theirs hasn't.
$no = "$env:RUNNER_TEMP\no"; New-Item -ItemType Directory $no | Out-Null; Copy-Item "$repo\*" $no -Recurse
$start = [IO.File]::ReadAllText("$repo\scripts\start-install.ps1") -replace '(?m)^\$admin = .*$', '$admin = $false'
[IO.File]::WriteAllText("$no\scripts\start-install.ps1", $start.Replace('try { $p = Start-Process @how }', "try { throw 'The operation was canceled by the user.' }"))
Go "`"$no\Install.cmd`""
Check 'it ends with a plain sentence, no red error, and nothing runs' ($code -eq 1 -and $out -match 'Windows gave no permission .* so nothing was installed\.' -and $out -notmatch 'canceled|At line|plan'); "    (exit $code)"

"== a normal window: the half with administrator rights has no window, this one shows what it says and opens the page"
[IO.File]::WriteAllText("$no\scripts\start-install.ps1", $start); $ask = 'D:\Ask\Northstar'
$w = [Diagnostics.Stopwatch]::StartNew(); Go "`"$no\Install.cmd`" -With none -Folder $ask"
"    MEASURED: normal window, from 'Yes' to closed: $([int]$w.Elapsed.TotalSeconds) s"
Check 'it says that Northstar is ready, and ends without a question' ($code -eq 0 -and $out -match 'Northstar is ready after \d+ s' -and $out -notmatch 'Press any key')
Check 'the page is opened by the account that asked' (@(1..20 | Where-Object { Start-Sleep -Milliseconds 500; Get-CimInstance Win32_Process | Where-Object { $_.Name -notin 'powershell.exe', 'pwsh.exe', 'cmd.exe' -and $_.CommandLine -like '*127.0.0.1:1240*' } } | Select-Object -First 1).Count -eq 1)
Check 'Northstar answers' ([bool](Alive))
Remove-Item "$ask\Engine\VERSION"   # so the next run has something to put back
$p = Start-Process cmd.exe "/c `"$no\Install.cmd`" -Yes -With none -Folder $ask" -PassThru
for ($i = 0; $i -lt 100 -and -not ($half = @(Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -like '*\scripts\install.ps1*-Say*' })); $i++) { Start-Sleep -Milliseconds 100 }
Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -like '*start-install.ps1*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }; Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
for ($i = 0; $i -lt 120 -and (Get-Process -Id $half[0].ProcessId -ErrorAction SilentlyContinue); $i++) { Start-Sleep -Milliseconds 500 }
Check 'closing that window early does not stop it: Northstar is installed and answers' ($half.Count -eq 1 -and (Test-Path "$ask\Engine\VERSION") -and (Alive))
Go "`"$no\Uninstall.cmd`" -Yes"
Remove-Item 'D:\Ask' -Recurse -Force -ErrorAction SilentlyContinue

"== the page first: nothing is downloaded for any feature until it is ticked there; then Chat's engine and Code are"
$ns = 'D:\First\Northstar'; $eng = "$ns\Engine"; $url = 'http://127.0.0.1:1240'
function St($k) { try { [IO.File]::ReadAllText("$eng\install\$k.json") | ConvertFrom-Json } catch { $null } }
function Ask($path, $body) {   # as the page does. @{ code; said }
    try { $r = Invoke-WebRequest -UseBasicParsing "$url$path" -Method Post -Body ($body | ConvertTo-Json) -ContentType 'application/json' -Headers @{ Origin = $url } -TimeoutSec 30; return @{ code = [int]$r.StatusCode; said = $r.Content } }
    catch { $e = $_; $x = $e.Exception.Response; if (-not $x) { return @{ code = 0; said = "$e" } }; return @{ code = [int]$x.StatusCode; said = "$($e.ErrorDetails.Message)" } }
}
function Wait-For([scriptblock]$what, [int]$secs) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.Elapsed.TotalSeconds -lt $secs) { if (& $what) { return $true }; Start-Sleep -Milliseconds 250 }; return $false }
# Every name this computer looks up from here on, whoever asks: the engines come from places nothing else here needs.
$seen = "$env:RUNNER_TEMP\names.txt"; Clear-DnsClientCache
$watch = Start-Process powershell.exe "-NoProfile -Command `"while (`$true) { Get-DnsClientCache | ForEach-Object { `$_.Entry } | Add-Content '$seen'; Start-Sleep -Milliseconds 700 }`"" -WindowStyle Hidden -PassThru
$from = 'release-assets\.|objects\.githubusercontent|pypi\.org|pythonhosted|pytorch\.org|huggingface|hf\.co|astral\.sh|gyan\.dev|nvidia\.com|npmjs|opencode'
function Sources { @(Get-Content $seen -ErrorAction SilentlyContinue | Where-Object { $_ -match $from } | Sort-Object -Unique) }
function Got { [long](Get-NetAdapterStatistics | Measure-Object ReceivedBytes -Sum).Sum }; $got = Got
# A window like a person's: it stays open (-NoExit) unless the line closes it. Its own clock, from Enter.
$env:PASTE = "$auth`n$more -Version $Commit -Yes -Folder $ns"
$t = [Diagnostics.Stopwatch]::StartNew()
$win = Start-Process powershell.exe '-NoProfile -NoExit -ExecutionPolicy Restricted -Command "iex $env:PASTE"' -PassThru
$page = Wait-For { try { $null = Invoke-RestMethod "$url/gw/status" -TimeoutSec 5; $true } catch { $false } } 120; $tPage = $t.Elapsed.TotalSeconds
$shut = $win.WaitForExit(120000); $tShut = $t.Elapsed.TotalSeconds
"    MEASURED: from Enter to the page answering: $([Math]::Round($tPage, 1)) s; to the terminal closed: $([Math]::Round($tShut, 1)) s"
Check 'the page answers, and the terminal closes by itself' ($page -and $shut)
if (-not $page) {   # why: what the installer and the gateway wrote
    Get-ChildItem $env:TEMP -Filter 'northstar-install-*.log' | Sort-Object LastWriteTime | Select-Object -Last 1 | ForEach-Object { Get-Content $_.FullName -Tail 60 }
    Get-Content "$eng\logs\gateway.log" -Tail 30 -ErrorAction SilentlyContinue; Get-ChildItem "$eng\install" -ErrorAction SilentlyContinue | ForEach-Object { Get-Content $_.FullName -Tail 3 -ErrorAction SilentlyContinue }; exit 1
}
$ui = (New-Object Net.WebClient).DownloadString("$url/gw/ui.js")
Check 'the page opens with setup: a clean install has never been set up' ($ui -match '"setup":\s*true' -and (Invoke-RestMethod "$url/gw/setup").first -eq $true); "    $($ui.Substring(0, [Math]::Min(300, $ui.Length)))"
# Half a minute on the page, as someone does who reads the list of features and has not pressed Next yet.
for ($i = 0; $i -lt 15; $i++) { $s1 = Invoke-RestMethod "$url/gw/status"; $null = Invoke-RestMethod "$url/gw/setup"; Start-Sleep 2 }
"    MEASURED: received by the whole computer from Enter until now: $([Math]::Round(((Got) - $got) / 1MB)) MB (Northstar's own files are 1 MB; the browser fetches its own things too)"
"    looked up: $(@(Get-Content $seen | Sort-Object -Unique) -join ', ')"
Check 'nothing is downloaded for any feature: no engine''s source was looked up, nothing waits, no engine folder is there' (-not (Sources).Count -and @(Get-Content $seen).Count -and $null -eq $s1.install -and -not @(Get-ChildItem "$eng\install" -File -Recurse -ErrorAction SilentlyContinue).Count -and -not @('llama.cpp', 'sd', 'audio\voice\.venv', 'audio\ace-step', 'clip', 'cad', 'tools\opencode', 'tools\uv-cache' | Where-Object { Test-Path "$eng\$_" }).Count); "    $((Sources) -join ', ')"
Check 'and it didn''t come another way: far less was received than the smallest engine' (((Got) - $got) -lt 300MB)
$set = Invoke-RestMethod "$url/gw/setup"
Check 'every part says what it would download, and has nothing here yet' (-not @($set.checks | Where-Object { $_.ok -or $_.get -lt 1e8 }).Count); "    $(@($set.checks | ForEach-Object { "$($_.key) $([Math]::Round($_.get / 1e9, 2)) GB" }) -join ', ')"
$a = Ask '/gw/use' @{ engine = 'llm' }; Check 'Chat says that it isn''t added yet' ($a.code -eq 503 -and $a.said -match 'added yet'); "    $($a.said)"
# The internet goes away in the middle of the download, for curl.exe alone (this test needs it). These computers fetch the
# whole file in a second or two, so it is cut as soon as the file on the disk grows.
$null = New-NetFirewallRule -DisplayName 'ns-cut' -Direction Outbound -Program "$env:SystemRoot\System32\curl.exe" -Action Block -Enabled False
function Grown { foreach ($f in [IO.Directory]::GetFiles("$eng\install\download")) { try { $o = [IO.File]::Open($f, 'Open', 'Read', 'ReadWrite, Delete'); try { if ($o.Length -gt 2MB) { return $true } } finally { $o.Dispose() } } catch {} }; return $false }
# Next, with Chat ticked. GitHub's API can't be asked, so the known version is taken: this is the one that gets tried here.
$hosts = "$env:SystemRoot\System32\drivers\etc\hosts"; $hostsWas = [IO.File]::ReadAllText($hosts); [IO.File]::WriteAllText($hosts, "$hostsWas`r`n127.0.0.1 api.github.com`r`n"); Clear-DnsClientCache
$a = Ask '/gw/install' @{ key = 'llm'; do = 'add' }; $u = Ask '/gw/use' @{ engine = 'llm' }
$mid = $false; $w = [Diagnostics.Stopwatch]::StartNew(); while (-not $mid -and $w.Elapsed.TotalSeconds -lt 120) { if (Test-Path "$eng\install\download") { $mid = Grown }; if (-not $mid) { Start-Sleep -Milliseconds 20 } }
Set-NetFirewallRule -DisplayName 'ns-cut' -Enabled True; $x = St 'llm'; "    cut at: $($x | ConvertTo-Json -Compress)"
$cut = Wait-For { (St 'llm').state -ne 'running' } 600; $x = St 'llm'; "    then: $($x | ConvertTo-Json -Compress)"
Check 'using Chat before its engine is there waits instead of failing' ($u.code -eq 409 -and $u.said -match '"installing"' -and $u.said -match '"part":"llm"'); "    $($u.said)"
# The watcher above looks every 700 ms, and a look takes time on a busy computer: without this wait the check could ask
# before the download's source was in its list, and failed although everything was right (three times in 170 runs).
$null = Wait-For { (Sources).Count } 15
Check 'Next brings what was ticked and nothing else (and this test sees where it comes from)' ($a.code -eq 200 -and (Sources).Count -and @(Get-ChildItem "$eng\install\*.json").Count -eq 1); "    $((Sources) -join ', ')"
Stop-Process -Id $watch.Id -Force
$part = @(Get-ChildItem "$eng\install\download" -File -ErrorAction SilentlyContinue | Sort-Object Length -Descending)[0]
Check 'a download that is cut off ends as failed, in plain words, and keeps what it has' ($mid -and $cut -and $x.state -eq 'failed' -and $x.error -match 'cut off|could not be reached' -and $part.Length -gt 1MB)
$null = Wait-For { $script:b = @((Invoke-RestMethod "$url/gw/status").install.parts | Where-Object { $_.key -eq 'llm' })[0]; $b.state -eq 'failed' } 15   # it looks every 1.5 s
Check 'the page says so, with a way to try again' ($b.state -eq 'failed' -and $b.again -eq 'page' -and $b.error)
$had = $part.Length; $file = $part.FullName
Set-NetFirewallRule -DisplayName 'ns-cut' -Enabled False
$a = Ask '/gw/install' @{ key = 'llm'; do = 'add' }; $on = Wait-For { (St 'llm').state -eq 'running' } 60
Check 'Try again starts it again' ($a.code -eq 200 -and $on)
# The computer is switched off in the middle: everything of Northstar ends at once. Then Windows starts its tasks.
# (Code was ticked by then: the gateway installs it, with the administrator rights Windows gives it here.)
$a = Ask '/gw/install' @{ key = 'code'; do = 'add' }; Check 'a tick on the page installs Code too' ($a.code -eq 200 -and (Wait-For { (St 'code').state -eq 'running' } 60)); "    $($a.said)"
$null = Wait-For { (St 'code').state -eq 'running' -and (St 'code').text -match 'agent' } 240
"    off at: Chat $((St 'llm') | ConvertTo-Json -Compress), Code $((St 'code') | ConvertTo-Json -Compress)"
Stop-ScheduledTask 'Northstar Gateway' -ErrorAction SilentlyContinue
Get-CimInstance Win32_Process | Where-Object { $_.ProcessId -ne $PID -and $_.CommandLine -like "*$eng*" } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
Start-Sleep 2
Check 'nothing runs, and Code was not done' (-not (Alive) -and (St 'code').state -eq 'running')
Start-ScheduledTask 'Northstar Gateway'
$null = Wait-For { [bool](Alive) } 60; $g1 = (Alive).pid
$all = Wait-For { (St 'llm').state -in 'ok', 'failed' -and (St 'code').state -in 'ok', 'failed' } 1200
"    Chat $((St 'llm') | ConvertTo-Json -Compress), Code $((St 'code') | ConvertTo-Json -Compress)"
Check 'after a restart both go on by themselves, to the end' ($all -and (St 'llm').state -eq 'ok' -and (St 'code').state -eq 'ok')
if ((St 'code').state -ne 'ok') { Get-Content "$eng\logs\install-code.log" -Tail 60 }
if ((St 'llm').state -ne 'ok') { Get-Content "$eng\logs\install-parts.log" -Tail 40 }
[IO.File]::WriteAllText($hosts, $hostsWas); Clear-DnsClientCache
Check 'GitHub didn''t say which is the newest: it was told, and the version in the list was taken' ((Get-Content -Raw "$eng\logs\install-parts.log") -match 'llama\.cpp: no answer from GitHub .*The known version is used: b\d+')
Check 'Chat''s engine is there and complete' ((Test-Path "$eng\llama.cpp\llama-server.exe") -and (Test-Path "$eng\llama.cpp\cublas64*.dll") -and -not @(Get-ChildItem "$eng\install\download" -File -ErrorAction SilentlyContinue).Count); Get-ChildItem "$eng\install\download" -File -ErrorAction SilentlyContinue | ForEach-Object { "    left: $($_.Name) $($_.Length)" }
Check 'Code''s wall held' ((Get-Content -Raw "$eng\logs\install-code.log") -match 'RESULT PASS')
Check 'the gateway was not restarted by any of it' ($g1 -and (Alive).pid -eq $g1)
Check 'nothing is left to show, and nothing else was downloaded' ((Wait-For { $null -eq (Invoke-RestMethod "$url/gw/status").install } 20) -and @(Get-ChildItem "$eng\install\*.json").Count -eq 2 -and -not (Test-Path "$eng\sd\sd-server.exe"))
Check 'no task with administrator rights is left behind' (-not (Get-ScheduledTask 'Northstar Setup' -ErrorAction SilentlyContinue))
$a = Ask '/gw/use' @{ engine = 'llm' }; Check 'Chat no longer waits for its engine' ($a.said -notmatch 'installing'); "    $($a.code)"
$st = Invoke-RestMethod "$url/gw/status"; Check 'Code counts as installed' ($st.installed.code -eq $true -and -not $st.code_wall)

"== update it with the line"
$h = Hashes "$eng\llama.cpp\llama-server.exe"; $was = (Get-Item "$eng\llama.cpp\llama-server.exe").LastWriteTimeUtc
$env:PASTE = "$auth`n$more -Version $Commit -Yes"; $t.Restart()
$win = Start-Process powershell.exe '-NoProfile -NoExit -ExecutionPolicy Restricted -Command "iex $env:PASTE"' -PassThru; $shut = $win.WaitForExit(180000)
"    MEASURED: update, from Enter to the terminal closed: $([Math]::Round($t.Elapsed.TotalSeconds, 1)) s"
Check 'the terminal closes, and the page answers' ($shut -and (Alive))
Check 'Chat''s engine is kept, nothing is added, and only Code is checked again' ((St 'llm').state -eq 'ok' -and (Get-Item "$eng\llama.cpp\llama-server.exe").LastWriteTimeUtc -eq $was -and @(Get-ChildItem "$eng\install\*.json").Count -eq 2 -and (St 'code').state -in 'waiting', 'running')
$null = Wait-For { (St 'code').state -in 'ok', 'failed' } 900; Check 'and its wall holds again' ((St 'code').state -eq 'ok'); "    after $([int]$t.Elapsed.TotalSeconds) s"

"== remove it while a part is being installed"
$null = Ask '/gw/install' @{ key = 'cad'; do = 'add' }; $small = Wait-For { (St 'cad').state -in 'ok', 'failed' } 300
Check 'a small part goes in with a tick, and leaves no second copy of its download' ($small -and (St 'cad').state -eq 'ok' -and -not (Test-Path "$eng\tools\uv-cache")); "    $((St 'cad') | ConvertTo-Json -Compress)"
$null = Ask '/gw/install' @{ key = 'clip'; do = 'add' }; $busy = Wait-For { (St 'clip').state -eq 'running' -and (St 'clip').text -match 'autoclip|Python|uv|FFmpeg' } 60; "    $((St 'clip') | ConvertTo-Json -Compress)"
Go "`"$setup\Uninstall.cmd`" -Yes" 600
Check 'Northstar and its tasks are gone, also when it was busy' ($busy -and $out -match 'Northstar is removed' -and -not (Test-Path $eng) -and -not (Get-ScheduledTask 'Northstar*' -ErrorAction SilentlyContinue))
Remove-NetFirewallRule -DisplayName 'ns-cut'; Remove-Item 'D:\First' -Recurse -Force -ErrorAction SilentlyContinue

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
Go "powershell -NoProfile -ExecutionPolicy Bypass -File `"$joSetup\scripts\install.ps1`" -For $sid -Say `"$box\say.txt`" -Yes -With code -Folder D:\Jo\Northstar"   # with Code: its wall is set up for the owner
$eng = 'D:\Jo\Northstar\Engine'
Check 'its window hears that it is ready' ($code -eq 0 -and (Get-Content -Raw "$box\say.txt") -match 'Northstar is ready after \d+ s[\s\S]*end 0')
$null = Wait-For { (St 'code').state -in 'ok', 'failed' } 900; "    Code $((St 'code') | ConvertTo-Json -Compress)"
$codeLog = [string](Get-Content -Raw "$eng\logs\install-code.log")
$g = Get-ScheduledTask 'Northstar Gateway' -ErrorAction SilentlyContinue
# The gateway answers only the account it belongs to, so that account asks.
[IO.File]::WriteAllText("$box\ask.ps1", "Invoke-RestMethod http://127.0.0.1:1240/gw/health -TimeoutSec 60 | ConvertTo-Json -Depth 5 | Set-Content $box\health.json; (Test-Path `"C:\Users\$jo\Desktop\Northstar.lnk`") | Set-Content $box\before.txt; Invoke-RestMethod http://127.0.0.1:1240/gw/shortcuts -Method Post -ContentType application/json -Headers @{ Origin = 'http://127.0.0.1:1240' } -Body '{`"desktop`":true,`"start`":true}' -TimeoutSec 60 | ConvertTo-Json | Set-Content $box\icons.json")
$null = (Start-Process powershell.exe "-NoProfile -ExecutionPolicy Bypass -File $box\ask.ps1" -Credential $cred -LoadUserProfile -WorkingDirectory $box -PassThru).WaitForExit(90000)
$b4 = (Get-Content -Raw "$box\before.txt" -ErrorAction SilentlyContinue) -match 'True'; "    icons: $(Get-Content -Raw "$box\icons.json" -ErrorAction SilentlyContinue)"
$a = Get-Content -Raw "$box\health.json" -ErrorAction SilentlyContinue | ConvertFrom-Json
if (-not $a) { 'its log:'; Get-Content 'D:\Jo\Northstar\Engine\logs\gateway.log' -Tail 20 }
$alien = try { $null = Invoke-WebRequest -UseBasicParsing 'http://127.0.0.1:1240/gw/status' -TimeoutSec 20; 200 } catch { [int]$_.Exception.Response.StatusCode }
"    its task: $($g.Principal.UserId), $($g.Principal.LogonType), $($g.Principal.RunLevel), $($g.Triggers | ForEach-Object { $_.CimClass.CimClassName })"
Remove-Item "$box\in"
Check 'the plan names both accounts' ($out -match "for\s+\S*\\$jo, who is signed in here \($env:USERNAME only gives permission\)\. Northstar starts when they sign in")
Check 'Northstar runs as the account that asked, not as the administrator' ("$($g.Principal.UserId)" -match "$jo`$" -and "$($g.Triggers[0].CimClass.CimClassName)" -match 'Logon' -and $a -and (Invoke-CimMethod (Get-CimInstance Win32_Process -Filter "ProcessId=$($a.pid)") -MethodName GetOwnerSid).Sid -eq $sid)
Check 'it answers that account, and not the administrator' ($a -and $alien -eq 403)
Check 'and without administrator rights' ($a.admin -eq $false -and $out -match 'ok gateway: \S+ without administrator rights')
Check 'Code is set up for it, and its wall held' ((St 'code').state -eq 'ok' -and $codeLog -match 'RESULT PASS' -and $codeLog -notmatch "the gateway isn't running")
Check 'no task with administrator rights is made for it' (-not (Get-ScheduledTask 'Northstar Setup' -ErrorAction SilentlyContinue))
Check 'asked for, the icons are on that account''s Desktop and Start menu, none on the administrator''s' ($b4 -eq $false -and (Test-Path "C:\Users\$jo\Desktop\Northstar.lnk") -and (Test-Path "C:\Users\$jo\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Northstar.lnk") -and -not (Test-Path "$([Environment]::GetFolderPath('Desktop'))\Northstar.lnk"))
Go "`"$joSetup\Uninstall.cmd`" -For $sid -Yes"
Check 'removing it clears that account''s shortcuts and downloaded files' ($out -match 'Northstar is removed' -and -not (Test-Path $joSetup) -and -not (Test-Path 'D:\Jo\Northstar\Engine') -and -not (Test-Path "C:\Users\$jo\Desktop\Northstar.lnk"))

if ($fails) { "$fails failed"; exit 1 }
'all ok'
