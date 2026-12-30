# What the JavaScript tests and the measuring kit run on, for every script that starts them:
#   $node = & (Join-Path $PSScriptRoot 'find_node.ps1')      # a path, or nothing when there is none
# Node if installed, else Bun, else the Bun inside Code's gate program (OpenCode's own binary, which is Bun with
# BUN_BE_BUN=1; mode.ps1 runs the gate the same way), so a computer that runs Northstar needs no Node. It is looked for in
# the installed Northstar, never in a test's scratch copy, which has no programs in it. Also says where playwright-core is.
$pw = Join-Path $env:TEMP 'northstar-e2e\node_modules'
if (-not $env:NODE_PATH -and (Test-Path "$pw\playwright-core")) { $env:NODE_PATH = $pw }
$root = try { (. (Join-Path $PSScriptRoot '..\scripts\northstar-config.ps1')).desktopRoot } catch { 'C:\Northstar\Engine' }
$gate = Join-Path $root 'tools\code-gate\northstar-gate.exe'; $hasGate = Test-Path -LiteralPath $gate
if ($hasGate -and -not $env:NORTHSTAR_GATE_EXE) { $env:NORTHSTAR_GATE_EXE = $gate }   # for the tests that start the real gate
foreach ($c in 'node', 'bun') { $x = Get-Command $c -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1; if ($x) { return $x.Source } }
if ($hasGate) { $env:BUN_BE_BUN = '1'; return $gate }
