# Code's wall, for real: sets up the agent user on THIS computer with tools\setup-agent-user.ps1 and tries to break out.
# It makes a Windows user, tasks and folder permissions, so it runs only on a computer that is thrown away afterwards:
# GitHub's (job "Code's wall" in .github\workflows\tests.yml), never as part of run.ps1.
#   powershell -File tests\agent_wall_test.ps1
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { Write-Output 'Runs only on GitHub: it adds a Windows user and changes permissions on every drive.'; exit 2 }
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
$repo = Split-Path -Parent $PSScriptRoot
$ns = 'C:\Northstar'; $eng = "$ns\Engine"
function Run($file) {
    $t = [Diagnostics.Stopwatch]::StartNew()
    $old = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
    $script:out = @(& powershell -NoProfile -ExecutionPolicy Bypass -File $file 2>&1 | ForEach-Object { "$_" }); $script:code = $LASTEXITCODE
    $ErrorActionPreference = $old
    $script:out | ForEach-Object { "    $_" }
    "    (exit $code, $([int]$t.Elapsed.TotalSeconds) s)"
}

# As Install.cmd leaves it just before Code's part: the engine folder, no project yet, no gateway task.
New-Item -ItemType Directory -Force -Path $eng, "$ns\Studio", "$ns\Chats", "$ns\Code" | Out-Null
Copy-Item -Path "$repo\desktop\*" -Destination $eng -Recurse -Force
New-Item -ItemType Directory -Force -Path "$eng\logs", "$eng\secrets", "$eng\config", "$eng\tools\opencode", 'C:\Other stuff\deep' | Out-Null
Set-Content "$eng\secrets\opencode-password.txt" 'not-a-real-one'; Set-Content 'C:\Other stuff\deep\note.txt' 'x'
Copy-Item "$env:SystemRoot\System32\where.exe" "$eng\tools\opencode\opencode.exe"   # only read and started by the test, never used
'== first set-up, no project yet'
Run "$eng\tools\setup-agent-user.ps1"
Check 'every probe passed' ($code -eq 0 -and ($out -match '^RESULT PASS'))
''
if ($fails) { "FAILED: $fails"; exit 1 }
'all passed'
