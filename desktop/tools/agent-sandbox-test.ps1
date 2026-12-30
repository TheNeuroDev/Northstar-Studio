# Break-out test for the agent user (tools\setup-agent-user.ps1). Run in an administrator PowerShell:
#   powershell -ExecutionPolicy Bypass -File C:\Northstar\Engine\tools\agent-sandbox-test.ps1
# Runs agent-sandbox-probe.ps1 as NorthstarAgent through its own scheduled task (Code's workspace stops for about
# 20 seconds and starts again). Exit code 0 = every wall held. The gateway probes count only while the gateway runs.
$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot
. "$Root\llm-config.ps1"
$sb = Get-AgentSandbox
if (-not $sb) { Write-Output 'error: the agent user is not set up (tools\setup-agent-user.ps1)'; exit 2 }
$paths = Get-NorthstarPaths
$ownerName = $sb['owner'].Split('\')[-1]
$proj = Get-ChildItem -LiteralPath $paths.code -Directory -ErrorAction SilentlyContinue | Where-Object { $_.Name -notlike '.*' } | Select-Object -First 1
$probe = [ordered]@{
    ownerHome = "$env:SystemDrive\Users\$ownerName"; secrets = "$NorthstarRoot\secrets"; config = $LlmCfgDir; engine = $NorthstarRoot
    studio = $paths.studio; chats = $paths.chats; data = $paths.data; code = $paths.code; project = $(if ($proj) { $proj.FullName } else { '' })
    sysRoot = $env:SystemDrive + '\'; denied = @($sb['denied'] | Where-Object { $_ -and (@($sb['undenied']) -notcontains $_) } | Select-Object -First 4)
    ocConfig = "$AgentConfigDir\opencode"; sysOc = "$env:ProgramData\opencode"; agentDir = $AgentDir; home = $AgentHome; opencodeExe = "$NorthstarRoot\tools\opencode\opencode.exe"
    gwPort = 1240; granted = @($sb['granted'])
}
$wasRunning = [bool](Get-Process opencode -ErrorAction SilentlyContinue)
Copy-Item -LiteralPath "$PSScriptRoot\agent-sandbox-probe.ps1" "$AgentDir\probe.ps1" -Force
[IO.File]::WriteAllText("$AgentDir\probe.json", ($probe | ConvertTo-Json -Depth 5), (New-Object Text.UTF8Encoding $false))
$runFile = "$AgentDir\run.json"; $keep = if (Test-Path -LiteralPath $runFile) { [IO.File]::ReadAllText($runFile) } else { $null }
$out = "$AgentHome\sandbox-test.txt"; Remove-Item -LiteralPath $out, "$out.err" -Force -ErrorAction SilentlyContinue
$run = [ordered]@{ exe = 'powershell.exe'; args = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "$AgentDir\probe.ps1"); cwd = $AgentHome; log = $out; env = @{} }
Stop-ScheduledTask -TaskName $AgentTask -ErrorAction SilentlyContinue
Get-Process opencode -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
try {
    [IO.File]::WriteAllText($runFile, ($run | ConvertTo-Json -Depth 5), (New-Object Text.UTF8Encoding $false))
    Start-ScheduledTask -TaskName $AgentTask
    for ($i = 0; $i -lt 90; $i++) { Start-Sleep 1; if ((Test-Path -LiteralPath $out) -and (Select-String -LiteralPath $out -Pattern '^RESULT' -Quiet)) { break } }
} finally {
    Stop-ScheduledTask -TaskName $AgentTask -ErrorAction SilentlyContinue
    if ($keep) { [IO.File]::WriteAllText($runFile, $keep, (New-Object Text.UTF8Encoding $false)) }
    Remove-Item -LiteralPath "$AgentDir\probe.ps1", "$AgentDir\probe.json" -Force -ErrorAction SilentlyContinue
    if ($wasRunning) { & powershell -NoProfile -ExecutionPolicy Bypass -File "$Root\mode.ps1" workspace | Out-Null }
}
$lines = if (Test-Path -LiteralPath $out) { Get-Content -LiteralPath $out } else { @('RESULT FAIL (the probe did not run)') }
$lines
if (Test-Path -LiteralPath "$out.err") { Get-Content -LiteralPath "$out.err" | Select-Object -First 5 }
if (($lines | Select-String '^RESULT PASS' -Quiet)) { exit 0 } else { exit 1 }
