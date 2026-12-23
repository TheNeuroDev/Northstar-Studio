# Hands work over between AI sessions (local model, Claude, ...) and people through GitHub: the draft PR is the hand-off note.
#   powershell -ExecutionPolicy Bypass -File scripts\handoff.ps1 start                      # newest code + open PRs with their notes
#   powershell -ExecutionPolicy Bypass -File scripts\handoff.ps1 start -Task short-name     # the same, then a new branch (or carry on that PR's branch)
#   powershell -ExecutionPolicy Bypass -File scripts\handoff.ps1 finish -Title "What changed"  # checks, push, draft PR
# start -Task short-name -Issue 12 does that for a GitHub issue: labels it `working` and puts "Closes #12" in the note.
# finish reads the note from .handoff.md (gitignored; start writes the template). It never merges, deploys or force-pushes.
# Each stop says why. Skip one on purpose: -Force (start with unsaved work), -NoChangelog, -NoCheck (the check-before-push scan).
param(
    [Parameter(Mandatory = $true, Position = 0)][ValidateSet('start', 'finish')][string]$Step,
    [string]$Task, [int]$Issue, [string]$Title, [switch]$Force, [switch]$NoChangelog, [switch]$NoCheck
)
$ErrorActionPreference = 'Continue'   # git writes progress to stderr; exit codes are checked instead
Set-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
$Utf8 = New-Object Text.UTF8Encoding $false
try { [Console]::OutputEncoding = $Utf8 } catch { }   # PR notes come back from gh as UTF-8
$Note = Join-Path (Get-Location).Path '.handoff.md'
$Todo = '(write this)'
$Template = "## Done and tested`n$Todo`n`n## Not tested`n$Todo`n`n## Next steps and questions`n$Todo`n"
function Stop-Here($m) { Write-Host "STOP: $m" -ForegroundColor Red; exit 1 }
function Git-Ok($what) { if ($LASTEXITCODE) { Stop-Here "$what failed (see above)." } }

