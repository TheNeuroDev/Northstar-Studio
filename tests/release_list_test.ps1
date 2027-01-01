# scripts\release-list.ps1: a key, a release's list of files, its signature, and the check the install line does (get.ps1
# carries the same check: this test runs both on the same lists). Nothing outside TEMP is touched, and nothing is fetched.
$ErrorActionPreference = 'Continue'
$repo = Split-Path -Parent $PSScriptRoot
$exe = (Get-Process -Id $PID).Path
$t = Join-Path ([IO.Path]::GetTempPath()) "northstar-release-$([Guid]::NewGuid().ToString('N'))"
$script:bad = 0
function Check($name, $ok) { Write-Host "  $(if ($ok) { 'ok  ' } else { 'FAIL' }) $name"; if (-not $ok) { $script:bad++; Write-Host $script:out } }
function Run { $script:out = (& $exe -NoProfile -ExecutionPolicy Bypass -File "$repo/scripts/release-list.ps1" @args 2>&1 | Out-String); $script:code = $LASTEXITCODE }
# The line's own check, taken out of get.ps1 as it stands there.
$line = [IO.File]::ReadAllText("$repo/get.ps1")
$m = [regex]::Match($line, '(?s)\n    function Test-Signed\(.*?\n    }\r?\n')
if ($m.Success) { . ([scriptblock]::Create($m.Value)) }
try {
    New-Item -ItemType Directory -Force $t | Out-Null
    $commit = 'a' * 40
    [IO.File]::WriteAllBytes("$t/northstar-windows-x64.exe", [byte[]](1..200)); [IO.File]::WriteAllText("$t/notes.txt", 'hello')

    Run key -Out "$t/key.xml"
    $pub = @($out -split "`r?`n" | Where-Object { $_ -match '^[A-Za-z0-9+/]{500,}={0,2}$' })
    Check 'key: the secret half is in the file, the public half is one line' ($code -eq 0 -and $pub.Count -eq 1 -and [IO.File]::ReadAllText("$t/key.xml") -match '<D>' -and $out -notmatch '<D>')
    $pub = [string]$pub[0]
    Run key -Out "$t/key.xml"
    Check 'key: a key that is there is never replaced' ($code -ne 0 -and $out -match 'already')

    $env:NORTHSTAR_RELEASE_KEY = [IO.File]::ReadAllText("$t/key.xml")
    Run make -Tag v9.9.9 -Commit $commit -Files "$t/northstar-windows-x64.exe,$t/notes.txt" -Out "$t/release.json"
    $list = try { [IO.File]::ReadAllText("$t/release.json") | ConvertFrom-Json } catch { $null }
    $f = @($list.files | Where-Object { $_.name -eq 'northstar-windows-x64.exe' })[0]
    $sum = [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash([byte[]](1..200))).Replace('-', '').ToLower()
    Check 'make: the list names the tag, the commit and each file with its size and SHA-256' ($code -eq 0 -and $list.tag -eq 'v9.9.9' -and $list.commit -eq $commit -and @($list.files).Count -eq 2 -and $f.bytes -eq 200 -and $f.sha256 -eq $sum)
    Check 'make: the signature is beside it' (Test-Path -LiteralPath "$t/release.json.sig")
    $env:NORTHSTAR_RELEASE_KEY = $null
    Run make -Tag v9.9.9 -Commit $commit -Files "$t/notes.txt" -Out "$t/none.json"
    Check 'make: without the key nothing is written' ($code -ne 0 -and $out -match 'NORTHSTAR_RELEASE_KEY' -and -not (Test-Path -LiteralPath "$t/none.json"))

    Run check -List "$t/release.json" -Key $pub -Tag v9.9.9 -Commit $commit -Files "$t/northstar-windows-x64.exe"
    Check 'check: a list signed with the key passes, and so does the file it names' ($code -eq 0 -and $out -match 'signed')
    Run check -List "$t/release.json" -Key $pub -Tag v9.9.8 -Commit $commit
    Check 'check: a list of another version is refused' ($code -ne 0 -and $out -match 'another version')
    Run check -List "$t/release.json" -Key $pub -Tag v9.9.9 -Commit ('b' * 40)
    Check 'check: a list of another commit is refused' ($code -ne 0 -and $out -match 'another version')
    [IO.File]::WriteAllBytes("$t/northstar-windows-x64.exe", [byte[]](2..201))
    Run check -List "$t/release.json" -Key $pub -Tag v9.9.9 -Commit $commit -Files "$t/northstar-windows-x64.exe"
    Check 'check: a changed file is refused' ($code -ne 0 -and $out -match 'northstar-windows-x64\.exe')

    $bytes = [IO.File]::ReadAllBytes("$t/release.json"); $sig = [Convert]::FromBase64String([IO.File]::ReadAllText("$t/release.json.sig"))
    Run key -Out "$t/other.xml"; $other = [string]@($out -split "`r?`n" | Where-Object { $_ -match '^[A-Za-z0-9+/]{500,}={0,2}$' })[0]
    Run check -List "$t/release.json" -Key $other -Tag v9.9.9 -Commit $commit
    Check 'check: a list signed with another key is refused' ($code -ne 0 -and $out -match 'not signed')
    [IO.File]::WriteAllText("$t/changed.json", [IO.File]::ReadAllText("$t/release.json").Replace($commit, 'c' * 40)); Copy-Item "$t/release.json.sig" "$t/changed.json.sig"
    Run check -List "$t/changed.json" -Key $pub -Tag v9.9.9 -Commit ('c' * 40)
    Check 'check: a changed list is refused' ($code -ne 0 -and $out -match 'not signed')
    [IO.File]::WriteAllText("$t/release.json.sig", [Convert]::ToBase64String($sig[0..100]))
    Run check -List "$t/release.json" -Key $pub -Tag v9.9.9 -Commit $commit
    Check 'check: a cut signature is refused, in plain words' ($code -ne 0 -and $out -match 'not signed' -and $out -notmatch 'Exception|At line')

    # The install line's own copy of the check gives the same answers.
    $has = [bool](Get-Command Test-Signed -ErrorAction SilentlyContinue)
    Check 'get.ps1 carries the check' $has
    if ($has) {
        Check 'get.ps1: the signed list passes' ((Test-Signed $bytes $sig $pub) -eq $true)
        Check 'get.ps1: another key, a changed list, a cut signature and no key at all are refused' (-not (Test-Signed $bytes $sig $other) -and -not (Test-Signed ([IO.File]::ReadAllBytes("$t/changed.json")) $sig $pub) -and -not (Test-Signed $bytes ([byte[]]$sig[0..100]) $pub) -and -not (Test-Signed $bytes $sig ''))
    }
} finally { $env:NORTHSTAR_RELEASE_KEY = $null; Remove-Item -LiteralPath $t -Recurse -Force -ErrorAction SilentlyContinue }
if ($bad) { Write-Host "$bad failed"; exit 1 }
Write-Host 'release list: all ok'; exit 0
