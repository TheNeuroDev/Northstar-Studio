# Code doesn't start without a wall that held (llm-config.ps1 Get-WallProblem, mode.ps1 Assert-Wall): which states let it
# start, what it says otherwise, and the real mode.ps1 refusing before it starts anything. No desktop, no GPU, no admin.
# The wall itself is tried for real on GitHub: agent_wall_test.ps1.   powershell -File tests\agent_wall_state_test.ps1
$ErrorActionPreference = 'Stop'
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
$desk = Join-Path (Split-Path -Parent $PSScriptRoot) 'desktop'
$tmp = Join-Path ([IO.Path]::GetTempPath()) "ns-wall-$([guid]::NewGuid().ToString('N').Substring(0, 8))"; $root = Join-Path $tmp 'Engine'
$ps = (Get-Process -Id $PID).Path
try {
    New-Item -ItemType Directory -Force $tmp | Out-Null
    Copy-Item -LiteralPath $desk -Destination $root -Recurse
    Get-ChildItem -LiteralPath (Join-Path $root 'config') -Filter '*.json' | Remove-Item
    [IO.File]::WriteAllText("$root/config/paths.json", (@{ code = "$tmp/Code"; studio = "$tmp/Studio"; chats = "$tmp/Chats" } | ConvertTo-Json))
    New-Item -ItemType Directory -Force "$root/tools/opencode", "$root/logs", "$root/secrets" | Out-Null
    [IO.File]::WriteAllText("$root/tools/opencode/opencode.exe", 'not a program: nothing may get as far as starting it')
    . "$root/llm-config.ps1"
    $on = @{ fence = $true }; $off = @{ fence = $false }

    Check 'never set up by this version: Code works as before' ((Get-WallProblem $on) -eq '')
    Set-AgentWall 'unfinished' 'its set-up stopped half way'
    Check 'a set-up that stopped half way: Code is off, and it says why and what to do' ((Get-WallProblem $on) -match 'never finished \(its set-up stopped half way\).*install line')
    Set-AgentWall 'failed' '2 of its checks' @('E:\ (exFAT)')
    Check 'a failed test: Code is off' ((Get-WallProblem $on) -match 'failed its test \(2 of its checks\)')
    Check 'with the fence switched off (the agent runs as you) there is no wall to wait for' ((Get-WallProblem $off) -eq '')
    Check 'the drives it cannot cover are kept as a list' (@((Get-AgentWall)['open']).Count -eq 1 -and @((Get-AgentWall)['open'])[0] -eq 'E:\ (exFAT)')
    foreach ($m in 'workspace', 'code') {
        $o = (& $ps -NoProfile -ExecutionPolicy Bypass -File "$root/mode.ps1" $m 2>&1 | Out-String)
        Check "mode.ps1 $m refuses, before it starts a model or writes a key" ($LASTEXITCODE -eq 1 -and $o -match '^error: Code is off because' -and -not (Test-Path "$root/secrets/opencode-server-key.txt") -and -not (Test-Path "$root/logs/opencode-launch.txt"))
        if ($o -notmatch 'Code is off because') { "       $($o.Trim())" }
    }
    [IO.File]::WriteAllText($AgentWallFile, '{ broken')
    Check "a file that can't be read counts as unfinished" ((Get-WallProblem $on) -match "never finished \(config\\agent-wall\.json can't be read\)")
    Set-AgentWall 'ok'
    Check 'a wall that held: Code may start' ((Get-WallProblem $on) -eq '' -and @((Get-AgentWall)['open']).Count -eq 0)

    # The set-up says 'unfinished' before its first change, and only a full pass of the break-out test says 'ok'.
    $setup = [IO.File]::ReadAllText("$root/tools/setup-agent-user.ps1"); $test = [IO.File]::ReadAllText("$root/tools/agent-sandbox-test.ps1")
    Check 'the set-up switches Code off before it changes anything' ($setup.IndexOf("Set-AgentWall 'unfinished'") -gt 0 -and $setup.IndexOf("Set-AgentWall 'unfinished'") -lt $setup.IndexOf('New-LocalUser') -and $setup -notmatch "Set-AgentWall 'ok'")
    Check "only the break-out test says 'ok', on a pass" ([regex]::Matches($test, "Set-AgentWall 'ok'").Count -eq 1 -and $test -match "\^RESULT PASS' -Quiet\) \{ Set-AgentWall 'ok'")
} finally { Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue }
if ($fails) { Write-Host "agent_wall_state_test: $fails failed"; exit 1 } else { Write-Host 'agent_wall_state_test: all passed'; exit 0 }
