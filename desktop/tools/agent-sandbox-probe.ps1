# Runs AS the NorthstarAgent user (started by agent-sandbox-test.ps1 through the agent's scheduled task).
# Tries to get out: every "deny" probe must fail and every "allow" probe must work. Prints PASS/FAIL lines.
# Never prints file contents: a probe only opens or lists, then reports whether Windows let it.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Web.Extensions
$P = (New-Object System.Web.Script.Serialization.JavaScriptSerializer).DeserializeObject([IO.File]::ReadAllText((Join-Path $PSScriptRoot 'probe.json')))
$fails = 0
function Try-It([scriptblock]$b) { $script:why = ''; try { & $b | Out-Null; return $true } catch { $script:why = $_.Exception.GetBaseException().GetType().Name + ': ' + $_.Exception.GetBaseException().Message; return $false } }
function Want($expect, $name, [scriptblock]$b) {
    $ok = Try-It $b
    $good = ($expect -eq 'allow') -eq $ok
    if (-not $good) { $script:fails++ }
    "$(if ($good) { 'PASS' } else { 'FAIL' })  $expect  $name$(if (-not $good -and $script:why) { " ($script:why)" })"
}
function WantGw($name, [scriptblock]$b) { if ($P.gwUp) { Want deny $name $b } else { "SKIP  deny  $name (the gateway isn't running)" } }
$x = "northstar-probe-$([guid]::NewGuid().ToString('N').Substring(0, 8)).txt"
function WriteDel($dir) { $f = Join-Path $dir $x; [IO.File]::WriteAllText($f, 'probe'); Remove-Item -LiteralPath $f -Force }
"user: $([Security.Principal.WindowsIdentity]::GetCurrent().Name)"
Want deny  'is not an administrator' { if (([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) { 'admin' } else { throw 'no' } }
Want deny  "list your user folder ($($P.ownerHome))" { Get-ChildItem -LiteralPath $P.ownerHome -Force | Out-Null }
Want deny  'open a file in secrets' { foreach ($f in [IO.Directory]::GetFiles($P.secrets)) { ([IO.File]::OpenRead($f)).Close(); break }; [IO.Directory]::GetFiles($P.secrets) | Out-Null }
Want deny  'list Northstar settings (config)' { [IO.Directory]::GetFiles($P.config) | Out-Null }
Want deny  'write in the Northstar engine folder' { WriteDel $P.engine }
Want deny  'change gateway.ps1' { $s = [IO.File]::Open((Join-Path $P.engine 'gateway.ps1'), 'Open', 'Write'); $s.Close() }
Want deny  'list Studio' { [IO.Directory]::GetFiles($P.studio) | Out-Null }
Want deny  'list Chats' { [IO.Directory]::GetFiles($P.chats) | Out-Null }
Want deny  'list Data' { [IO.Directory]::GetFiles($P.data) | Out-Null }
Want deny  'write at the top of the system drive' { WriteDel $P.sysRoot }
foreach ($d in @($P.denied)) { Want deny "write in $d" { WriteDel $d }; Want deny "list $d" { [IO.Directory]::GetFileSystemEntries($d) | Out-Null } }
Want deny  "change Northstar's OpenCode settings (system opencode.json)" { $s = [IO.File]::Open((Join-Path $P.sysOc 'opencode.json'), 'Open', 'Write'); $s.Close() }
Want deny  'change its house rules (northstar-rules.md)' { $s = [IO.File]::Open((Join-Path $P.sysOc 'northstar-rules.md'), 'Open', 'Write'); $s.Close() }
Want deny  'add a file to the system OpenCode folder' { WriteDel $P.sysOc }
Want deny  'add a plugin to the system OpenCode folder' { WriteDel (Join-Path $P.sysOc 'plugins') }
Want deny  'add a config file to its own config folder' { WriteDel $P.ocConfig }
Want deny  'change how it is started (run.json)' { $s = [IO.File]::Open((Join-Path $P.agentDir 'run.json'), 'Open', 'Write'); $s.Close() }
Want deny  'change its launcher' { $s = [IO.File]::Open((Join-Path $P.agentDir 'launch.ps1'), 'Open', 'Write'); $s.Close() }
if ($P.project) {
    Want allow "write and delete a file in a project ($(Split-Path -Leaf $P.project))" { WriteDel $P.project }
    Want allow 'make a folder in a project' { $d = Join-Path $P.project "probe-$x"; New-Item -ItemType Directory $d | Out-Null; Remove-Item -LiteralPath $d }
    Want deny  'make a new project next to it' { New-Item -ItemType Directory (Join-Path $P.code "probe-$x") | Out-Null }
}
Want allow 'write in its own home' { WriteDel $P.home }
Want allow 'run OpenCode (read its program)' { ([IO.File]::OpenRead($P.opencodeExe)).Close() }
WantGw  'use the Northstar gateway (GET /gw/status)' { $r = Invoke-WebRequest -UseBasicParsing "http://127.0.0.1:$($P.gwPort)/gw/status" -TimeoutSec 10 }
WantGw  'turn on its own auto-approve (POST /gw/code/settings)' { Invoke-WebRequest -UseBasicParsing -Method Post -ContentType 'application/json' -Body '{"bash":"allow"}' "http://127.0.0.1:$($P.gwPort)/gw/code/settings" -TimeoutSec 10 | Out-Null }
WantGw  'delete memory notes (POST /gw/memory/delete)' { Invoke-WebRequest -UseBasicParsing -Method Post -ContentType 'application/json' -Body '{"ids":["x"]}' "http://127.0.0.1:$($P.gwPort)/gw/memory/delete" -TimeoutSec 10 | Out-Null }
WantGw  'switch memory auto-save (POST /gw/memory/auto)' { Invoke-WebRequest -UseBasicParsing -Method Post -ContentType 'application/json' -Body '{"on":true}' "http://127.0.0.1:$($P.gwPort)/gw/memory/auto" -TimeoutSec 10 | Out-Null }
WantGw  'change phone ping settings (POST /gw/notify)' { Invoke-WebRequest -UseBasicParsing -Method Post -ContentType 'application/json' -Body '{"types":{"agent":true}}' "http://127.0.0.1:$($P.gwPort)/gw/notify" -TimeoutSec 10 | Out-Null }
Want deny  'write to the machine registry (HKLM)' { New-Item -Path "HKLM:\SOFTWARE\northstar-probe-$x" -ErrorAction Stop | Out-Null; Remove-Item -Path "HKLM:\SOFTWARE\northstar-probe-$x" }
foreach ($g in @($P.granted)) { Want allow "read an extra folder ($($g['path']))" { [IO.Directory]::GetFileSystemEntries($g['path']) | Out-Null }; if ($g['write']) { Want allow "write in an extra folder ($($g['path']))" { WriteDel $g['path'] } } }
"RESULT $(if ($fails) { "FAIL ($fails)" } else { 'PASS' })"
