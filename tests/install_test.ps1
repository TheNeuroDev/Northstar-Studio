# One-step installer (scripts\install.ps1, Install.cmd) and the uninstaller's -Root (desktop\tools\uninstall.ps1).
# No admin, no network, changes nothing: the engine picker on real release file lists, the -Skip names, and both
# scripts' plan mode.   powershell -File tests\install_test.ps1
$ErrorActionPreference = 'Stop'
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
$repo = Split-Path -Parent $PSScriptRoot
$inst = Join-Path $repo 'scripts\install.ps1'
. $inst   # functions and the engine list only (it stops before doing anything when dot-sourced)

# Asset names as GitHub lists them (llama.cpp b12939, stable-diffusion.cpp master-920), plus older spellings.
$a = { param([string[]]$n) @($n | ForEach-Object { [pscustomobject]@{ name = $_ } }) }
$llama = & $a 'llama-b12939-bin-win-cpu-x64.zip', 'llama-b12939-bin-win-cuda-13.5-x64.zip', 'llama-b12939-bin-win-cuda-12.4-x64.zip',
    'llama-b12939-bin-win-cuda-13.5-arm64.zip', 'cudart-llama-bin-win-cuda-13.5-x64.zip', 'cudart-llama-bin-win-cuda-12.4-x64.zip',
    'llama-b12939-bin-win-vulkan-x64.zip', 'llama-b12939-bin-ubuntu-x64.zip'
$sd = & $a 'cudart-sd-bin-win-cu12-x64.zip', 'sd-master-2f88688-bin-win-cpu-x64.zip', 'sd-master-2f88688-bin-win-cuda12-x64.zip',
    'sd-master-2f88688-bin-win-rocm-7.14.0-x64.zip', 'sd-master-2f88688-bin-Linux-Ubuntu-24.04-x86_64.zip'
$L = $Engines | Where-Object { $_.dir -eq 'llama.cpp' }; $S = $Engines | Where-Object { $_.dir -eq 'sd' }
Check 'llama.cpp: the CUDA 12 x64 build, not CUDA 13 or arm64' ((Select-ReleaseAsset $llama $L.main).name -eq 'llama-b12939-bin-win-cuda-12.4-x64.zip')
Check 'llama.cpp: its CUDA 12 runtime' ((Select-ReleaseAsset $llama $L.runtime).name -eq 'cudart-llama-bin-win-cuda-12.4-x64.zip')
Check 'stable-diffusion.cpp: the CUDA 12 build' ((Select-ReleaseAsset $sd $S.main).name -eq 'sd-master-2f88688-bin-win-cuda12-x64.zip')
Check 'stable-diffusion.cpp: its CUDA 12 runtime' ((Select-ReleaseAsset $sd $S.runtime).name -eq 'cudart-sd-bin-win-cu12-x64.zip')
Check 'a release without a CUDA 12 build gives nothing (it says so instead of installing another build)' (-not (Select-ReleaseAsset (& $a 'llama-b1-bin-win-cuda-13.5-x64.zip', 'llama-b1-bin-win-cpu-x64.zip') $L.main))

# GitHub's "latest" can be a release without Windows builds (llama.cpp v1.2.0): the newest one that has them is used.
$pages = @{ latest = [pscustomobject]@{ tag_name = 'v1.2.0'; assets = @(& $a 'llama-ui.tar.gz') }
    list = @([pscustomobject]@{ tag_name = 'v1.2.0'; assets = @(& $a 'llama-ui.tar.gz') }, [pscustomobject]@{ tag_name = 'b3'; draft = $true; assets = @(& $a 'llama-b3-bin-win-cuda-12.4-x64.zip') },
        [pscustomobject]@{ tag_name = 'b2'; assets = @($llama) }, [pscustomobject]@{ tag_name = 'b1'; assets = @($llama) }) }
function Get-Json($url) { if ($url -like '*/releases/latest') { return $pages.latest }; return , $pages.list }
$f = Find-Release 'x/y' $L.main
Check 'no Windows build in the latest release: the newest release that has one, no drafts' ($f.rel.tag_name -eq 'b2' -and $f.main.name -eq 'llama-b12939-bin-win-cuda-12.4-x64.zip')
$pages.latest = [pscustomobject]@{ tag_name = 'b9'; assets = @($llama) }
Check 'the latest release has it: that one' ((Find-Release 'x/y' $L.main).rel.tag_name -eq 'b9')
Check 'no release has it: nothing' (-not (Find-Release 'x/y' '^nope$'))
# stable-diffusion.cpp is pinned: newer releases dropped the calls Northstar loads a picked model and upscales with.
function Get-Json($url) { $script:Got = $url; return [pscustomobject]@{ tag_name = $S.tag; assets = @($sd) } }
$f = Find-Release $S.repo $S.main $S.tag
Check "stable-diffusion.cpp: the release Northstar works with, not the newest ($($S.tag))" ($S.tag -and $Got -like "*/leejet/stable-diffusion.cpp/releases/tags/$($S.tag)" -and $f.rel.tag_name -eq $S.tag -and $f.main.name -eq 'sd-master-2f88688-bin-win-cuda12-x64.zip')
Check 'docs\INSTALL.md names the same release' ([IO.File]::ReadAllText((Join-Path $repo 'docs\INSTALL.md')).Contains([string]$S.tag))
Check 'llama.cpp: no pin, the newest' (-not $L.tag)

