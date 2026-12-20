# Live check of Code's GitHub import and permanent delete, no GPU and no browser. Imports a tiny public repo
# (octocat/Hello-World) as a test project, checks it lists with its files, checks a delete during the import is
# refused, deletes it for good and checks it is gone from the list and from the disk listing.
#   powershell -ExecutionPolicy Bypass -File tests\code_import_delete_test.ps1 [-Base https://your-host]
param([string]$Base = $(if ($env:NORTHSTAR_URL) { $env:NORTHSTAR_URL.TrimEnd('/') } else { (. (Join-Path $PSScriptRoot '..\scripts\northstar-config.ps1')).publicUrl.TrimEnd('/') }))
$ErrorActionPreference = 'Stop'
$fail = 0
function Check($ok, $what) { Write-Host ("{0} {1}" -f $(if ($ok) { 'ok  ' } else { 'FAIL' }), $what); if (-not $ok) { $script:fail++ } }
function Get($p) { Invoke-RestMethod -UseBasicParsing -TimeoutSec 30 "$Base$p" }
function Post($p, $o) { Invoke-RestMethod -UseBasicParsing -TimeoutSec 30 -Method Post -ContentType 'application/json' -Headers @{ Origin = $Base } -Body ($o | ConvertTo-Json -Depth 6 -Compress) "$Base$p" }
function Names { @((Get '/gw/code/all').projects | ForEach-Object { $_.name }) }

$stem = 'northstar-test-import'
$r = Post '/gw/code/import' @{ url = 'https://github.com/octocat/Hello-World'; name = $stem }
$name = $r.name
Check ($r.task -and $name -like "$stem*") "import started ($name)"
# Right away, while it may still be importing: a delete must be refused or must remove it whole, never half.
$early = Post '/gw/code/delete' @{ names = @($name) }
$refused = @($early.failed | Where-Object { $_.name -eq $name -and $_.error -match 'imported' }).Count -gt 0
Check ($refused -or @($early.deleted) -contains $name) "delete during import: $(if ($refused) { 'refused' } else { 'deleted whole' })"
if (-not $refused) { Write-Host '  (the import finished before the delete; re-importing)'; $r = Post '/gw/code/import' @{ url = 'octocat/Hello-World'; name = $stem }; $name = $r.name }

$end = (Get-Date).AddSeconds(90); $t = $null
while ((Get-Date) -lt $end) { $t = Get "/gw/task/$($r.task)"; if ($t.status -ne 'running') { break }; Start-Sleep -Seconds 1 }
Check ($t.status -eq 'done') "import finished ($($t.status)$(if ($t.error) { ": $($t.error)" }))"
$p = @((Get '/gw/code/all').projects | Where-Object { $_.name -eq $name })[0]
Check ($p -and $p.files -ge 1) "project listed with its files ($(if ($p) { $p.files } else { 0 }) files)"

$d = Post '/gw/code/delete' @{ names = @($name) }
Check (@($d.deleted) -contains $name -and $d.ok) "deleted for good"
Check (-not ((Names) -contains $name)) 'gone from the project list'
$bad = Post '/gw/code/delete' @{ names = @('..', '.deleting-x', 'C:\Windows') }
Check (@($bad.deleted).Count -eq 0) 'odd names delete nothing'

# Clean up anything a failed run left behind.
$left = @(Names | Where-Object { $_ -like "$stem*" })
if ($left.Count) { [void](Post '/gw/code/delete' @{ names = $left }); Write-Host "  cleaned up: $($left -join ', ')" }
Write-Host $(if ($fail) { "$fail check(s) failed" } else { 'all ok' })
exit [int]($fail -gt 0)
