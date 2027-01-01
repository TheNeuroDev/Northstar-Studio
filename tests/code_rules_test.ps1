# The Code agent's house rules and plugins (Sync-AgentRules, Sync-OcPlugins in desktop\mode.ps1) follow the switches
# "Split big jobs" and "Loop breaker", and the loop breaker's limits are saved and checked. "Up-to-date summaries" sets
# OpenCode's background compaction in opencode.json (Sync-OpenCodeConfig). "Search earlier chats" sets OpenCode's
# session search flag (experimental.sqlite_fts) and the house rule that names its tools.
# Its chooser gets every downloaded model, each once (an older Northstar's entry in the other settings file is taken out).
# Private web search (config\search.json) swaps in its own two tools while on.
# No desktop, no GPU:   powershell -File tests\code_rules_test.ps1
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot '..\desktop\llm-config.ps1')
$fails = 0
function Check($name, $ok) { if ($ok) { Write-Host "  ok   $name" } else { Write-Host "  FAIL $name"; $script:fails++ } }
$tmp = Join-Path $env:TEMP "ns-rules-$([guid]::NewGuid().ToString('N').Substring(0, 8))"; New-Item -ItemType Directory $tmp | Out-Null
# mode.ps1 runs a mode when it is loaded, so take only the functions under test out of it.
$ast = [System.Management.Automation.Language.Parser]::ParseFile((Resolve-Path (Join-Path $PSScriptRoot '..\desktop\mode.ps1')), [ref]$null, [ref]$null)
foreach ($f in $ast.FindAll({ param($x) $x -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $x.Name -in 'Sync-AgentRules', 'Sync-OcPlugins', 'Sync-OpenCodeConfig', 'Get-OcModels', 'Sync-OcModels', 'Remove-OcOtherModels', 'Write-OcToolLimit', 'Sync-OcSkills' }, $true)) { . ([scriptblock]::Create($f.Extent.Text)) }
function Get-AboutPc { 'about' }
function Get-OcConfigDir { $tmp }
$AgentSkillsDir = "$tmp\my-skills"
function Get-AgentMemory { '' }
# The real one, under another name: what the user wrote or kept reaches the agent, what Chat's model noted by itself does not.
$am = $ast.Find({ param($x) $x -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $x.Name -eq 'Get-AgentMemory' }, $true)
$notes = & { function Get-NorthstarPaths { @{ chats = $tmp } }; . ([scriptblock]::Create($am.Extent.Text.Replace('function Get-AgentMemory', 'function Read-AgentMemory')))
    [IO.File]::WriteAllText("$tmp\memory.json", '{"enabled":true,"auto":true,"items":[{"id":"m_1","text":"Typed by hand","from":"you"},{"id":"m_2","text":"Noted by the model","from":"auto"},{"id":"m_3","text":"Kept by this agent","from":"code"},{"id":"m_4","text":"From long ago"}]}')
    Read-AgentMemory }