# The gateway runs without admin rights by default: the last step runs tools\setup-no-admin.ps1, after Code (so the
# agent's tasks exist and your account gets to start them); -GatewayAsAdmin keeps admin (or puts it back with -Undo).
$src = [IO.File]::ReadAllText($inst)
$iRights = $src.IndexOf("Step 'rights'"); $iCode = $src.IndexOf("Step 'code'"); $iSum = $src.IndexOf('# ---- Summary ----')
$rights = if ($iRights -ge 0 -and $iSum -gt $iRights) { $src.Substring($iRights, $iSum - $iRights) } else { '' }
Check 'the rights step comes after Code and before the summary' ($iRights -gt $iCode -and $iCode -gt 0 -and $rights)
Check 'by default it runs setup-no-admin.ps1 (no admin for the gateway)' ($rights -match 'switch \(Run-Script "\$NsDir\\tools\\setup-no-admin\.ps1"\)')
Check '-GatewayAsAdmin is a switch, and only it keeps or restores admin (-Undo)' ($src -match '\[switch\]\$GatewayAsAdmin' -and $rights -match "if \(\`$GatewayAsAdmin\)" -and $rights -match "setup-no-admin\.ps1`" @\('-Undo'\)")
$na = [IO.File]::ReadAllText((Join-Path $repo 'desktop\tools\setup-no-admin.ps1'))
Check 'setup-no-admin.ps1 sets the task to normal rights and restarts and checks the gateway' ($na -match "'Limited'" -and $na -match 'Start-ScheduledTask -TaskName \$GwTask' -and $na -match '/gw/status')
# What it says about the rights comes from the gateway, not from what the task asks for. (The real run: agent_wall_test.ps1.)
. ([scriptblock]::Create(([Management.Automation.Language.Parser]::ParseInput($na, [ref]$null, [ref]$null).Find({ param($x) $x -is [Management.Automation.Language.FunctionDefinitionAst] -and $x.Name -eq 'Get-RightsEnd' }, $true)).Extent.Text))
$Undo = $false; $has = Get-RightsEnd $true; $none = Get-RightsEnd $false; $mute = Get-RightsEnd $null
Check 'setup-no-admin.ps1 says "without admin rights" only when the gateway has none' ($none.code -eq 0 -and $none.text -match '^ok: .*without admin rights' -and $has.code -eq 3 -and $has.text -match 'Windows gave it administrator rights' -and $has.text -notmatch '^ok' -and $mute.code -eq 1)
$Undo = $true
Check '-Undo: the same check the other way round' ((Get-RightsEnd $true).code -eq 0 -and (Get-RightsEnd $false).code -eq 1)

# Without -Folder an update goes to the folder Northstar already runs from.
Check 'the folder comes from the gateway task' ((Get-TaskFolder '-NoProfile -ExecutionPolicy Bypass -File "D:\My-AI\Northstar\Engine\gateway.ps1"') -eq 'D:\My-AI\Northstar' -and (Get-TaskFolder '-File C:\Northstar\Engine\gateway.ps1') -eq 'C:\Northstar')
Check 'an older setup in C:\AI, or no task, gives none' ((Get-TaskFolder '-File "C:\AI\gateway.ps1"') -eq '' -and (Get-TaskFolder '') -eq '')
# The install line (get.ps1; the real thing: get_line_test.ps1, on GitHub).
$readme = [IO.File]::ReadAllText((Join-Path $repo 'README.md')); $get = [IO.File]::ReadAllText((Join-Path $repo 'get.ps1'))
$line = 'irm https://raw.githubusercontent.com/TheNeuroDev/Northstar-Studio/main/get.ps1 | iex'
Check 'README, INSTALL.md and get.ps1 give the same install line' ($readme.Contains($line) -and $get.Contains($line) -and [IO.File]::ReadAllText((Join-Path $repo 'docs\INSTALL.md')).Contains($line))
Check 'the README offers no ZIP and nothing to unblock' ($readme -notmatch '(?i)download zip|unblock|run anyway')

if ($env:OS -eq 'Windows_NT') {
    # Shortcuts of the same name that open something else are kept, and the summary says so instead of "ok".
    $d = Join-Path $env:TEMP "ns-links-$([guid]::NewGuid().ToString('N').Substring(0, 8))"; New-Item -ItemType Directory $d | Out-Null
    try {
        $two = "$d\a.lnk", "$d\b.lnk"; $sh = New-Object -ComObject WScript.Shell
        $r = Add-Shortcuts $two "$d\x.ico"
        Check 'two new shortcuts open this computer''s page' ($r.state -eq 'ok' -and (Test-OurLink $two[0]) -and (Test-OurLink $two[1]) -and $sh.CreateShortcut($two[1]).TargetPath -like '*\explorer.exe')
        $x = $sh.CreateShortcut($two[0]); $x.TargetPath = "$env:WINDIR\explorer.exe"; $x.Arguments = 'https://other.example.ts.net/'; $x.Save()
        $r = Add-Shortcuts $two "$d\x.ico"
        Check 'one that opens another computer''s Northstar is kept and named' ($r.state -eq 'ok' -and $r.note -match 'a\.lnk opens something else and is kept' -and $sh.CreateShortcut($two[0]).Arguments -eq 'https://other.example.ts.net/')
        $x = $sh.CreateShortcut($two[1]); $x.Arguments = 'https://other.example.ts.net/'; $x.Save()
        $r = Add-Shortcuts $two "$d\x.ico"
        Check 'both of them: it says none was made' ($r.state -eq 'kept' -and $r.note -match '^none made: .*a\.lnk and .*b\.lnk open something else')
    } finally { Remove-Item -Recurse -Force $d -ErrorAction SilentlyContinue }
    $ps = { param([string[]]$x) $o = & powershell -NoProfile -ExecutionPolicy Bypass -File @x 2>&1 | Out-String; @{ out = $o; code = $LASTEXITCODE } }
    $r = & $ps @($inst, '-Plan', '-Skip', 'clip,bogus')
    Check 'an unknown part to skip is refused before anything runs' ($r.code -eq 2 -and $r.out -match 'Unknown part to skip: bogus')
    $r = & $ps @($inst, '-Plan', '-Skip', 'clip,code')
    Check 'plan mode lists every part, marks the skipped ones and changes nothing' ($r.code -eq 0 -and $r.out -match 'Nothing changed \(plan only\)' -and $r.out -match 'clip\s+skipped' -and $r.out -match 'code\s+skipped' -and $r.out -match 'gateway')
    if ($r.code) { $r.out }
    Check 'plan mode lists the Desktop and Start menu shortcuts' ($r.out -match 'shortcuts\s+(Desktop and Start menu|none made)')
    Check 'plan mode promises only what the task asks for' ($r.out -match "rights\s+the gateway's task asks for normal rights, and what Windows gives it is checked")
    $r = & $ps @($inst, '-Plan', '-GatewayAsAdmin')
    Check '-GatewayAsAdmin: the plan says it stays administrator' ($r.code -eq 0 -and $r.out -match 'rights\s+the gateway runs as administrator')
    $r = & $ps @($inst, '-Plan', '-NoShortcuts')
    Check '-NoShortcuts skips them' ($r.code -eq 0 -and $r.out -match 'shortcuts\s+skipped')
    # The uninstaller run from a copy (what Manage > Uninstall Northstar does) still finds Northstar through -Root.
    $tmp = Join-Path $env:TEMP "ns-uninst-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
    New-Item -ItemType Directory -Force $tmp | Out-Null
    try {
        Copy-Item (Join-Path $repo 'desktop\tools\uninstall.ps1') $tmp
        $r = & $ps @("$tmp\uninstall.ps1", '-Plan', '-Root', (Join-Path $repo 'desktop'))
        Check 'uninstall -Plan from a copy, with -Root, shows the plan and changes nothing' ($r.code -eq 0 -and $r.out -match 'Northstar uninstall: plan' -and $r.out -match 'Nothing changed \(plan only\)')
        if ($r.code) { $r.out }
    } finally { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }
    # Install.cmd and Uninstall.cmd ask for admin, then run these two scripts.
    $cmd = Get-Content -Raw (Join-Path $repo 'Install.cmd'); $ucmd = Get-Content -Raw (Join-Path $repo 'Uninstall.cmd')
    Check 'Install.cmd and Uninstall.cmd run the scripts above, as administrator' ($cmd -match 'scripts\\install\.ps1' -and $ucmd -match 'desktop\\tools\\uninstall\.ps1' -and $cmd -match 'RunAs' -and $ucmd -match 'RunAs')
} else { '  skip plan-mode runs (not Windows)' }

if ($fails) { "$fails failed"; exit 1 }
'all ok'
exit 0
