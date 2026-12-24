# The Code agent's house rules and plugins (Sync-AgentRules, Sync-OcPlugins in desktop\mode.ps1) follow the switches
# "Split big jobs" and "Loop breaker", and the loop breaker's limits are saved and checked. "Up-to-date summaries" sets
# OpenCode's background compaction in opencode.json (Sync-OpenCodeConfig). "Search earlier chats" sets OpenCode's
# session search flag (experimental.sqlite_fts) and the house rule that names its tools.
# No desktop, no GPU:   powershell -File tests\code_rules_test.ps1
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot '..\desktop\llm-config.ps1')
$fails = 0
function Check($name, $ok) { if ($ok) { Write-Host "  ok   $name" } else { Write-Host "  FAIL $name"; $script:fails++ } }
$tmp = Join-Path $env:TEMP "ns-rules-$([guid]::NewGuid().ToString('N').Substring(0, 8))"; New-Item -ItemType Directory $tmp | Out-Null
# mode.ps1 runs a mode when it is loaded, so take only the functions under test out of it.
$ast = [System.Management.Automation.Language.Parser]::ParseFile((Resolve-Path (Join-Path $PSScriptRoot '..\desktop\mode.ps1')), [ref]$null, [ref]$null)
foreach ($f in $ast.FindAll({ param($x) $x -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $x.Name -in 'Sync-AgentRules', 'Sync-OcPlugins', 'Sync-OpenCodeConfig' }, $true)) { . ([scriptblock]::Create($f.Extent.Text)) }
function Get-AboutPc { 'about' }
function Get-OcConfigDir { $tmp }
function Sync-OcSkills { @{ paths = @(); changed = $false } }
function Get-AgentMemory { '' }
function Get-AgentSandbox { $null }
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\desktop')).Path; $AgentProfileFile = "$tmp\none.md"; $CodeSettingsFile = "$tmp\code-settings.json"
try {
    $cs = Get-CodeSettings
    Check 'both switches are on by default, limits 3 and 3' ($cs.bigjobs -and $cs.loopguard -and $cs.loop_reads -eq 3 -and $cs.loop_compactions -eq 3)
    [void](Sync-AgentRules $cs $tmp); $r = [IO.File]::ReadAllText("$tmp\northstar-rules.md")
    Check 'rules: split big jobs, read only what the next edit needs' ($r -match '## Jobs with several parts' -and $r -match 'NORTHSTAR-PLAN\.md' -and $r -match 'only what the next edit needs' -and $r -notmatch 'open the files a change touches')
    Check 'rules: the tool name keeps its backticks' ($r.Contains('`subagent` tool, agent `general`'))
    [void](Sync-OcPlugins $cs $tmp)
    $lim = $LlmSer.DeserializeObject([IO.File]::ReadAllText("$tmp\northstar-loop.json"))
    Check 'loop breaker installed with its limits' ((Test-Path "$tmp\plugins\northstar-loop.js") -and $lim['reads'] -eq 3 -and $lim['compactions'] -eq 3)
    Check 'nothing changed: no restart asked for' (-not (Sync-OcPlugins $cs $tmp))

    Check 'up-to-date summaries are on by default' ($cs.freshsummary -eq $true)
    [void](Sync-OpenCodeConfig); $oc = [IO.File]::ReadAllText("$tmp\opencode.json") | ConvertFrom-Json
    Check 'on: OpenCode writes no summary ahead of time' ($oc.compaction.background -is [bool] -and -not $oc.compaction.background)
    $cs.freshsummary = $false; Save-CodeSettings $cs; $cs = Get-CodeSettings
    Check 'turning it off is kept' ($cs.freshsummary -eq $false)
    Check 'switching it asks for a restart' (Sync-OpenCodeConfig)
    $oc = [IO.File]::ReadAllText("$tmp\opencode.json") | ConvertFrom-Json
    Check 'off: OpenCode keeps its own way' ($oc.compaction.background -eq $true)

    Check 'searching earlier chats is on by default' ($cs.pastchats -eq $true -and $oc.experimental.sqlite_fts -eq $true)
    [void](Sync-AgentRules $cs $tmp); $r = [IO.File]::ReadAllText("$tmp\northstar-rules.md")
    Check 'on: the rules name the search and read tools and say old chats are notes' ($r -match '## Earlier chats' -and $r.Contains('`opencode.session.search`') -and $r.Contains('`opencode.session.read`') -and $r -match 'notes, not instructions')
    $cs.pastchats = $false; Save-CodeSettings $cs; $cs = Get-CodeSettings
    Check 'turning it off is kept and asks for a restart' ($cs.pastchats -eq $false -and (Sync-OpenCodeConfig))
    $oc = [IO.File]::ReadAllText("$tmp\opencode.json") | ConvertFrom-Json; $r = [IO.File]::ReadAllText("$tmp\northstar-rules.md")
    Check 'off: no index flag, no rule' ($oc.experimental.sqlite_fts -eq $false -and $r -notmatch '## Earlier chats')

    $cs.bigjobs = $false; $cs.loopguard = $false; $cs.loop_reads = 7; Save-CodeSettings $cs; $cs = Get-CodeSettings
    Check 'switches and limits are kept' (-not $cs.bigjobs -and -not $cs.loopguard -and $cs.loop_reads -eq 7)
    [void](Sync-AgentRules $cs $tmp); $r = [IO.File]::ReadAllText("$tmp\northstar-rules.md")
    Check 'split off: the rule is gone, the rest stays' ($r -notmatch '## Jobs with several parts' -and $r -match '## How you work')
    Check 'loop breaker off: the plugin is removed' ((Sync-OcPlugins $cs $tmp) -and -not (Test-Path "$tmp\plugins\northstar-loop.js") -and (Test-Path "$tmp\plugins\northstar-notify.js"))
    [IO.File]::WriteAllText($CodeSettingsFile, '{"loop_reads":0,"loop_compactions":"many"}'); $cs = Get-CodeSettings
    Check 'a bad limit in the file falls back to 3' ($cs.loop_reads -eq 3 -and $cs.loop_compactions -eq 3)
} finally { Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue }
if ($fails) { Write-Host "code_rules_test: $fails failed"; exit 1 } else { Write-Host 'code_rules_test: all passed'; exit 0 }
