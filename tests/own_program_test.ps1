# Only Northstar's own llama-server, sd-server and opencode are counted or ended (Get-OwnProcess in desktop\llm-config.ps1). Made-up
# processes, nothing is started or stopped.   powershell -File tests\own_program_test.ps1
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot; $script:bad = 0
function Check($what, $ok, $got = '') { if ($ok) { "  ok   $what" } else { "  FAIL $what   $got"; $script:bad++ } }
$ast = [Management.Automation.Language.Parser]::ParseFile("$repo\desktop\llm-config.ps1", [ref]$null, [ref]$null)
Invoke-Expression $ast.Find({ param($x) $x -is [Management.Automation.Language.FunctionDefinitionAst] -and $x.Name -eq 'Get-OwnProcess' }, $true).Extent.Text
$NorthstarHomes = @('C:\Northstar [new]\Engine\'); $server = 'C:\Northstar [new]\Engine\llama.cpp\llama-server.exe'
function Get-LlmCfg($r) { @{ server = $server } }; function Get-LlmState { @{ pid = 7 } }; function Get-Process($n) { $script:procs }
function P($id, $path) { [pscustomobject]@{ Id = $id; Path = $path } }
function Own($name = 'llama-server') { (@(Get-OwnProcess $name) | ForEach-Object { $_.Id }) -join ',' }
$procs = @((P 1 $server), (P 2 'D:\mine\llama-server.exe'), (P 3 $null), (P 7 'E:\else\llama-server.exe'))
Check 'ours, one that Windows does not name and the one that mode.ps1 started; not yours' ((Own) -eq '1,3,7') (Own)
$procs = @((P 4 'D:\builds\b13368\llama-server.exe'), (P 5 'D:\builds\other\llama-server.exe'))
foreach ($server in 'D:\builds\b13368\llama-server.exe', 'D:/builds/b13368/llama-server.exe', 'D:\builds\new\..\b13368\llama-server.exe', 'd:\BUILDS\b13368\llama-server.exe') { Check "the one from the settings, written as $server" ((Own) -eq '4') (Own) }
$server = ''; Check 'no "server" in the settings' ((Own) -eq '') (Own)
$procs = @((P 8 'C:\Northstar [new]\Engine\sd\sd-server.exe'), (P 9 'C:\Northstar [new]\Engine2\sd-server.exe')); Check 'sd-server, and a folder whose name only begins the same' ((Own 'sd-server') -eq '8') (Own 'sd-server')
# No script ends one of these by its name alone.
$byName = @(Get-ChildItem "$repo\desktop", "$repo\scripts" -Recurse -Include *.ps1 | Select-String -Pattern "(Get-Process|Stop-Process)[^|]*(opencode|llama-server|sd-server)|taskkill[^|]*(opencode|llama-server|sd-server)" | ForEach-Object { "$($_.Filename):$($_.LineNumber) $($_.Line.Trim())" })
Check 'no script looks for them by name alone' (-not $byName.Count) ($byName -join "`n")
if ($bad) { "$bad failed"; exit 1 } else { 'all ok' }
