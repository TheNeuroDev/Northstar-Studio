# scripts\deploy.ps1 and scripts\rollback.ps1 on a scratch Engine folder: a deploy that could not put a file in place says so and puts the
# backup back (it used to end with "Done"), and a rollback can be undone with the backup that it makes of what was live.
# Both scripts restart the "Northstar Gateway" task and stop every gateway they find, so this runs only on GitHub's throwaway machine.
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { 'SKIP: the scripts it tests stop a running gateway, so it runs only on GitHub'; exit 3 }
$script:bad = 0
function Say($ok, $what, $got = '') { if ($ok) { "  ok   $what" } else { "  FAIL $what   $got"; $script:bad++ } }
$dir = 'C:\ns-deploy'; $repo = "$dir\repo"; $root = "$dir\Engine"; $from = Split-Path -Parent $PSScriptRoot
New-Item -ItemType Directory -Force "$repo\tests", $root | Out-Null
foreach ($d in 'desktop', 'scripts') { Copy-Item "$from\$d" $repo -Recurse }
[IO.File]::WriteAllText("$repo\tests\smoke.ps1", 'exit 0')   # there is no live site here
[IO.File]::WriteAllText("$repo\northstar.config.json", '{ "desktopSsh": "local", "publicUrl": "http://127.0.0.1:1240", "desktopRoot": "C:\\ns-deploy\\Engine" }')
Copy-Item "$from\desktop\*" $root -Recurse; New-Item -ItemType Directory -Force "$root\archive" | Out-Null
function Run-It($file, [string[]]$a) { $ErrorActionPreference = 'Continue'; $o = (& powershell -NoProfile -ExecutionPolicy Bypass -File "$repo\scripts\$file" @a 2>&1 | Out-String); $script:code = $LASTEXITCODE; return $o }
function Page { return [IO.File]::ReadAllText("$root\web\main.js") }

[IO.File]::AppendAllText("$repo\desktop\web\main.js", "`n// one"); $o = Run-It 'deploy.ps1' @('-WebOnly', '-Force', '-SkipTests')
Say ($o -match 'Done: ' -and -not $code -and (Page) -match '// one') 'a good deploy says Done' $o
[IO.File]::AppendAllText("$repo\desktop\web\main.js", "`n// two"); [IO.File]::AppendAllText("$repo\desktop\web\chat.js", "`n// two")
$hold = [IO.File]::Open("$root\web\main.js", 'Open', 'Read', 'Read'); try { $o = Run-It 'deploy.ps1' @('-WebOnly', '-Force', '-SkipTests') } finally { $hold.Dispose() }
Say ($o -notmatch 'Done: ' -and $code -and $o -match 'main\.js') 'one that could not put a file in place does not, and names it' $o
Say ((Page) -notmatch '// two' -and [IO.File]::ReadAllText("$root\web\chat.js") -notmatch '// two') 'and what was live is back' $o

$o = Run-It 'deploy.ps1' @('-WebOnly', '-Force', '-SkipTests'); Say ($o -match 'Done: ' -and (Page) -match '// two') 'the next one works' $o
$o = Run-It 'rollback.ps1' @('latest', '-Yes'); Say ((Page) -notmatch '// two' -and $o -match 'rollback\.ps1 (deploy-\d{8}-\d{6}-before-rollback)') 'a rollback goes back, and says how to undo it' $o
$name = if ($o -match 'rollback\.ps1 (deploy-\d{8}-\d{6}-before-rollback)') { $Matches[1] } else { 'none' }
$o = Run-It 'rollback.ps1' @(); Say ($o -match $name) 'its backup is on the list' $o
$o = Run-It 'rollback.ps1' @($name, '-Yes'); Say (-not $code -and (Page) -match '// two') 'and with that name it is undone' $o
if ($bad) { "$bad failed"; exit 1 }
'all passed'
