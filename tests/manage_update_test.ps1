# Northstar's own update from Manage > Updates, as on a real computer, with a made-up internet (update_site.js) and releases that a made-up
# key signs (as scripts\release-list.ps1 does it): a good one stays and keeps the version before, one whose gateway doesn't start comes back
# by itself, one that isn't what the signed list names, or that a stranger signed, changes nothing. What a release's program does is played
# by engine-room\examples\release.rs, which has to lie beside the stand-in.
# It registers the "Northstar Gateway" task and uses port 1240, so it runs only on GitHub's throwaway machine. -Exe is a debug build:
# only that one can be given another internet. Cut off at every step: engine-room\tests\updates.rs.
param([string]$Exe = $env:NORTHSTAR_TEST_DEBUG, [string]$StandIn = $env:NORTHSTAR_TEST_STANDIN)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { 'SKIP: registers the Northstar Gateway task, so it runs only on GitHub'; exit 3 }
. (Join-Path $PSScriptRoot 'stand_ins.ps1')
$script:bad = 0
function Say($ok, $what, $got = '') { if ($ok) { "  ok   $what" } else { "  FAIL $what   $got"; $script:bad++ } }
$repo = Split-Path -Parent $PSScriptRoot; $dir = 'C:\ns-update'; $root = "$dir\Engine"; $u8 = New-Object Text.UTF8Encoding $false; $b = 'http://127.0.0.1:1240'; $site = "$dir\site"
New-Item -ItemType Directory -Force $dir, $site, "$dir\Chats\.trash", "$dir\Studio\.trash" | Out-Null; Copy-Item (Join-Path $repo 'desktop') $root -Recurse; Copy-Item $Exe "$root\northstar.exe"
Get-ChildItem "$root\config" -Filter *.json | Remove-Item
Put-StandIns $root $StandIn
[IO.File]::WriteAllText("$root\config\paths.json", (@{ code = "$dir\Code"; studio = "$dir\Studio"; chats = "$dir\Chats" } | ConvertTo-Json), $u8)
[IO.File]::WriteAllText("$dir\Chats\c_made0001.json", '{"id":"c_made0001","title":"One","updated":5,"messages":[{"id":"a","role":"user","text":"hello"}]}', $u8)
# What people put into the Engine folder themselves: no update may touch it, not even beside files of the same kind.
$yours = "$root\config\agent-profile.md", "$root\config\skills\mine\SKILL.md", "$root\audio\voices\My voice.wav", "$root\tools\my own.ps1", "$root\mesh\own\northstar_mesh.py", "$root\secrets\made-up.txt", "$root\models\deep\own.gguf", "$root\web-notes.txt", "$root\web\my own.txt"
foreach ($f in $yours) { New-Item -ItemType Directory -Force (Split-Path $f) | Out-Null; [IO.File]::WriteAllText($f, "mine: $f", $u8) }
$node = Start-Process node -ArgumentList "`"$PSScriptRoot\update_site.js`"", 18791, "`"$site`"" -WindowStyle Hidden -PassThru
[Environment]::SetEnvironmentVariable('NORTHSTAR_TEST_SITE', 'http://127.0.0.1:18791', 'Machine'); [Environment]::SetEnvironmentVariable('NORTHSTAR_TEST_WELL', '90', 'Machine')
# Made here and nowhere else: the key that Northstar knows, and a stranger's.
$keys = @((New-Object Security.Cryptography.RSACryptoServiceProvider 3072), (New-Object Security.Cryptography.RSACryptoServiceProvider 3072))
[Environment]::SetEnvironmentVariable('NORTHSTAR_TEST_SIGNERS', [Convert]::ToBase64String($keys[0].ExportParameters($false).Modulus), 'Machine')   # a task gets the computer's own variables
$a = New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File $root\gateway.ps1"
Register-ScheduledTask -TaskName 'Northstar Gateway' -Action $a -Principal (New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType S4U -RunLevel Highest) | Out-Null
function Room([string[]]$x) { $ErrorActionPreference = 'Continue'; $o = (& powershell -NoProfile -ExecutionPolicy Bypass -File "$repo\scripts\engine-room.ps1" @x -Root $root 2>&1 | Out-String).Trim() -replace '\s+', ' '; Write-Host "       $($x -join ' '): $o" }
function Get-It($p) { $w = New-Object Net.WebClient; $w.Encoding = $u8; try { return $w.DownloadString("$b$p") } catch { return "error: $_" } finally { $w.Dispose() } }
function Post-It($t) { $w = New-Object Net.WebClient; $w.Encoding = $u8; $w.Headers['Origin'] = $b; $w.Headers['Content-Type'] = 'application/json'; try { return $w.UploadString("$b/api/v1/manage/updates", $t) } catch { return "error: $_" } finally { $w.Dispose() } }
function Updates { try { return (Get-It '/api/v1/manage/updates' | ConvertFrom-Json) } catch { return $null } }
function Until([scriptblock]$ok, [int]$sec = 60) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.Elapsed.TotalSeconds -lt $sec) { if (& $ok) { return $true }; Start-Sleep -Milliseconds 500 }; return $false }
function Put-File($path, $text) { New-Item -ItemType Directory -Force (Split-Path $path) | Out-Null; [IO.File]::WriteAllText($path, $text, $u8) }
# The program of a release: it "carries" the repo's desktop folder and the program under test. $change: what is different, given its folder.
function New-Program($tag, [scriptblock]$change) {
    $p = "$dir\pack\$tag"; New-Item -ItemType Directory -Force "$dir\pack" | Out-Null; Copy-Item (Join-Path $repo 'desktop') $p -Recurse; Copy-Item $Exe "$p\northstar.exe"; & $change $p
    $me = $u8.GetBytes("`n#release " + (@{ says = "$($tag.TrimStart('v')) (aaaaaaa)"; from = $p } | ConvertTo-Json -Compress))
    $f = "$dir\pack\$tag.exe"; Copy-Item (Join-Path (Split-Path $StandIn) 'release.exe') $f; $o = [IO.File]::Open($f, 'Append'); try { $o.Write($me, 0, $me.Length) } finally { $o.Dispose() }; return $f
}
# A release on the made-up GitHub. $wrong: 'program' = changed after it was signed, 'key' = signed by a stranger, 'unsigned' = no signature.
function Put-Release($tag, [scriptblock]$change, [string]$wrong = '') {
    $at = "$site\github.com\TheNeuroDev\Northstar-Studio\releases\download\$tag"; New-Item -ItemType Directory -Force $at | Out-Null
    $f = "$at\northstar-windows-x64.exe"; Move-Item (New-Program $tag $change) $f
    $list = [ordered]@{ northstar = 1; tag = $tag; commit = 'a' * 40; date = '2099-01-05T10:00:00Z'; files = @([ordered]@{ name = 'northstar-windows-x64.exe'; bytes = (Get-Item $f).Length; sha256 = (Get-FileHash $f).Hash.ToLower() }) }
    $b = $u8.GetBytes(($list | ConvertTo-Json -Depth 5).Replace("`r`n", "`n") + "`n"); [IO.File]::WriteAllBytes("$at\release.json", $b)
    $sig = $keys[[int]($wrong -eq 'key')].SignData($b, [Security.Cryptography.HashAlgorithmName]::SHA256, [Security.Cryptography.RSASignaturePadding]::Pkcs1)
    [IO.File]::WriteAllText("$at\release.json.sig", [Convert]::ToBase64String($sig), $u8)
    if ($wrong -eq 'program') { $x = [IO.File]::ReadAllBytes($f); $x[1000] = $x[1000] -bxor 1; [IO.File]::WriteAllBytes($f, $x) }
    # What GitHub says about the files is always right: it is not the one that is believed.
    $assets = @(Get-ChildItem $at | Where-Object { $wrong -ne 'unsigned' -or $_.Name -ne 'release.json.sig' } | ForEach-Object { @{ name = $_.Name; size = $_.Length; digest = "sha256:$((Get-FileHash $_.FullName).Hash.ToLower())"; browser_download_url = "https://github.com/TheNeuroDev/Northstar-Studio/releases/download/$tag/$($_.Name)" } })
    Put-File "$site\api.github.com\repos\TheNeuroDev\Northstar-Studio\releases" (ConvertTo-Json @(@{ tag_name = $tag; published_at = '2026-12-31T00:00:00Z'; assets = $assets }) -Depth 6)
}
# Presses "Check for updates" and Northstar's own Update, and waits until it is told how that ended.
function Update-Northstar {
    [void](Post-It '{"do":"check"}'); [void](Until { $u = Updates; $u -and -not $u.checking -and $u.checked })
    $n = @((Updates).history).Count; $r = Post-It '{"do":"update","key":"northstar"}'; if ($r -match '^error') { return @{ how = $r } }
    [void](Until { $u = Updates; $u -and @($u.history).Count -gt $n } 400); return @((Updates).history)[0]
}
# How far the update is, as it writes it down itself. Read so that nobody has to wait for this.
function Step { try { $s = [IO.File]::Open("$root\manage\northstar.json", 'Open', 'Read', 'ReadWrite, Delete'); try { return [string]((New-Object IO.StreamReader($s, $u8)).ReadToEnd() | ConvertFrom-Json).step } finally { $s.Dispose() } } catch { return '' } }
function Whole($name) {
    $l = @($yours | Where-Object { -not (Test-Path -LiteralPath $_) -or [IO.File]::ReadAllText($_) -ne "mine: $_" }); Say (-not $l.Count) "$name what you put into its folder is untouched" ($l -join ', ')
    Say ((Get-It '/gw/status') -match '"engine"' -and (Get-It '/') -match 'NORTHSTAR_UI' -and (Get-It '/api/v1/version') -match '"version"') "$name Northstar answers" (Get-It '/gw/status')
    Say ((Get-It '/gw/chats') -match 'c_made0001' -and (Test-Path "$root\models\chat.gguf") -and [IO.File]::ReadAllText("$root\config\paths.json") -match 'ns-update') "$name nothing of yours changed" (Get-It '/gw/chats')
    Say (-not (Test-Path "$root\manage\northstar.json") -and -not (Test-Path "$root\manage\northstar.new") -and -not (Test-Path "$root\manage\northstar.was")) "$name nothing half done is left" ((Get-ChildItem "$root\manage" -ErrorAction SilentlyContinue).Name -join ', ')
}
try {
    # As the install line leaves it: a release's program has placed the files, and its list is there.
    $said = & (New-Program 'v0.9.0' { param($d) Put-File "$d\web\old-thing.js" '1' }) install --root $root | Out-String
    Say ($LASTEXITCODE -eq 0 -and (Test-Path "$root\files.json") -and (Test-Path "$root\web\old-thing.js")) 'the version that is here has its list' $said
    $changed = "$root\tools\update-part.ps1"; Add-Content $changed "`n# changed by you"
    foreach ($s in 'new', 'data-new', 'engines-new', 'downloads-new', 'frame-new', 'manage-new') { Room $s }
    Say ((Updates).items[0].key -eq 'northstar') 'Settings > Updates answers' (Get-It '/api/v1/manage/updates')
    Say (-not (Test-Path "$site\asked.txt")) 'nothing went online by itself' (Get-Content "$site\asked.txt" -ErrorAction SilentlyContinue)

    'a good one'; Put-Release 'v9.0.0' { param($d) Add-Content "$d\gw\http.ps1" "`n# made up nine"; Put-File "$d\web\nine.js" '1' }
    $h = Update-Northstar; Say ($h.how -eq 'done' -and $h.to -eq 'v9.0.0') 'it stays' ($h | ConvertTo-Json -Compress)
    Say ([IO.File]::ReadAllText("$root\gw\http.ps1") -match 'made up nine' -and (Test-Path "$root\web\nine.js") -and [IO.File]::ReadAllText("$root\DEPLOYED.txt") -match '^version v9\.0\.0') 'and the new files are in place'
    Say (-not (Test-Path "$root\web\old-thing.js") -and [IO.File]::ReadAllText("$root\replaced\tools\update-part.ps1") -match 'changed by you' -and [IO.File]::ReadAllText($changed) -notmatch 'changed by you' -and $h.details -match 'update-part') 'what it no longer has is gone, and your change to one of its files is kept and named' ($h | ConvertTo-Json -Compress)
    Say ((Test-Path "$root\before\gateway.ps1") -and [IO.File]::ReadAllText("$root\before\gw\http.ps1") -notmatch 'made up nine') 'the version before is kept'; Whole 'a good one:'
    $w = New-Object Net.WebClient; $w.Headers['Origin'] = $b; $w.Headers['Content-Type'] = 'application/json'; [void]$w.UploadString("$b/gw/chats/save", '{"id":"c_made0002","title":"Two","updated":9,"messages":[{"id":"a","role":"user","text":"written with the new one"}]}'); $w.Dispose()

    'a broken one'; Put-Release 'v9.0.1' { param($d) [IO.File]::WriteAllText("$d\gw\http.ps1", 'throw "made up trouble"') }
    $h = Update-Northstar; Say ($h.how -eq 'back' -and $h.why -match 'the version from before is back') 'it comes back by itself' ($h | ConvertTo-Json -Compress)
    Say ([IO.File]::ReadAllText("$root\gw\http.ps1") -match 'made up nine') 'with the files that worked'; Whole 'a broken one:'

    foreach ($w in @('program', 'not the file that its makers put there'), @('key', "isn't signed with Northstar's key")) {
        "a wrong one: $($w[0])"; if (Test-Path "$site\github.com") { Remove-Item "$site\github.com" -Recurse -Force }; if (Test-Path "$dir\pack\v9.0.2") { Remove-Item "$dir\pack\v9.0.2" -Recurse -Force }
        Put-Release 'v9.0.2' { param($d) Put-File "$d\web\wrong.js" '1' } $w[0]
        $h = Update-Northstar; Say ($h.how -eq 'failed' -and $h.why -match $w[1] -and $h.why -match 'Nothing was changed' -and -not (Test-Path "$root\web\wrong.js")) 'nothing of it is used' ($h | ConvertTo-Json -Compress); Whole "a wrong one ($($w[0])):"
    }
    'one without a signature'; Put-Release 'v9.0.4' { param($d) Put-File "$d\web\wrong.js" '1' } 'unsigned'
    $h = Update-Northstar; Say ($h.how -match '^error' -and -not @((Updates).items[0].offers).Count) 'it is not even offered' ($h | ConvertTo-Json -Compress)

    'the computer goes off in the middle'; Put-Release 'v9.0.3' { param($d) Add-Content "$d\gw\http.ps1" "`n# made up ten" }
    [void](Post-It '{"do":"check"}'); [void](Until { $u = Updates; $u -and -not $u.checking -and @($u.items[0].offers)[0].version -eq 'v9.0.3' })
    $n = @((Updates).history).Count; $r = Post-It '{"do":"update","key":"northstar"}'; Say (Until { (Step) -eq 'trying' } 200) 'the new one is in its place and being tried' "$r $(Step)"
    Get-Process northstar-update -ErrorAction SilentlyContinue | Stop-Process -Force; Stop-ScheduledTask 'Northstar Gateway'
    Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -like "*$root\gateway.ps1*" } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    [void](Until { -not (Get-Process northstar -ErrorAction SilentlyContinue) } 30); Say ((Step) -eq 'trying' -and [IO.File]::ReadAllText("$root\gw\http.ps1") -match 'made up ten') 'and that is how it lies there' (Step)
    Start-ScheduledTask 'Northstar Gateway'; [void](Until { $u = Updates; $u -and @($u.history).Count -gt $n } 400); $h = @((Updates).history)[0]
    Say ($h.how -eq 'back' -and [IO.File]::ReadAllText("$root\gw\http.ps1") -match 'made up nine' -and [IO.File]::ReadAllText("$root\gw\http.ps1") -notmatch 'made up ten') 'at the next start the version from before comes back by itself' ($h | ConvertTo-Json -Compress); Whole 'switched off:'

    'back by hand'; $n = @((Updates).history).Count; $r = Post-It '{"do":"back","key":"northstar"}'; [void](Until { $u = Updates; $u -and @($u.history).Count -gt $n } 400); $h = @((Updates).history)[0]
    Say ($h.how -eq 'done' -and [IO.File]::ReadAllText("$root\gw\http.ps1") -notmatch 'made up nine' -and -not (Test-Path "$root\web\nine.js") -and (Test-Path "$root\web\old-thing.js") -and [IO.File]::ReadAllText($changed) -match 'changed by you') 'the version before is used again as it was, with your change, and what the newer one had added is gone' "$r $($h | ConvertTo-Json -Compress)"; Whole 'back by hand:'
    Say ((Get-It '/gw/chats') -match 'c_made0002' -and (Get-It '/gw/chats/c_made0002') -match 'written with the new one') 'and a chat from the newer one is still there' (Get-It '/gw/chats')
} finally {
    if ($bad) { foreach ($l in 'front-door.log', 'gateway.log') { "--- $l"; Get-Content "$root\logs\$l" -Tail 80 -ErrorAction SilentlyContinue } }
    Stop-ScheduledTask 'Northstar Gateway' -ErrorAction SilentlyContinue; Unregister-ScheduledTask 'Northstar Gateway' -Confirm:$false
    foreach ($v in 'NORTHSTAR_TEST_SITE', 'NORTHSTAR_TEST_WELL', 'NORTHSTAR_TEST_SIGNERS') { [Environment]::SetEnvironmentVariable($v, $null, 'Machine') }; if (-not $node.HasExited) { $node.Kill() }
}
if ($bad) { "$bad failed"; exit 1 }
'all passed'