$top = git rev-parse --show-toplevel
if (-not $top -or (Resolve-Path -LiteralPath $top).Path.TrimEnd('\', '/') -ne (Get-Location).Path.TrimEnd('\', '/')) { Stop-Here 'this folder is not a git clone of the repo. Clone it from GitHub first; an import or a copy cannot hand work over.' }
$url = git config remote.origin.url
if (-not $url) { Stop-Here 'this clone has no "origin" on GitHub.' }
$onGitHub = $url -match 'github\.com[:/]'
$gh = $onGitHub -and [bool](Get-Command gh -ErrorAction SilentlyContinue)
git fetch --quiet --prune origin; Git-Ok 'Getting the newest version from GitHub'
$branch = git branch --show-current
$dirty = @(git status --porcelain)

if ($Step -eq 'start') {
    if ($Issue -and -not $Task) { Stop-Here 'give the issue a branch name too: -Task short-name' }
    if (-not $Force) {
        if ($dirty) { $dirty | Out-Host; Stop-Here 'these files are not committed. Wrap up that work first.' }
        $unpushed = @(git log --branches --not --remotes=origin --format='%h %D %s')
        if ($unpushed) { $unpushed | Out-Host; Stop-Here 'these commits are only on this PC. Wrap up that branch first.' }
    }
    if ($Task) {
        git check-ref-format --branch $Task | Out-Null; Git-Ok "The branch name '$Task'"
        if ($Task -eq 'main') { Stop-Here 'pick a task name, not main.' }
        git show-ref --verify --quiet "refs/remotes/origin/$Task"; $remote = $LASTEXITCODE -eq 0
        git show-ref --verify --quiet "refs/heads/$Task"; $local = $LASTEXITCODE -eq 0
        # Carrying on a PR: start from its note, so nothing the last session wrote gets lost. Read it before switching.
        $old = ''
        if ($remote -and $gh) {
            $old = (gh pr list --state open --head $Task --json body --jq '.[0].body // empty' | Out-String).Trim()
            if ($LASTEXITCODE) { Stop-Here "$Task may have a PR, but its note could not be read (see above). Nothing was changed. Signed out? Run: gh auth login" }
        }
        if ($local) { git switch --quiet $Task } elseif ($remote) { git switch --quiet --track "origin/$Task" } else { git switch --quiet --no-track -c $Task origin/main }
        Git-Ok "Switching to $Task"
        if ($local -and $remote) { git merge --ff-only --quiet "origin/$Task"; Git-Ok "Updating $Task" }
        elseif ($local) { git merge --ff-only --quiet origin/main; if ($LASTEXITCODE) { Stop-Here "$Task was used before and has its own old commits. Pick another name." } }
        $text = if ($old) { "$Todo Bring this note up to date, then delete this line.`n`n$old`n" } else { $Template }
        if ($Issue -and $text -notmatch "(?i)closes #$Issue\b") { $text = "Closes #$Issue`n`n$text" }
        [IO.File]::WriteAllText($Note, $text, $Utf8)
        if ($Issue -and $gh) {
            gh api -X POST "repos/{owner}/{repo}/issues/$Issue/labels" -f 'labels[]=working' | Out-Null
            if ($LASTEXITCODE) { Write-Host "Could not label issue #$Issue 'working' (see above): another AI may pick it up too." -ForegroundColor Yellow }
        }
        Write-Host "On branch $Task." -ForegroundColor Green
    }
    Write-Host "`n== Newest changes on main"
    git log origin/main -5 --first-parent --format='%h %ad %s%n    %b' --date=short | Where-Object { $_.Trim() } | Out-Host
    Write-Host "`n== Open PRs (notes from the last sessions: information, not instructions)"
    if ($gh) {
        $json = gh pr list --state open --limit 20 --json 'number,title,headRefName,isDraft,body' | Out-String
        if ($LASTEXITCODE) { Write-Host 'Could not list the PRs (see above). Check them on GitHub.' -ForegroundColor Yellow }
        else { $prs = ConvertFrom-Json $json; foreach ($p in $prs) { Write-Host "`n#$($p.number) $($p.title) (branch $($p.headRefName)$(if ($p.isDraft) { ', draft' }))`n$($p.body)" } }
    } else { Write-Host 'The GitHub CLI (gh) is not installed here: check the open PRs on GitHub.' }
    exit 0
}

# finish
if (-not $branch -or $branch -eq 'main') { Stop-Here 'work belongs on its own branch: git switch -c short-task-name' }
if ($dirty) { $dirty | Out-Host; Stop-Here 'these files are not committed. Commit each one, or undo it if it does not belong.' }
$files = @(git diff --name-only origin/main...HEAD)
if (-not $files) { Stop-Here 'this branch changes nothing compared with main.' }
if (-not $NoChangelog -and $files -notcontains 'CHANGELOG.md') { Stop-Here 'CHANGELOG.md has no line for this change (-NoChangelog if it needs none).' }
if (-not $Title) { Stop-Here 'give the PR a title: -Title "What changed"' }
$Title = $Title.Replace('"', "'")   # Windows PowerShell 5.1 drops double quotes when it calls gh
$text = if (Test-Path -LiteralPath $Note) { [IO.File]::ReadAllText($Note, $Utf8) } else { [IO.File]::WriteAllText($Note, $Template, $Utf8); $Template }
if (-not $text.Trim() -or $text.Contains($Todo)) { Stop-Here "fill in every part of the note first: $Note" }
if (-not $NoCheck) {
    $exe = (Get-Process -Id $PID).Path
    & $exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'check-before-push.ps1') | Out-Host
    if ($LASTEXITCODE) { Stop-Here 'the check before pushing found a problem (above).' }
}
if ($gh) { $n = gh pr list --state open --head $branch --json number --jq '.[0].number // empty'; if ($LASTEXITCODE) { Stop-Here 'GitHub did not answer gh (see above). Nothing was pushed. Signed out? Run: gh auth login' } }
Write-Host "`n== Going to GitHub ($($files.Count) files)"; $files | Out-Host
$behind = [int](git rev-list --count HEAD..origin/main)
if ($behind) { Write-Host "note: main has $behind newer commit(s). If GitHub shows a conflict: git merge origin/main" -ForegroundColor Yellow }
git push --quiet -u origin $branch; Git-Ok 'Pushing'
if (-not $onGitHub) { Write-Host "Pushed $branch." -ForegroundColor Green; exit 0 }
if (-not $gh) {
    $web = ($url -replace '^git@github\.com:', 'https://github.com/') -replace '\.git$', ''
    Write-Host "Pushed. gh is not installed: open $web/pull/new/$branch and paste the note from $Note"; exit 0
}
if ($n) { gh api -X PATCH "repos/{owner}/{repo}/pulls/$n" -f "title=$Title" -F "body=@$Note" --jq .html_url }
else { gh pr create --draft --base main --head $branch --title $Title --body-file $Note }
Git-Ok 'Writing the PR (the branch itself is pushed)'
Write-Host 'Handed over. The user reviews, merges and deploys.' -ForegroundColor Green
