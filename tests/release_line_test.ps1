# The install line with a signed release, against a made-up GitHub on this computer: a made-up key signs a list that names
# the program that was just built, the line checks both, and the installer lets that program place Northstar's files. Also
# what the line must refuse: a changed program, a changed list, a missing signature, another version's list, another key.
# Nothing is fetched from the real GitHub. It installs and removes Northstar and stands in for the NVIDIA driver, so it
# runs only on GitHub (the engine room's Windows job, .github\workflows\engine-room.yml), never in run.ps1.
#   powershell -File tests\release_line_test.ps1 -Exe <northstar.exe, built from this very commit>
param([Parameter(Mandatory = $true)][string]$Exe)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { Write-Output 'Runs only on GitHub: it installs and removes Northstar.'; exit 2 }
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
$repo = Split-Path -Parent $PSScriptRoot
$Exe = (Resolve-Path -LiteralPath $Exe).Path
$work = "$env:RUNNER_TEMP\release-line"; $serve = "$work\serve"; New-Item -ItemType Directory -Force $serve | Out-Null
$setup = "$env:LOCALAPPDATA\Northstar\Setup"
$utf8 = New-Object Text.UTF8Encoding($false)
$sha = [string](git -C $repo rev-parse HEAD).Trim(); $tag = 'v9.9.9'
function Sum($file) { (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLower() }
function List { $ErrorActionPreference = 'Continue'; & powershell -NoProfile -ExecutionPolicy Bypass -File "$repo\scripts\release-list.ps1" @args 2>&1 | Out-String }

# ---- The made-up GitHub: one release of this commit, with its files ----
"== a made-up key, and a release $tag of this commit ($($sha.Substring(0, 7)))"
$pub = [string]@((List key -Out "$work\key.xml") -split "`r?`n" | Where-Object { $_ -match '^[A-Za-z0-9+/]{500,}={0,2}$' })[0]
$other = [string]@((List key -Out "$work\other.xml") -split "`r?`n" | Where-Object { $_ -match '^[A-Za-z0-9+/]{500,}={0,2}$' })[0]
Copy-Item -LiteralPath $Exe "$serve\northstar-windows-x64.exe"
$env:NORTHSTAR_RELEASE_KEY = [IO.File]::ReadAllText("$work\key.xml")
$said = List make -Tag $tag -Commit $sha -Files "$serve\northstar-windows-x64.exe" -Out "$serve\release.json"
New-Item -ItemType Directory -Force "$work\lists" | Out-Null
$null = List make -Tag $tag -Commit ('f' * 40) -Files "$serve\northstar-windows-x64.exe" -Out "$work\lists\elsewhere.json"   # really signed, for another commit
$env:NORTHSTAR_RELEASE_KEY = [IO.File]::ReadAllText("$work\other.xml")
$null = List make -Tag $tag -Commit $sha -Files "$serve\northstar-windows-x64.exe" -Out "$work\lists\stranger.json"      # this commit, signed by someone else
$env:NORTHSTAR_RELEASE_KEY = $null
Check 'the key and the signed list are made' ($pub -and $other -and $pub -ne $other -and (Test-Path "$serve\release.json.sig")); "    $($said.Trim())"
# What GitHub packs for a commit, the list in it, and the list that its API has of the commit's files.
git -C $repo archive --format=zip "--prefix=Northstar-Studio-$sha/" -o "$serve\source.zip" $sha
git -C $repo archive --format=zip -o "$work\list.zip" $sha files.sha256
Expand-Archive -LiteralPath "$work\list.zip" -DestinationPath $serve -Force
$tree = @(git -C $repo ls-tree -r -l $sha | ForEach-Object { if ($_ -match '^\d+ blob ([0-9a-f]{40})\s+(\d+)\t(.+)$') { [ordered]@{ path = $Matches[3]; type = 'blob'; sha = $Matches[1]; size = [long]$Matches[2] } } })
[IO.File]::WriteAllText("$serve\tree.json", (ConvertTo-Json ([ordered]@{ sha = $sha; truncated = $false; tree = $tree }) -Depth 4 -Compress), $utf8)
Check 'the made-up GitHub has the commit''s files' ($tree.Count -gt 300 -and (Get-Item "$serve\source.zip").Length -gt 500KB -and (Test-Path "$serve\files.sha256"))

# A small web server answers every address of GitHub that the line uses. The first part of the path is the folder that answers,
# so that one of them can have something wrong in it.
[IO.File]::WriteAllText("$work\github.js", @'
const http = require('http'), fs = require('fs'), path = require('path'), [root, sha, tag] = process.argv.slice(2);
http.createServer((q, r) => {
  const [, dir, ...rest] = decodeURIComponent(q.url.split('?')[0]).split('/'), to = rest.join('/');
  const give = f => { const p = path.join(root, dir, f); if (!fs.existsSync(p)) { r.writeHead(404); return r.end(); } const b = fs.readFileSync(p); r.writeHead(200, { 'content-length': b.length }); r.end(q.method === 'HEAD' ? undefined : b); };
  console.log(q.method, q.url);
  if (to === 'page/releases/latest') { r.writeHead(302, { location: `https://github.com/made/up/releases/tag/${tag}` }); return r.end(); }
  if (to === 'page/info/refs') return r.end(`001e# service=git-upload-pack\n0000${'e'.repeat(40)} refs/heads/main\n003f${sha} refs/tags/${tag}\n0000`);
  if (to.startsWith(`page/releases/download/${tag}/`)) return give(path.basename(to));
  if (to === `zip/${sha}`) return give('source.zip');
  if (to === `raw/${sha}/files.sha256`) return give('files.sha256');
  if (to.startsWith(`api/git/trees/${sha}`)) return give('tree.json');
  r.writeHead(404); r.end();
}).listen(8791, '127.0.0.1', () => console.log('ready'));
'@, $utf8)
$github = Start-Process node "`"$work\github.js`" `"$work`" $sha $tag" -NoNewWindow -PassThru -RedirectStandardOutput "$work\github.txt" -RedirectStandardError "$work\github.err"
foreach ($i in 1..50) { if ([string](Get-Content -Raw "$work\github.txt" -ErrorAction SilentlyContinue) -match 'ready') { break }; Start-Sleep -Milliseconds 200 }
# The line as it is in this commit: only GitHub's addresses are the made-up ones, and the made-up key is where the owner's goes.
$real = [IO.File]::ReadAllText("$repo\get.ps1")
function Line($from, [bool]$key) {
    $at = "http://127.0.0.1:8791/$(Split-Path $from -Leaf)"; $l = $real
    foreach ($a in ('"https://api.github.com/repos/$repo"', "`"$at/api`""), ('"https://github.com/$repo/', "`"$at/page/"), ('"https://raw.githubusercontent.com/$repo/', "`"$at/raw/"), ('"https://codeload.github.com/$repo/', "`"$at/")) { if (-not $l.Contains($a[0])) { throw "get.ps1 no longer has $($a[0])" }; $l = $l.Replace($a[0], $a[1]) }
    if ($l -match '"https?://[^"]*github') { throw 'get.ps1 asks an address of GitHub that this test does not answer' }
    if ($key) { $l = $l.Replace("`$Signer = ''", "`$Signer = '$pub'") }
    return $l
}
Check 'get.ps1 has the place for the key, and it is empty' ((Line $serve $true) -ne (Line $serve $false))

$enter = "$env:RUNNER_TEMP\enter.txt"; [IO.File]::WriteAllText($enter, "`r`n" * 50)
function Go($command, [int]$secs = 300) {
    [IO.File]::WriteAllText("$env:RUNNER_TEMP\go.cmd", "@echo off`r`n$command`r`nexit /b %errorlevel%`r`n")
    $p = Start-Process cmd.exe "/c `"$env:RUNNER_TEMP\go.cmd`"" -RedirectStandardInput $enter -RedirectStandardOutput "$env:RUNNER_TEMP\go.txt" -RedirectStandardError "$env:RUNNER_TEMP\go.err" -NoNewWindow -PassThru; $null = $p.Handle
    $late = -not $p.WaitForExit($secs * 1000); if ($late) { Start-Process taskkill.exe "/F /T /PID $($p.Id)" -NoNewWindow -Wait }
    $script:code = if ($late) { -1 } else { $p.ExitCode }
    $script:out = [string](Get-Content -Raw "$env:RUNNER_TEMP\go.txt") + [string](Get-Content -Raw "$env:RUNNER_TEMP\go.err")
    ($out.Trim() -split "`r?`n") | ForEach-Object { "    $_" }
    if ($late) { "  FAIL stopped after $secs s"; $script:fails++ }
}
# What a person pastes, in a new window where scripts are switched off, as on a new Windows. $from: the folder that answers.
function Paste($options, $from = $serve, [bool]$key = $true) {
    [IO.File]::WriteAllText("$work\get.ps1", (Line $from $key), $utf8)
    $env:PASTE = "& ([scriptblock]::Create([IO.File]::ReadAllText('$work\get.ps1'))) $options"
    Go "powershell -NoProfile -ExecutionPolicy Restricted -Command `"iex `$env:PASTE`""
}
# A copy of the made-up GitHub with something wrong in it.
function Wrong($name, [scriptblock]$change) { $d = "$work\$name"; Copy-Item $serve $d -Recurse; & $change $d; return $d }
function Alive { try { Invoke-RestMethod 'http://127.0.0.1:1240/gw/health' -TimeoutSec 60 } catch { $null } }

try {
    "== a signed release, plan only"
    Paste '-Plan'
    Check 'the line says that the list is signed and that the program is the one it names' ($out -match "The list of release v9\.9\.9 is signed with Northstar's key" -and $out -match 'Its program \(northstar\.exe\) is the file the signed list names' -and $out -match 'All \d+ files match')
    Check 'the installer is told that the release''s program places the files, and nothing changed' ($out -match 'The release''s program places Northstar''s files' -and $out -match 'Nothing changed \(plan only\)')
    Check 'the program is beside Install.cmd, the very file that was built' ((Test-Path "$setup\Install.cmd") -and (Test-Path "$setup\northstar.exe") -and (Sum "$setup\northstar.exe") -eq (Sum $Exe))
    Check 'nothing is installed: no folder, no task' (-not (Test-Path 'C:\Northstar') -and -not (Get-ScheduledTask 'Northstar*' -ErrorAction SilentlyContinue))

    "== what the line refuses"
    $was = Sum "$setup\northstar.exe"
    $cases = [ordered]@{
        'a changed program'                 = @((Wrong 'bad-program' { param($d) [IO.File]::AppendAllText("$d\northstar-windows-x64.exe", '#') }), 'not the file the signed list names')
        'a changed list'                    = @((Wrong 'bad-list' { param($d) [IO.File]::WriteAllText("$d\release.json", [IO.File]::ReadAllText("$d\release.json").Replace('"bytes"', '"bytes" ')) }), "not signed with Northstar's key")
        'a release without a signature'     = @((Wrong 'no-sig' { param($d) Remove-Item "$d\release.json.sig" }), 'no signed list')
        'a signature that is no signature'  = @((Wrong 'cut-sig' { param($d) [IO.File]::WriteAllText("$d\release.json.sig", 'AAAA') }), "not signed with Northstar's key")
        'the signed list of another commit' = @((Wrong 'elsewhere' { param($d) Copy-Item "$work\lists\elsewhere.json" "$d\release.json" -Force; Copy-Item "$work\lists\elsewhere.json.sig" "$d\release.json.sig" -Force }), 'the list of another version')
        'a list signed with another key'    = @((Wrong 'stranger' { param($d) Copy-Item "$work\lists\stranger.json" "$d\release.json" -Force; Copy-Item "$work\lists\stranger.json.sig" "$d\release.json.sig" -Force }), "not signed with Northstar's key")
        'a release that lacks its program'  = @((Wrong 'no-program' { param($d) Remove-Item "$d\northstar-windows-x64.exe" }), 'lacks the program')
    }
    foreach ($c in $cases.Keys) {
        Paste '-Plan' $cases[$c][0]
        Check "$c is refused, in plain words, and the installer never starts" ($out -match 'Nothing was installed or changed\.' -and $out -match $cases[$c][1] -and $out -notmatch 'Northstar install: plan|At line|Exception')
    }
    Paste "-Version $tag -Plan" (Split-Path $cases['a release without a signature'][0] -Leaf)
    Check 'asked for by its name, a release without a signature is refused too' ($out -match 'Nothing was installed or changed\.' -and $out -match 'no signed list')
    Check 'what was there before is still there' ((Sum "$setup\northstar.exe") -eq $was -and @(Get-ChildItem (Split-Path $setup)).Count -eq 1)

    "== no release, and no key"
    Paste "-Version $sha -Plan"
    Check 'a commit asked for by name is no release: the line goes on as before, with no program' ($out -match 'Nothing changed \(plan only\)' -and $out -notmatch 'is signed with|release''s program' -and -not (Test-Path "$setup\northstar.exe"))
    Paste '-Plan' $serve $false
    Check 'a line without a key asks for no list and takes no program, as before' ($out -match 'Nothing changed \(plan only\)' -and $out -notmatch 'is signed with|release''s program' -and -not (Test-Path "$setup\northstar.exe"))

    "== install the release: the program places Northstar's files"
    Copy-Item "$env:SystemRoot\System32\where.exe" "$env:SystemRoot\System32\nvidia-smi.exe"   # stands in for the driver's program
    $ns = 'D:\Release\Northstar'; $eng = "$ns\Engine"
    Paste "-Yes -With none -Folder $ns"
    $list = try { [IO.File]::ReadAllText("$eng\files.json") | ConvertFrom-Json } catch { $null }
    Check 'Northstar is there and answers' ($out -match 'Northstar is ready after \d+ s' -and (Test-Path "$eng\gateway.ps1") -and (Alive))
    Check 'it is this commit' ($sha.StartsWith(([IO.File]::ReadAllText("$eng\VERSION") -split ' ')[0]))
    Check 'the program left its list, with the right checksum for what is there' ($list -and $list.files.'gateway.ps1' -eq (Sum "$eng\gateway.ps1") -and $list.files.'web/index.html' -eq (Sum "$eng\web\index.html"))
    Check 'the program itself is stored in the Engine folder' ((Test-Path "$eng\northstar.exe") -and (Sum "$eng\northstar.exe") -eq (Sum $Exe))
    # The window stays short: what the program did is in the installer's log.
    $log = Get-ChildItem "$env:TEMP\northstar-install-*.log" -ErrorAction SilentlyContinue | Sort-Object LastWriteTime | Select-Object -Last 1
    Check 'the installer''s log says what the program did, and the window does not' ($log -and [string](Get-Content -Raw -LiteralPath $log.FullName) -match '\d+ files written' -and $out -notmatch 'files written')

    "== the next update removes what Northstar no longer has, and keeps what is yours"
    # A file that the last version had and this one doesn't: on its list, and unchanged since.
    [IO.File]::WriteAllText("$eng\web\old-thing.js", '// from an older Northstar')
    $list.files | Add-Member -NotePropertyName 'web/old-thing.js' -NotePropertyValue (Sum "$eng\web\old-thing.js")
    [IO.File]::WriteAllText("$eng\files.json", ($list | ConvertTo-Json -Depth 5), $utf8)
    # Yours: a setting, a file of your own among Northstar's, and a change you made to one of Northstar's files.
    $mine = "$eng\config\mine.json", "$eng\web\my-own.txt", "$ns\Chats\chat.json"
    foreach ($f in $mine) { New-Item -ItemType Directory -Force (Split-Path $f) | Out-Null; [IO.File]::WriteAllText($f, "{ `"mine`": `"$(Split-Path $f -Leaf)`" }") }
    $h = @($mine | ForEach-Object { Sum $_ }) -join ' '
    [IO.File]::AppendAllText("$eng\web\index.html", "`n<!-- my own change -->"); $changed = Sum "$eng\web\index.html"
    Paste '-Yes -With none'   # no -Folder: it finds the Northstar that is here
    Check 'the update ends well, and Northstar answers' ($out -match 'Northstar is ready after \d+ s' -and (Alive))
    Check 'the file that Northstar no longer has is gone' (-not (Test-Path "$eng\web\old-thing.js"))
    Check 'your setting, your own file and your chat are the same files' ((@($mine | ForEach-Object { Sum $_ }) -join ' ') -eq $h)
    Check 'the file you changed is Northstar''s again, and your version is kept in "replaced"' ((Sum "$eng\web\index.html") -eq $list.files.'web/index.html' -and (Test-Path "$eng\replaced\web\index.html") -and (Sum "$eng\replaced\web\index.html") -eq $changed -and $out -match 'You had changed 1 of')
    $now = [IO.File]::ReadAllText("$eng\files.json") | ConvertFrom-Json
    Check 'the new list no longer names the old file' ($now -and -not $now.files.'web/old-thing.js' -and $now.files.'gateway.ps1')

    "== the same Northstar, updated without a release: plain copies, so the program's list goes"
    Paste "-Version $sha -Yes -With none"
    Check 'it still answers, and the list that is no longer true is gone' ($out -match 'Northstar is ready after \d+ s' -and (Alive) -and -not (Test-Path "$eng\files.json") -and (Test-Path "$eng\gateway.ps1"))

    "== remove it"
    Go "`"$setup\Uninstall.cmd`" -Yes"
    Check 'Northstar and its task are gone' ($out -match 'Northstar is removed' -and -not (Test-Path $eng) -and -not (Get-ScheduledTask 'Northstar*' -ErrorAction SilentlyContinue))
} finally {
    if ($fails) { '  what the made-up GitHub was asked:'; Get-Content "$work\github.txt", "$work\github.err" -Tail 60 -ErrorAction SilentlyContinue | ForEach-Object { "    $_" } }
    if ($github) { Stop-Process -Id $github.Id -Force -ErrorAction SilentlyContinue }
    Remove-Item "$env:SystemRoot\System32\nvidia-smi.exe" -Force -ErrorAction SilentlyContinue
    Remove-Item 'D:\Release' -Recurse -Force -ErrorAction SilentlyContinue
}
if ($fails) { "$fails failed"; exit 1 }
'release line: all ok'; exit 0
