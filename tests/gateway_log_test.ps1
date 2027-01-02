# What the gateway writes into its own log (logs\gateway.log): what happened, and never a project's or a file's name or words of yours.
# A scratch copy of the real gateway.ps1 on a spare port (scratch_gateway.ps1), and the two functions that a failed task goes through.
#   powershell -File tests\gateway_log_test.ps1
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'scratch_gateway.ps1')
$fails = 0; function Check($ok, $what, $got = '') { if ($ok) { "  ok   $what" } else { "  FAIL $what  $got"; $script:fails++ } }

'== a failed task'
$tasks = [IO.File]::ReadAllText((Join-Path $PSScriptRoot '..\desktop\gw\tasks.ps1'))
$tree = [System.Management.Automation.Language.Parser]::ParseInput($tasks, [ref]$null, [ref]$null)
foreach ($f in 'Error-Kind', 'Fail-Task') { . ([scriptblock]::Create(($tree.Find({ param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $f }.GetNewClosure(), $true)).Extent.Text)) }
$said = New-Object System.Collections.ArrayList
function Log($m) { [void]$said.Add([string]$m) }
function Energy-Close { }
function Notify { }
# What somebody else said goes in by its kind (Error-Kind); Northstar's own sentences name nothing of yours, so they stay whole (tests\logs_private_test.ps1).
foreach ($c in @(@("CadQuery: NameError: name 'gift_for_anna' is not defined", 'NameError'), @('music generation failed: torch.OutOfMemoryError: a song about Anna', 'OutOfMemoryError'),
        @('HTTP 500 {"error":"a song about Anna"}', 'HTTP 500'), @('The video "Birthday at Annas.mp4" can''t be read', 'the page showed the reason'), @('Out of memory while it made a song about Anna', 'Out of memory'), @('', 'the page showed the reason'))) {
    $said.Clear(); $t = @{ id = 't_1'; kind = 'music'; agent = $null }; Fail-Task $t $c[0] (Error-Kind $c[0])
    Check ($said.Count -eq 1 -and $said[0] -ceq "task t_1 (music) failed: $($c[1])" -and $t.error -ceq $c[0] -and $t.status -eq 'failed') "only its kind: $($c[1])" "$said"
}
$open = @(Get-ChildItem (Join-Path $PSScriptRoot '..\desktop\gw') -Filter *.ps1 | Select-String -Pattern 'Fail-Task \$t\w* .*(\.error\b|\$_|Exception)' | Where-Object { $_.Line -notmatch 'Error-Kind' })
Check (-not $open.Count) 'no place hands on a message it only got' "$($open | ForEach-Object { $_.Line.Trim() })"

'== requests'
$g = $null
try {
    $g = Start-ScratchGateway 'log'
    if (-not $g.up) { throw $g.why }
    function Send($p, [byte[]]$b, $kind = 'application/json') { try { (Invoke-WebRequest -UseBasicParsing -TimeoutSec 60 -Method Post -ContentType $kind -Headers @{ Origin = $g.base } -Body $b "$($g.base)$p").StatusCode } catch { [int]$_.Exception.Response.StatusCode } }
    function Json($o) { [Text.Encoding]::UTF8.GetBytes(($o | ConvertTo-Json -Compress)) }
    $log = { [IO.File]::ReadAllText("$($g.root)\logs\gateway.log") }
    $c = Send '/gw/code/new' (Json @{ name = 'Divorce papers' })
    $u = Send '/gw/code/upload?project=Divorce%20papers&path=letter%20to%20judge.txt' ([Text.Encoding]::UTF8.GetBytes('hello')) 'application/octet-stream'
    $m = @((Invoke-RestMethod -UseBasicParsing -TimeoutSec 30 "$($g.base)/gw/code/tree?project=Divorce%20papers").files | Where-Object { $_.p -eq 'letter to judge.txt' })[0].m
    $s = Send '/gw/code/save' (Json @{ project = 'Divorce papers'; path = 'letter to judge.txt'; text = 'PLANTED words'; m = $m })
    Check ($c -lt 300 -and $u -lt 300 -and $s -lt 300) 'a project, a file in it and a change of that file' "$c $u $s"
    Check ((& $log) -match 'a code file was edited') 'the change is in the log'
    # Nobody can read these: the error goes into the log, with the address.
    $e = Send '/gw/code/save?project=Divorce%20papers&path=C%3A%5CUsers%5CAnna' ([Text.Encoding]::UTF8.GetBytes('{"text": PLANTED words}'))
    Check ((& $log) -match 'error on POST /gw/code/save: The request was not valid JSON') 'an error names the address' "$e"
    $bad = @((& $log) -split "`r?`n" | Where-Object { $_ -match 'Divorce|letter|Anna|PLANTED|%20|\?' })
    Check (-not $bad.Count) 'and nothing of what stood in them is in the log' ($bad -join ' | ')
} catch { Check $false 'the gateway runs' "$_" } finally { Stop-ScratchGateway $g }
if ($fails) { "$fails check(s) failed"; exit 1 }
'all ok'; exit 0
