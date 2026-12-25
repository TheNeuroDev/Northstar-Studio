# The Code agent's house rules and plugins (Sync-AgentRules, Sync-OcPlugins in desktop\mode.ps1) follow the switches
# "Split big jobs" and "Loop breaker", and the loop breaker's limits are saved and checked. "Up-to-date summaries" sets
# OpenCode's background compaction in opencode.json (Sync-OpenCodeConfig). "Search earlier chats" sets OpenCode's
# session search flag (experimental.sqlite_fts) and the house rule that names its tools.
# Its chooser gets every downloaded model. Private web search (config\search.json) swaps in its own two tools while on.
# No desktop, no GPU:   powershell -File tests\code_rules_test.ps1
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot '..\desktop\llm-config.ps1')
$fails = 0
function Check($name, $ok) { if ($ok) { Write-Host "  ok   $name" } else { Write-Host "  FAIL $name"; $script:fails++ } }
$tmp = Join-Path $env:TEMP "ns-rules-$([guid]::NewGuid().ToString('N').Substring(0, 8))"; New-Item -ItemType Directory $tmp | Out-Null
# mode.ps1 runs a mode when it is loaded, so take only the functions under test out of it.
$ast = [System.Management.Automation.Language.Parser]::ParseFile((Resolve-Path (Join-Path $PSScriptRoot '..\desktop\mode.ps1')), [ref]$null, [ref]$null)
foreach ($f in $ast.FindAll({ param($x) $x -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $x.Name -in 'Sync-AgentRules', 'Sync-OcPlugins', 'Sync-OpenCodeConfig', 'Get-OcModels', 'Sync-OcModels' }, $true)) { . ([scriptblock]::Create($f.Extent.Text)) }
function Get-AboutPc { 'about' }
function Get-OcConfigDir { $tmp }
function Sync-OcSkills { @{ paths = @(); changed = $false } }
function Get-AgentMemory { '' }
function Get-AgentSandbox { $null }
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\desktop')).Path; $LlmPort = 8099; $LlmCfgDir = "$tmp\config"; $LlmModels = "$tmp\models"; $AgentProfileFile = "$tmp\none.md"; $CodeSettingsFile = "$tmp\code-settings.json"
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
    # Web pages: on, but the agent asks before each one (a page can carry instructions; an address can carry data out).
    $wf = { param($o) @($o.permissions | Where-Object { $_.action -eq 'webfetch' }) }
    Check 'web pages: on, and it asks first, by default' ($cs.webfetch -and $cs.webfetch_ask -and @(& $wf $oc).Count -eq 1 -and (& $wf $oc)[0].effect -eq 'ask')
    Check 'on: OpenCode writes no summary ahead of time' ($oc.compaction.background -is [bool] -and -not $oc.compaction.background)
    $cs.freshsummary = $false; Save-CodeSettings $cs; $cs = Get-CodeSettings
    Check 'turning it off is kept' ($cs.freshsummary -eq $false)
    Check 'switching it asks for a restart' (Sync-OpenCodeConfig)
    $oc = [IO.File]::ReadAllText("$tmp\opencode.json") | ConvertFrom-Json
    Check 'off: OpenCode keeps its own way' ($oc.compaction.background -eq $true)
    $cs.webfetch_ask = $false; Save-CodeSettings $cs; $cs = Get-CodeSettings
    Check 'opening pages without asking is kept and asks for a restart' ($cs.webfetch_ask -eq $false -and (Sync-OpenCodeConfig))
    $oc = [IO.File]::ReadAllText("$tmp\opencode.json") | ConvertFrom-Json
    Check 'then pages open without asking' ((& $wf $oc)[0].effect -eq 'allow')
    $cs.webfetch = $false; Save-CodeSettings $cs; [void](Sync-OpenCodeConfig); $oc = [IO.File]::ReadAllText("$tmp\opencode.json") | ConvertFrom-Json
    Check 'web pages off: refused, whatever the ask switch says' ((& $wf $oc)[0].effect -eq 'deny')
    [IO.File]::WriteAllText($CodeSettingsFile, '{"webfetch":true}'); $cs = Get-CodeSettings
    Check 'a settings file from before this switch asks first' ($cs.webfetch -and $cs.webfetch_ask)
    $cs.freshsummary = $false; Save-CodeSettings $cs; [void](Sync-OpenCodeConfig)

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

    # The chooser: one entry per finished model, a split one once, no vision files; changing the model asks for no restart.
    New-Item -ItemType Directory $LlmModels, $LlmCfgDir | Out-Null
    foreach ($n in 'My model A-00001-of-00002.gguf', 'My model A-00002-of-00002.gguf', 'Second-Model-With-Eyes.gguf', 'Second-Model-With-Eyes-mmproj.gguf', 'Half.gguf') { [IO.File]::WriteAllText("$LlmModels\$n", 'x'); if ($n -ne 'Half.gguf') { [IO.File]::WriteAllText("$LlmModels\$n.done", '') } }
    $use = { param($f, $n) [IO.File]::WriteAllText("$LlmCfgDir\code-model.json", (@{ gguf = "$LlmModels\$f"; name = $n; ctx = 65536 } | ConvertTo-Json)) }
    & $use 'My model A-00001-of-00002.gguf' 'Short name'
    [void](Sync-OpenCodeConfig); $oc = [IO.File]::ReadAllText("$tmp\opencode.json") | ConvertFrom-Json; $ms = $oc.providers.northstar.models
    Check 'every finished model is listed once' ((@($ms.PSObject.Properties.Name) -join '|') -eq 'My-model-A|Second-Model-With-Eyes')
    Check "Code's model is the default, under its own name" ($oc.model -eq 'northstar/My-model-A' -and $ms.'My-model-A'.name -eq 'Short name' -and $ms.'My-model-A'.limit.context -eq 65536)
    Check 'only a model with a vision file takes images' (($ms.'Second-Model-With-Eyes'.capabilities.input -join ',') -eq 'text,image' -and ($ms.'My-model-A'.capabilities.input -join ',') -eq 'text')
    Check 'nothing changed: no restart' (-not (Sync-OpenCodeConfig))
    & $use 'Second-Model-With-Eyes.gguf' 'Second'
    Check 'another model: no restart (OpenCode reads the file again)' (-not (Sync-OpenCodeConfig))
    Check 'and it is the default now' (([IO.File]::ReadAllText("$tmp\opencode.json") | ConvertFrom-Json).model -eq 'northstar/Second-Model-With-Eyes')
    Remove-Item "$LlmModels\My model*"; Sync-OcModels; $oc = [IO.File]::ReadAllText("$tmp\opencode.json") | ConvertFrom-Json
    Check 'a deleted model leaves the chooser, the rest of the file stays' (@($oc.providers.northstar.models.PSObject.Properties).Count -eq 1 -and @($oc.policies).Count -ge 7 -and $oc.compaction)
    Check 'and still no restart' (-not (Sync-OpenCodeConfig))
    $cs.webfetch = -not $cs.webfetch; Save-CodeSettings $cs
    Check 'a changed permission still asks for one' (Sync-OpenCodeConfig)
    # Magnitude runs its own model: Code offers that one only, text only (Second-Model-With-Eyes has a vision file).
    [IO.File]::WriteAllText("$LlmCfgDir\northstar.json", '{"llmEngine":"magnitude","magnitude":{"chat":"hf:a/b/Mag-Q4.gguf"}}')
    [void](Sync-OpenCodeConfig); $oc = [IO.File]::ReadAllText("$tmp\opencode.json") | ConvertFrom-Json; $ms = $oc.providers.northstar.models
    Check 'Magnitude: its model is the only one in the chooser, text only' ($oc.model -eq 'northstar/northstar-code' -and (@($ms.PSObject.Properties.Name) -join '|') -eq 'northstar-code' -and $ms.'northstar-code'.name -eq 'Mag-Q4' -and ($ms.'northstar-code'.capabilities.input -join ',') -eq 'text')
    # Private web search (config\search.json): off, nothing above changed. On, OpenCode's own search and page reads are
    # off and Northstar's private tools take their place, asking first while the preview is on.
    $cs = Get-CodeSettings; $cs.websearch = $true; $cs.webfetch = $true; $cs.webfetch_ask = $true; Save-CodeSettings $cs
    [IO.File]::WriteAllText("$LlmCfgDir\search.json", '{"enabled":true}')
    [void](Sync-OpenCodeConfig); $oc = [IO.File]::ReadAllText("$tmp\opencode.json") | ConvertFrom-Json
    $eff = { param($a) @($oc.permissions | Where-Object { $_.action -eq $a })[0].effect }
    Check 'private search on: OpenCode''s own search and page reads are off' ($oc.websearch -eq $false -and (& $eff 'websearch') -eq 'deny' -and (& $eff 'webfetch') -eq 'deny')
    Check 'private search on: web_search and web_fetch ask first' ((& $eff 'web_search') -eq 'ask' -and (& $eff 'web_fetch') -eq 'ask')
    Check 'private search on: its plugin is installed and allowed' ((Test-Path "$tmp\plugins\northstar-search.js") -and @($oc.policies | Where-Object { $_.resource -like '*northstar-search.js' -and $_.effect -eq 'allow' }).Count -eq 1)
    $r = [IO.File]::ReadAllText("$tmp\northstar-rules.md")
    Check 'private search on: the rules name the tools and warn about personal details' ($r.Contains('web_search and web_fetch') -and $r -match 'never put the user''s name')
    [IO.File]::WriteAllText("$LlmCfgDir\search.json", '{"enabled":true,"preview":false}'); $cs.webfetch_ask = $false; $cs.websearch = $false; Save-CodeSettings $cs
    [void](Sync-OpenCodeConfig); $oc = [IO.File]::ReadAllText("$tmp\opencode.json") | ConvertFrom-Json
    Check 'preview off: pages open freely; Code''s web search switch off: web_search refused' ((& $eff 'web_fetch') -eq 'allow' -and (& $eff 'web_search') -eq 'deny')
    [IO.File]::WriteAllText("$LlmCfgDir\search.json", '{"enabled":false}')
    [void](Sync-OpenCodeConfig); $oc = [IO.File]::ReadAllText("$tmp\opencode.json") | ConvertFrom-Json
    Check 'private search off again: no private tools, the plugin is removed' (@($oc.permissions | Where-Object { $_.action -in 'web_search', 'web_fetch' }).Count -eq 0 -and -not (Test-Path "$tmp\plugins\northstar-search.js"))
} finally { Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue }
if ($fails) { Write-Host "code_rules_test: $fails failed"; exit 1 } else { Write-Host 'code_rules_test: all passed'; exit 0 }
