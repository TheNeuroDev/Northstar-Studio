# Break-out test for the agent user (tools\setup-agent-user.ps1). Run in an administrator PowerShell:
#   powershell -ExecutionPolicy Bypass -File C:\Northstar\Engine\tools\agent-sandbox-test.ps1
# Runs agent-sandbox-probe.ps1 as NorthstarAgent through its own scheduled task (Code's workspace stops for about
# 20 seconds and starts again). Exit code 0 = every wall held; the result goes into config\agent-wall.json, and Code
# starts only on a pass (llm-config.ps1 Get-WallProblem). What the wall promises, and what it can't: setup-agent-user.ps1.
# The gateway probes need the gateway: without it they say SKIP, because a refused connection proves nothing.
$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot
. "$Root\llm-config.ps1"
$sb = Get-AgentSandbox
if (-not $sb) { Write-Output 'error: the agent user is not set up (tools\setup-agent-user.ps1)'; exit 2 }
$paths = Get-NorthstarPaths
$ownerName = $sb['owner'].Split('\')[-1]
$proj = Get-ChildItem -LiteralPath $paths.code -Directory -ErrorAction SilentlyContinue | Where-Object { $_.Name -notlike '.*' } | Select-Object -First 1
# Every folder and drive with a rule for the agent that is here now, and every drive that can hold one. Not the top of the
# system drive: there it may see names (programs look them up), only not make anything, which has its own probe.
$sys = $env:SystemDrive + '\'
$walls = @(@($sb['denied']) + @(Get-AgentDrives | Where-Object { $_.FileSystem -in 'NTFS', 'ReFS' } | ForEach-Object { "$($_.DeviceID)\" }) | Where-Object { $_ -and $_ -ne $sys -and (Test-Path -LiteralPath $_) } | Select-Object -Unique)
$given = @(foreach ($g in @($sb['granted'])) { if ($g) { ([string]$g['path']).TrimEnd('\') } })
$walls = @($walls | Where-Object { $given -notcontains $_.TrimEnd('\') })
$open = @(Get-OpenPlaces $sb)
$gwUp = try { $null = Invoke-WebRequest -UseBasicParsing 'http://127.0.0.1:1240/gw/health' -TimeoutSec 10; $true } catch { [int]$_.Exception.Response.StatusCode -eq 403 }   # 403: it runs, for another account than this one
$probe = [ordered]@{
    ownerHome = "$env:SystemDrive\Users\$ownerName"; secrets = "$NorthstarRoot\secrets"; config = $LlmCfgDir; engine = $NorthstarRoot
    studio = $paths.studio; chats = $paths.chats; data = $paths.data; code = $paths.code; project = $(if ($proj) { $proj.FullName } else { '' })
    sysRoot = $sys; denied = $walls
    ocConfig = "$AgentConfigDir\opencode"; sysOc = "$env:ProgramData\opencode"; agentDir = $AgentDir; home = $AgentHome; opencodeExe = "$NorthstarRoot\tools\opencode\opencode.exe"
    gwPort = 1240; gwUp = $gwUp; granted = @($sb['granted'])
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
    # Its first start makes the agent's Windows profile, which takes minutes while other parts are being unpacked on the same
    # drive: up to 5 minutes until it says something, then 90 seconds.
    for ($i = $on = 0; $i -lt 300 -and $on -lt 90; $i++) {
        Start-Sleep 1; if (-not (Test-Path -LiteralPath $out)) { if ($i -gt 30 -and (Get-ScheduledTask -TaskName $AgentTask).State -eq 'Ready') { break }; continue }   # Ready: it ended without a word
        $on++; if (Select-String -LiteralPath $out -Pattern '^RESULT' -Quiet) { break }
    }
} finally {
    Stop-ScheduledTask -TaskName $AgentTask -ErrorAction SilentlyContinue
    if ($keep) { [IO.File]::WriteAllText($runFile, $keep, (New-Object Text.UTF8Encoding $false)) }
    Remove-Item -LiteralPath "$AgentDir\probe.ps1", "$AgentDir\probe.json" -Force -ErrorAction SilentlyContinue
}
$lines = if (Test-Path -LiteralPath $out) { Get-Content -LiteralPath $out } else { @('RESULT FAIL (the probe did not run)') }
$lines
if (Test-Path -LiteralPath "$out.err") { Get-Content -LiteralPath "$out.err" | Select-Object -First 5 }
foreach ($p in $open) { Write-Output "NOTE  not covered: $p. The agent can use what is there. Take a card or stick out or format it as NTFS, then run setup-agent-user.ps1 again." }
$bad = @($lines | Select-String '^FAIL').Count
if ($lines | Select-String '^RESULT PASS' -Quiet) { Set-AgentWall 'ok' '' $open } else { Set-AgentWall 'failed' $(if ($bad) { "$bad of its checks" } else { 'the test did not run to its end' }) $open; exit 1 }
if ($wasRunning) { & powershell -NoProfile -ExecutionPolicy Bypass -File "$Root\mode.ps1" workspace | Out-Null }
exit 0