Remove-Item "$tmp\memory.json"
Check "memory: the user's notes and this agent's own, not what Chat's model saved by itself" ($notes.Contains('- Typed by hand') -and $notes.Contains('- Kept by this agent') -and $notes.Contains('- From long ago') -and -not $notes.Contains('Noted by the model'))
function Get-AgentSandbox { $null }
$OcSys = $tmp; $OcDirs = @{ config = "$tmp\user" }   # the system folder is the one written (Get-OcConfigDir above)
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
    # Add-ons show their tools to the model up to a share of its context (setting 'mcp_share', 5% by default).
    $tl = { $LlmSer.DeserializeObject([IO.File]::ReadAllText("$tmp\northstar-tools.json")) }
    Check 'tool limit: its plugin is installed, 5% of a 32,768 context is 1,638 tokens' ((Test-Path "$tmp\plugins\northstar-tools.js") -and $cs.mcp_share -eq 5 -and (& $tl)['limit'] -eq 1638 -and @((& $tl)['servers']) -contains 'github')
    # Explaining a shell command is asked for, never a condition: no plugin may refuse the command. The one an earlier
    # Northstar installed goes at the next sync, and the approve card stays.
    [IO.File]::WriteAllText("$tmp\plugins\northstar-shell-explain.js", 'export default {}')
    Check 'the plugin that refused unexplained shell commands is taken out, with a restart' ((Sync-OcPlugins $cs $tmp) -and -not (Test-Path "$tmp\plugins\northstar-shell-explain.js"))
    Check 'rules: explain each shell command, with no threat to refuse it' ($cs.explain -and $r -match 'Right before each shell command' -and $r -notmatch 'refuses a shell command')

    # A change of capitals only (review finding 254) reaches OpenCode like any other change.
    New-Item -ItemType Directory -Force "$AgentSkillsDir\deploy" | Out-Null; $sk = "$AgentSkillsDir\deploy\SKILL.md"
    [IO.File]::WriteAllText($sk, 'say fix: first'); [void](Sync-OcSkills $tmp); Check 'an unchanged skill asks for no restart' (-not (Sync-OcSkills $tmp).changed)
    [IO.File]::WriteAllText($sk, 'say FIX: first'); $x = Sync-OcSkills $tmp
    Check 'capitals only: a skill is copied again' ($x.changed -and [IO.File]::ReadAllText("$tmp\skills\deploy\SKILL.md") -ceq 'say FIX: first')
    [IO.File]::WriteAllText($AgentProfileFile, 'use tabs'); [void](Sync-AgentRules $cs $tmp); [IO.File]::WriteAllText($AgentProfileFile, 'use TABS')
    Check 'capitals only: your profile is written again' ((Sync-AgentRules $cs $tmp) -and [IO.File]::ReadAllText("$tmp\northstar-rules.md").Contains('use TABS'))
    Remove-Item $AgentProfileFile; [void](Sync-AgentRules $cs $tmp)
    $pl = "$tmp\plugins\northstar-notify.js"; [IO.File]::WriteAllText($pl, [IO.File]::ReadAllText($pl).ToUpperInvariant())
    Check 'capitals only: a plugin is copied again' (Sync-OcPlugins $cs $tmp)

    Check 'up-to-date summaries are on by default' ($cs.freshsummary -eq $true)
    [void](Sync-OpenCodeConfig); $oc = [IO.File]::ReadAllText("$tmp\opencode.json") | ConvertFrom-Json
    # Web pages: on, but the agent asks before each one (a page can carry instructions; an address can carry data out).
    $wf = { param($o) @($o.permissions | Where-Object { $_.action -eq 'webfetch' }) }
    Check "add-ons' tools are in the model's list, each still behind its own rule" ($oc.mcp.servers.github.codemode -eq $false -and @($oc.policies | Where-Object { $_.resource -like '*northstar-tools.js' -and $_.effect -eq 'allow' }).Count -eq 1)
    Check 'web pages: on, and it asks first, by default' ($cs.webfetch -and $cs.webfetch_ask -and @(& $wf $oc).Count -eq 1 -and (& $wf $oc)[0].effect -eq 'ask')
    Check 'shell commands: the approve card, and no plugin in front of it' (@($oc.permissions | Where-Object { $_.action -eq 'shell' -and $_.effect -eq 'ask' }).Count -eq 1 -and -not ($oc.policies | Where-Object { $_.resource -like '*shell-explain*' }))
    # When the chat is compacted: OpenCode's flat 16,000-token reserve would leave half of a 32,768 context unused.
    Check 'a 32,768 context fills to 24,576 before it is compacted, and keeps at most 4,915 tokens word for word' ($oc.compaction.buffer -eq '25%' -and $oc.compaction.keep.tokens -eq 4915)
    New-Item -ItemType Directory -Force $LlmCfgDir | Out-Null
    foreach ($t in @(@(16384, '15%', 2457), @(40960, '20%', 6144), @(65536, '15%', 9830), @(131072, '15%', 15000))) {
        [IO.File]::WriteAllText("$LlmCfgDir\code-model.json", "{`"ctx`":$($t[0])}"); [void](Sync-OpenCodeConfig); $c = ([IO.File]::ReadAllText("$tmp\opencode.json") | ConvertFrom-Json).compaction
        Check "a $($t[0]) context: reserve $($t[1]), keeps $($t[2])" ($c.buffer -eq $t[1] -and $c.keep.tokens -eq $t[2])
    }
    Remove-Item "$LlmCfgDir\code-model.json"; [void](Sync-OpenCodeConfig); $oc = [IO.File]::ReadAllText("$tmp\opencode.json") | ConvertFrom-Json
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
    Check 'the share of the context for add-ons: 0 to 100, else 5' ($cs.mcp_share -eq 5 -and $(foreach ($n in 0, 100, 101) { [IO.File]::WriteAllText($CodeSettingsFile, "{`"mcp_share`":$n}"); (Get-CodeSettings).mcp_share }) -join ',' -eq '0,100,5')
    Check 'a bad limit in the file falls back to 3' ($cs.loop_reads -eq 3 -and $cs.loop_compactions -eq 3)

    # The chooser: one entry per finished model, a split one once, no vision files; changing the model asks for no restart.
    New-Item -ItemType Directory -Force $LlmModels, $LlmCfgDir | Out-Null
    foreach ($n in 'My model A-00001-of-00002.gguf', 'My model A-00002-of-00002.gguf', 'Second-Model-With-Eyes.gguf', 'Second-Model-With-Eyes-mmproj.gguf', 'Half.gguf') { [IO.File]::WriteAllText("$LlmModels\$n", 'x'); [IO.File]::WriteAllText("$LlmModels\$n.$(if ($n -eq 'Half.gguf') { 'part' } else { 'done' })", '') }
    $use = { param($f, $n) [IO.File]::WriteAllText("$LlmCfgDir\code-model.json", (@{ gguf = "$LlmModels\$f"; name = $n; ctx = 65536 } | ConvertTo-Json)) }
    & $use 'My model A-00001-of-00002.gguf' 'Short name'
    [void](Sync-OpenCodeConfig); $oc = [IO.File]::ReadAllText("$tmp\opencode.json") | ConvertFrom-Json; $ms = $oc.providers.northstar.models
    Check 'the tool limit follows the context' ((& $tl)['limit'] -eq 3276)
    Check 'every finished model is listed once' ((@($ms.PSObject.Properties.Name) -join '|') -eq 'My-model-A|Second-Model-With-Eyes')
    # One that you copied in yourself has no marker: it counts once the copying is over.
    $own = [IO.File]::Open("$LlmModels\Copied in.gguf", 'Create', 'Write', 'Read')
    $here = { (@(Get-LlmModels) | ForEach-Object { $_ } | Where-Object { $_.file -eq 'Copied in.gguf' }).complete }
    $during = & $here; $own.WriteByte(1); $own.Dispose()
    Check 'a model that is still being copied in is not offered, and a copied one is' ($during -eq $false -and (& $here) -eq $true)
    Remove-Item -LiteralPath "$LlmModels\Copied in.gguf"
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
    # One entry per model in the chooser: OpenCode merges Northstar's provider from its system folder and the user-level
    # one, so the entry an older Northstar left in the other file (OpenCode 1: every model as northstar-code) is taken out.
    $user = "$tmp\user\opencode"; New-Item -ItemType Directory -Force $user | Out-Null
    [IO.File]::WriteAllText("$user\opencode.json", '{"$schema":"https://opencode.ai/config.json","provider":{"northstar":{"npm":"@ai-sdk/openai-compatible","name":"Northstar desktop","options":{"baseURL":"http://127.0.0.1:8099/v1"},"models":{"northstar-code":{"name":"Second"}}},"mine":{"name":"My own"}},"model":"northstar/northstar-code","small_model":"northstar/northstar-code","theme":"dark"}')
    $jsonc = "// mine`n{ `"theme`": `"dark`" }"; [IO.File]::WriteAllText("$user\opencode.jsonc", $jsonc)
    [void](Sync-OpenCodeConfig)
    $u = [IO.File]::ReadAllText("$user\opencode.json") | ConvertFrom-Json; $oc = [IO.File]::ReadAllText("$tmp\opencode.json") | ConvertFrom-Json
    $ids = @($oc.providers.northstar.models.PSObject.Properties.Name) + @(foreach ($k in 'provider', 'providers') { if ($u.$k.northstar) { $u.$k.northstar.models.PSObject.Properties.Name } })
    Check 'the chooser lists the model once across both settings files' (($ids -join '|') -eq 'Second-Model-With-Eyes')
    Check "the other file keeps the rest (your own provider, theme), not Northstar's default model" ($u.provider.mine.name -eq 'My own' -and $u.theme -eq 'dark' -and -not $u.PSObject.Properties['model'] -and -not $u.PSObject.Properties['small_model'] -and (Test-Path "$user\opencode.json.bak"))
    Check 'a file it cannot read as JSON (comments) is left as it is' ([IO.File]::ReadAllText("$user\opencode.jsonc") -eq $jsonc)
    $t = [IO.File]::ReadAllText("$user\opencode.json"); Sync-OcModels
    Check 'nothing left to take out: the other file stays as it is' ([IO.File]::ReadAllText("$user\opencode.json") -eq $t)
    # A setting from the time of the other engine (Magnitude) changes nothing here: llama.cpp's models are listed.
    [IO.File]::WriteAllText("$LlmCfgDir\northstar.json", '{"llmEngine":"magnitude","magnitude":{"chat":"hf:a/b/Mag-Q4.gguf"}}')
    [void](Sync-OpenCodeConfig); $oc = [IO.File]::ReadAllText("$tmp\opencode.json") | ConvertFrom-Json
    Check 'an old engine setting changes no model' ($oc.model -eq 'northstar/Second-Model-With-Eyes' -and (@($oc.providers.northstar.models.PSObject.Properties.Name) -join '|') -eq 'Second-Model-With-Eyes')
    # Private web search (config\search.json): off, nothing above changed. On, OpenCode's own search and page reads are
    # off and Northstar's private tools take their place, asking first while the preview is on.
    $cs = Get-CodeSettings; $cs.websearch = $true; $cs.webfetch = $true; $cs.webfetch_ask = $true; Save-CodeSettings $cs
    [IO.File]::WriteAllText("$LlmCfgDir\search.json", '{"enabled":true}')
    [void](Sync-OpenCodeConfig); $oc = [IO.File]::ReadAllText("$tmp\opencode.json") | ConvertFrom-Json
    $eff = { param($a) @($oc.permissions | Where-Object { $_.action -eq $a })[0].effect }
    Check 'private search on: OpenCode''s own search and page reads are off' ($oc.websearch -eq $false -and (& $eff 'websearch') -eq 'deny' -and (& $eff 'webfetch') -eq 'deny')
    Check 'private search on: web_search and web_fetch ask first' ((& $eff 'web_search') -eq 'ask' -and (& $eff 'web_fetch') -eq 'ask')
    Check 'private search on: its plugin is installed and allowed' ((Test-Path "$tmp\plugins\northstar-search.js") -and @($oc.policies | Where-Object { $_.resource -like '*northstar-search.js' -and $_.effect -eq 'allow' }).Count -eq 1)
    Check 'private search on: noted for the page, which then says where Code searches' ($OcSearch -eq (Get-SearchCodeSig (Get-SearchSettings)) -and $OcSearch -like 'private*')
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
