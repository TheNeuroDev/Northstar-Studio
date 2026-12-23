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
    git init --quiet -b main --bare "$t/origin"; git init --quiet -b main "$t/work"   # -b: a PC whose default is master warns at the clone below, and deploy.ps1 stops on a warning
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

    # with a stand-in for GitHub's gh: the PR's note is carried over, and a signed-out gh stops everything early
    New-Item -ItemType Directory -Force "$t/bin" | Out-Null
    [IO.File]::WriteAllText("$t/bin/gh.ps1", 'if ($env:FAKE_GH -eq "out") { exit 4 }; if ("$args" -match "json body") { "## Done`nold note" } elseif ("$args" -match "json number --jq") { 7 } elseif ("$args" -match "json number,") { ''[{"number":7,"title":"T","headRefName":"my-task","isDraft":true,"body":"old note"}]'' } else { [IO.File]::AppendAllText("$PSScriptRoot/calls.txt", "$args`n") }; exit 0')
    $env:PATH = "$t/bin" + [IO.Path]::PathSeparator + $env:PATH
    git config "url.$t/origin.insteadOf" 'https://github.com/x/y'; git remote set-url origin 'https://github.com/x/y'
    $env:FAKE_GH = 'out'
    Run start -Task my-task
    Check 'signed out: start stops before switching branch' ($code -eq 1 -and $out -match 'gh auth login' -and (git branch --show-current) -eq 'next-task')
    $env:FAKE_GH = ''
    Run start -Task my-task
    Check "start carries over the PR's note and lists open PRs" ($code -eq 0 -and [IO.File]::ReadAllText("$t/work/.handoff.md") -match 'old note' -and $out -match '#7 T \(branch my-task, draft\)')
    Run start -Task issue-task -Issue 12
    Check 'start -Issue puts Closes #N in the note and labels the issue' ($code -eq 0 -and [IO.File]::ReadAllText("$t/work/.handoff.md") -match '^Closes #12' -and [IO.File]::ReadAllText("$t/bin/calls.txt") -match 'issues/12/labels.*working')
    git switch --quiet my-task
    Put 'd.txt' 'four'; Commit 'more'; Put '.handoff.md' "## Done`nnew note"
    $env:FAKE_GH = 'out'
    Run finish -Title x
    Check 'signed out: finish pushes nothing' ($code -eq 1 -and (git rev-parse HEAD) -ne (git rev-parse origin/my-task))
    $env:FAKE_GH = ''
    Run finish -Title x
    Check 'finish updates the open PR' ($code -eq 0 -and (git rev-parse HEAD) -eq (git rev-parse origin/my-task) -and [IO.File]::ReadAllText("$t/bin/calls.txt") -match 'PATCH .*pulls/7')
} finally { $env:FAKE_GH = $null; Set-Location $repo; Remove-Item -LiteralPath $t -Recurse -Force -ErrorAction SilentlyContinue }
if ($bad) { Write-Host "$bad failed"; exit 1 }
Write-Host 'handoff: all ok'; exit 0
