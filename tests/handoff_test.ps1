# scripts\handoff.ps1 start / finish against a throwaway repo in TEMP (no GitHub, nothing outside TEMP is touched).
$ErrorActionPreference = 'Continue'
$repo = Split-Path -Parent $PSScriptRoot
$exe = (Get-Process -Id $PID).Path
$t = Join-Path ([IO.Path]::GetTempPath()) "northstar-handoff-$([Guid]::NewGuid().ToString('N'))"
$script:bad = 0
function Check($name, $ok) { Write-Host "  $(if ($ok) { 'ok  ' } else { 'FAIL' }) $name"; if (-not $ok) { $script:bad++; Write-Host $script:out } }
function Run { $script:out = (& $exe -NoProfile -ExecutionPolicy Bypass -File "$t/work/scripts/handoff.ps1" @args | Out-String); $script:code = $LASTEXITCODE }
function Put($f, $s) { [IO.File]::WriteAllText("$t/work/$f", $s) }
function Commit($m) { git add -A; git commit --quiet -m $m }
try {
    New-Item -ItemType Directory -Force "$t/work/scripts" | Out-Null
    git init --quiet --bare "$t/origin"; git init --quiet "$t/work"
    Set-Location "$t/work"
    git config user.name test; git config user.email 'test@users.noreply.github.com'; git config core.autocrlf false
    foreach ($f in 'handoff.ps1', 'check-before-push.ps1') { Copy-Item "$repo/scripts/$f" "$t/work/scripts/$f" }
    Put 'CHANGELOG.md' "# Changelog`n"; Put '.gitignore' ".handoff.md`n"
    git remote add origin "$t/origin"; git checkout --quiet -b main; Commit 'first'; git push --quiet -u origin main

    Run start -Task my-task
    Check 'start makes the branch and the note' ($code -eq 0 -and (git branch --show-current) -eq 'my-task' -and (Test-Path "$t/work/.handoff.md"))
    Run finish -Title x
    Check 'finish: nothing changed' ($code -eq 1 -and $out -match 'changes nothing')
    Put 'a.txt' 'one'
    Run finish -Title x
    Check 'finish names a file left behind' ($code -eq 1 -and $out -match 'a\.txt')
    Run start
    Check 'start refuses with uncommitted work' ($code -eq 1 -and $out -match 'not committed')
    Commit 'work'
    Run start
    Check 'start refuses with unpushed commits' ($code -eq 1 -and $out -match 'only on this PC')
    Run finish -Title x
    Check 'finish wants a changelog line' ($code -eq 1 -and $out -match 'CHANGELOG')
    Put 'CHANGELOG.md' "# Changelog`n- line`n"; Commit 'log'
    Run finish -Title x
    Check 'finish wants the note filled in' ($code -eq 1 -and $out -match 'fill in')
    $user = 'C:\Us' + 'ers\someone'   # split, so the scan of this repo does not trip on it
    Put '.handoff.md' "## Done`nsaw it in $user"
    Run finish -Title x
    Check 'finish scans the note for personal info' ($code -eq 1 -and $out -match 'handoff\.md matches')
    git show-ref --verify --quiet refs/remotes/origin/my-task
    Check 'nothing was pushed before every check passed' ($LASTEXITCODE -ne 0)
    Put '.handoff.md' "## Done`nall of it"
    Run finish -Title x
    Check 'finish pushes' ($code -eq 0 -and (git rev-parse HEAD) -eq (git rev-parse origin/my-task))

    # another session changes the same branch and main, then this one starts again
    git clone --quiet "$t/origin" "$t/other"; Set-Location "$t/other"
    git config user.name other; git config user.email 'other@users.noreply.github.com'
    git checkout --quiet my-task; [IO.File]::WriteAllText("$t/other/b.txt", 'two'); Commit 'other work'; git push --quiet origin my-task
    git checkout --quiet main; [IO.File]::WriteAllText("$t/other/c.txt", 'three'); Commit 'merged work'; git push --quiet origin main
    Set-Location "$t/work"
    Run start -Task my-task
    Check "start brings in the other session's work on the branch" ($code -eq 0 -and (Test-Path "$t/work/b.txt"))
    Run start -Task next-task
    Check 'a new task starts from the newest main' ($code -eq 0 -and (Test-Path "$t/work/c.txt") -and -not (Test-Path "$t/work/a.txt"))
} finally { Set-Location $repo; Remove-Item -LiteralPath $t -Recurse -Force -ErrorAction SilentlyContinue }
if ($bad) { Write-Host "$bad failed"; exit 1 }
Write-Host 'handoff: all ok'; exit 0
