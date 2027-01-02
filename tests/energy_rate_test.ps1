# Electricity price file (desktop\gw\energy.ps1, Load-Rate): an older file with a supply and a delivery price becomes one
# price (their sum), a newer file keeps its price, its on/off switch and what to count, a wrong "count" falls back to
# work only, and a broken file is left alone. No desktop, no GPU: temp files only.
#   powershell -ExecutionPolicy Bypass -File tests\energy_rate_test.ps1
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Web.Extensions
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
$Json = New-Object System.Web.Script.Serialization.JavaScriptSerializer
$Utf8 = New-Object System.Text.UTF8Encoding $false
function Log($m) {}

# Only $RateDefaults and Load-Rate come from energy.ps1 itself: the rest of that file starts the power sampler.
$src = [IO.File]::ReadAllText((Join-Path $PSScriptRoot '..\desktop\gw\energy.ps1'), [Text.Encoding]::UTF8)
$ast = [Management.Automation.Language.Parser]::ParseInput($src, [ref]$null, [ref]$null)
$defs = $ast.Find({ param($n) $n -is [Management.Automation.Language.AssignmentStatementAst] -and $n.Left.Extent.Text -eq '$RateDefaults' }, $false)
$fn = $ast.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Load-Rate' }, $false)
. ([ScriptBlock]::Create($defs.Extent.Text + "`n" + $fn.Extent.Text))

foreach ($n in 'Load-Energy', 'Save-Energy') { . ([ScriptBlock]::Create($ast.Find({ param($x) $x -is [Management.Automation.Language.FunctionDefinitionAst] -and $x.Name -eq $n }.GetNewClosure(), $false).Extent.Text)) }

$tmp = Join-Path $env:TEMP "ns-rate-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
New-Item -ItemType Directory $tmp | Out-Null
$RateFile = Join-Path $tmp 'electricity.json'
function Put($text) { [IO.File]::WriteAllText($RateFile, $text, $Utf8) }
function Saved { return $Json.DeserializeObject([IO.File]::ReadAllText($RateFile, $Utf8)) }
try {
    # The cost list (energy\ledger.json) while another program has it: nothing from before is written over, and nothing new is lost.
    $EnergyFile = Join-Path $tmp 'ledger.json'; [IO.File]::WriteAllText($EnergyFile, '{"v":1,"items":{"job:a":{"key":"job:a","kind":"image","wh":2,"end":1}},"days":{"2026-12-01":{"wh":2,"idle":0,"jobs":2,"image":2}}}', $Utf8)
    $Energy = @{ items = @{}; days = @{} }; $h = [IO.File]::Open($EnergyFile, 'Open', 'Read', 'None')
    $Energy.loaded = Load-Energy; $Energy.items['job:b'] = @{ key = 'job:b'; kind = 'image'; wh = 1.0; end = 9 }; $Energy.days['2026-12-01'] = @{ wh = 1.0; idle = 0.0; jobs = 1.0; image = 1.0 }; Save-Energy
    $h.Dispose(); $kept = $Json.DeserializeObject([IO.File]::ReadAllText($EnergyFile, $Utf8)); Check 'a cost list that is in use is left as it is' (-not $Energy.loaded -and $kept['items'].Count -eq 1)
    Save-Energy; $f = $Json.DeserializeObject([IO.File]::ReadAllText($EnergyFile, $Utf8)); Check 'and gets what was counted meanwhile once it is free' ([double]$f['days']['2026-12-01']['image'] -eq 3 -and $f['items'].Count -eq 2)
    [IO.File]::WriteAllText($EnergyFile, '{"v":1,"da', $Utf8); $Energy = @{ items = @{}; days = @{} }; $Energy.loaded = Load-Energy; Check 'one that is damaged is kept beside the new one' ($Energy.loaded -and (Test-Path "$EnergyFile.bad"))

    Put '{"utility":"Test utility","supply_c":15.5,"delivery_c":10.25,"supply_note":"x","delivery_note":"y"}'
    $r = Load-Rate; $f = Saved
    Check 'an older file: supply + delivery become one price' ([double]$r['price_c'] -eq 25.75 -and [double]$f['price_c'] -eq 25.75)
    Check 'an older file: the two old prices are gone, the utility stays' (-not $r.Contains('supply_c') -and -not $f.ContainsKey('delivery_c') -and -not $f.ContainsKey('supply_note') -and $f['utility'] -eq 'Test utility')
    Check 'an older file: cost tracking on, counting work only' ($r['enabled'] -eq $true -and $r['count'] -eq 'work')

    $text = '{"price_c":18,"enabled":false,"count":"all"}'; Put $text
    $r = Load-Rate
    Check 'a newer file keeps its price, off switch and count' ([double]$r['price_c'] -eq 18 -and $r['enabled'] -eq $false -and $r['count'] -eq 'all')
    Check 'a newer file is not rewritten' ([IO.File]::ReadAllText($RateFile, $Utf8) -eq $text)

    Put '{"price_c":18,"count":"sometimes"}'
    Check 'a wrong count falls back to work only' ((Load-Rate)['count'] -eq 'work')

    Remove-Item $RateFile
    $r = Load-Rate
    Check 'no file: the default price, and the file is written' ([double]$r['price_c'] -eq 25 -and (Test-Path $RateFile) -and [double](Saved)['price_c'] -eq 25)

    Put '{ not json'
    $r = Load-Rate
    Check 'a broken file: defaults, and the file is left alone' ([double]$r['price_c'] -eq 25 -and [IO.File]::ReadAllText($RateFile, $Utf8) -eq '{ not json')
} finally { Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue }
if ($fails) { "$fails failed"; exit 1 } else { 'all ok' }
