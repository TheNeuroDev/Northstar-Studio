# One-step installer (scripts\install.ps1, Install.cmd) and the uninstaller's -Root (desktop\tools\uninstall.ps1).
# No admin, no network, changes nothing: the engine picker on real release file lists, the -With names, and both
# scripts' plan mode.   powershell -File tests\install_test.ps1
$ErrorActionPreference = 'Stop'
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
$repo = Split-Path -Parent $PSScriptRoot
$inst = Join-Path $repo 'scripts\install.ps1'
. $inst   # functions only (it stops before doing anything when dot-sourced)
. (Join-Path $repo 'desktop\tools\install-parts.ps1')   # the same: the engine list and how a release is picked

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
# GitHub doesn't say which is the newest: the version the tests install is taken, and it is told.
$v = Get-EngineRelease $L; Check 'GitHub says which is the newest: that one' ($v.rel.tag_name -eq 'b9' -and -not $v.known)
function Get-Json($url) { throw 'no answer from GitHub (curl 22): The requested URL returned error: 403' }
$v = Get-EngineRelease $L; $r = Select-ReleaseAsset $v.rel.assets $L.runtime
Check 'GitHub refuses to say it: the known version, with where its files are, how big they are and their SHA-256' ($v.known -and $v.rel.tag_name -eq $L.known.tag -and -not @($v.main, $r | Where-Object { $_.size -lt 1e7 -or $_.digest -notmatch '^sha256:[0-9a-f]{64}$' -or $_.browser_download_url -ne "https://github.com/ggml-org/llama.cpp/releases/download/$($L.known.tag)/$($_.name)" }).Count); "    $($v.main.name), $($r.name)"
# stable-diffusion.cpp is pinned: newer releases dropped the calls Northstar loads a picked model and upscales with.
$v = Get-EngineRelease $S
Check "stable-diffusion.cpp: always the release Northstar works with, without asking ($($v.rel.tag_name))" (-not $v.known -and $v.rel.tag_name -eq $S.known.tag -and $v.main.size -gt 1e7 -and (Select-ReleaseAsset $v.rel.assets $S.runtime).size -gt 1e7)
Check 'docs\INSTALL.md names the same release' ([IO.File]::ReadAllText((Join-Path $repo 'docs\INSTALL.md')).Contains([string]$S.known.tag))
# The real question, to a server that refuses as GitHub does: 429 with "come back in an hour" must not hold the install up.
if ($env:OS -eq 'Windows_NT') {
    . ([scriptblock]::Create([Management.Automation.Language.Parser]::ParseFile((Join-Path $repo 'desktop\tools\install-parts.ps1'), [ref]$null, [ref]$null).Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Get-Json' }, $true).Extent.Text))
    foreach ($no in '403 Forbidden', '429 Too Many Requests') {
        $srv = New-Object Net.Sockets.TcpListener ([Net.IPAddress]::Loopback), 0; $srv.Start(); $port = $srv.LocalEndpoint.Port
        $ps0 = [PowerShell]::Create().AddScript({ param($srv, $no) while ($true) { try { $c = $srv.AcceptTcpClient(); $st = $c.GetStream(); $b = New-Object byte[] 4096; [void]$st.Read($b, 0, 4096); $o = [Text.Encoding]::ASCII.GetBytes("HTTP/1.1 $no`r`nRetry-After: 3600`r`nContent-Length: 2`r`nConnection: close`r`n`r`n{}"); $st.Write($o, 0, $o.Length); $c.Close() } catch { return } } }).AddArgument($srv).AddArgument($no)
        $null = $ps0.BeginInvoke(); $w = [Diagnostics.Stopwatch]::StartNew(); $said = try { Get-Json "http://127.0.0.1:$port/x"; '' } catch { "$($_.Exception.Message)" }; $srv.Stop()
        Check "refused with $($no): known after $([int]$w.Elapsed.TotalSeconds) s, not in an hour" ($said -match 'no answer from GitHub' -and $w.Elapsed.TotalSeconds -lt 45); "    $said"
    }
}

# The page opens on a gateway that has its rights already and is started once; -GatewayAsAdmin keeps admin.
$src = [IO.File]::ReadAllText($inst)
Check 'the gateway is started once, by setup-no-admin.ps1; only -GatewayAsAdmin keeps or restores admin (-Undo)' ($src -match '\[switch\]\$GatewayAsAdmin' -and $src -match "\`$undo = @\(if \(\`$GatewayAsAdmin\) \{ '-Undo' \}\)" -and ([regex]::Matches($src, 'Run-Script "\$NsDir')).Count -eq 1 -and $src -notmatch "Start-ScheduledTask -TaskName 'Northstar Gateway'")
Check 'the installer asks no question' ($src -notmatch 'Read-Host')
$na = [IO.File]::ReadAllText((Join-Path $repo 'desktop\tools\setup-no-admin.ps1'))
Check 'setup-no-admin.ps1 sets the task to normal rights and restarts and checks the gateway' ($na -match "'Limited'" -and $na -match 'Start-ScheduledTask -TaskName \$GwTask' -and $na -match '/gw/status' -and $na.IndexOf('if ($KeepRunning) { Write-Output') -lt $na.IndexOf('Stop-ScheduledTask'))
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
# The terminal: what it says, and its bar (the same two functions in both files).
$fn = { param($file, $name) $x = [Management.Automation.Language.Parser]::ParseFile((Join-Path $repo $file), [ref]$null, [ref]$null).Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $name }, $true); "$($x.Extent.Text)" }
Check 'both halves of the terminal draw the same bar' (-not @('Get-Bar', 'Show-Bar' | Where-Object { $a = & $fn 'get.ps1' $_; -not $a -or $a -ne (& $fn 'scripts\start-install.ps1' $_) }).Count)
. ([scriptblock]::Create((& $fn 'get.ps1' 'Get-Bar')))
$full = [string][char]0x2588; $bars = @(0, 0.3, 0.5, 0.75, 1, 7 | ForEach-Object { ((Get-Bar $_ 'x').ToCharArray() | Where-Object { "$_" -eq $full }).Count })
Check 'the bar fills bit by bit, and never gets longer' (($bars -join ',') -eq '0,7,12,18,24,24' -and (Get-Bar 0.5 'Checking: 180 of 367 files').EndsWith('] Checking: 180 of 367 files'))
$words = $get + [IO.File]::ReadAllText((Join-Path $repo 'scripts\start-install.ps1')); $told = @([regex]::Matches($words, '(?m)Write-Host (.+)$') | ForEach-Object { $_.Groups[1].Value }) -join "`n"
Check 'the terminal gives no instructions' ($told -match 'files match GitHub''s list' -and $told -notmatch '(?i)click yes|you are done|until you press|Tick the')
Check 'the README offers no ZIP and nothing to unblock' ($readme -notmatch '(?i)download zip|unblock|run anyway')

if ($env:OS -eq 'Windows_NT') {
    $ps = { param([string[]]$x) $o = & powershell -NoProfile -ExecutionPolicy Bypass -File @x 2>&1 | Out-String; @{ out = $o; code = $LASTEXITCODE } }
    $new = "C:\ns-none-$PID"   # a folder that isn't there: a fresh install
    # On a computer with an older Northstar in C:\AI the installer updates that one, whatever -Folder says: these plans ask a copy that looks for it elsewhere.
    $bare = Join-Path $env:TEMP "ns-inst-$([guid]::NewGuid().ToString('N').Substring(0, 8))"; New-Item -ItemType Directory -Force $bare | Out-Null; Copy-Item (Join-Path $repo 'desktop'), (Join-Path $repo 'scripts') $bare -Recurse
    $fresh = "$bare\scripts\install.ps1"; [IO.File]::WriteAllText($fresh, [IO.File]::ReadAllText($inst).Replace('C:\AI', "$new-old"))
    $r = & $ps @($inst, '-Plan', '-With', 'clip,bogus')
    Check 'an unknown part is refused before anything runs' ($r.code -eq 2 -and $r.out -match 'Unknown part: bogus')
    $r = & $ps @($fresh, '-Plan', '-Folder', $new)
    Check 'a fresh install downloads no part: every one waits for a tick, with its size' ($r.code -eq 0 -and $r.out -notmatch 'installed while' -and -not @('llm', 'image', 'voice', 'music', 'clip', 'cad', 'code' | Where-Object { $r.out -notmatch "$_\s+waits for a tick on the page \([\d.]+ GB\)" }).Count)
    if ($r.out -notmatch 'waits for') { $r.out }
    # Over an older Northstar, or one whose removal was stopped half way: its features are there, and nobody has been through setup.
    $was = Join-Path $env:TEMP "ns-was-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
    New-Item -ItemType Directory -Force "$was\Engine\audio\voice\.venv\Scripts", "$was\Engine\audio\speech\.venv\Scripts", "$was\Engine\config" | Out-Null
    New-Item -ItemType Directory -Force "$was\Engine\tools\opencode" | Out-Null
    'gateway.ps1', 'tools\opencode\opencode.exe', 'audio\voice\.venv\Scripts\python.exe', 'audio\speech\.venv\Scripts\python.exe' | ForEach-Object { [IO.File]::WriteAllText("$was\Engine\$_", '') }
    $r = & $ps @($fresh, '-Plan', '-Folder', $was)
    Check 'features of an older Northstar are left as they are until setup is finished: nothing is fetched before Next' ($r.code -eq 0 -and $r.out -match 'voice\s+here from before: waits for a tick' -and $r.out -notmatch 'code\s+(checked|installed)' -and $r.out -notmatch 'while you use the page')
    [IO.File]::WriteAllText("$was\Engine\config\northstar.json", '{ "setupDone": true }'); $r = & $ps @($fresh, '-Plan', '-Folder', $was)
    Check 'with setup finished an update looks after them' ($r.out -match 'voice\s+checked again while you use the page'); if ($r.out -notmatch 'voice\s+checked') { $r.out }
    New-Item -ItemType Directory -Force "$was\Engine\install" | Out-Null; [IO.File]::WriteAllText("$was\Engine\install\voice.json", '{ "state": "old" }'); $r = & $ps @($fresh, '-Plan', '-Folder', $was)
    Check 'but one that was not ticked in setup keeps waiting for a tick' ($r.out -match 'voice\s+here from before: waits for a tick')
    Remove-Item -LiteralPath $was -Recurse -Force
    $r = & $ps @($fresh, '-Plan', '-Folder', $new, '-With', 'none')
    Check '-With none: no part is looked at' ($r.code -eq 0 -and $r.out -match 'llm\s+skipped' -and $r.out -match 'voice\s+skipped')
    $r = & $ps @($fresh, '-Plan', '-Folder', $new, '-With', 'chat,clip,code')
    Check 'plan mode lists every part, the ones asked for too, and changes nothing' ($r.code -eq 0 -and $r.out -match 'Nothing changed \(plan only\)' -and $r.out -match 'llm\s+installed while' -and $r.out -match 'clip\s+installed while' -and $r.out -match 'code\s+installed while' -and $r.out -match 'music\s+waits' -and $r.out -match 'gateway')
    if ($r.code) { $r.out }
    Check 'plan mode says that setup asks about shortcuts' ($r.out -match 'shortcuts\s+asked in setup')
    Check 'plan mode promises only what the task asks for' ($r.out -match "rights\s+the gateway's task asks for normal rights, and what Windows gives it is checked")
    Remove-Item -LiteralPath $bare -Recurse -Force -ErrorAction SilentlyContinue
    $r = & $ps @($inst, '-Plan', '-GatewayAsAdmin')
    Check '-GatewayAsAdmin: the plan says it stays administrator' ($r.code -eq 0 -and $r.out -match 'rights\s+the gateway runs as administrator')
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
    Check 'Install.cmd and Uninstall.cmd run the scripts above, as administrator' ($cmd -match 'start-install' -and [IO.File]::ReadAllText((Join-Path $repo 'scripts\start-install.ps1')) -match 'RunAs' -and $ucmd -match 'desktop\\tools\\uninstall\.ps1' -and $ucmd -match 'RunAs')
} else { '  skip plan-mode runs (not Windows)' }

if ($fails) { "$fails failed"; exit 1 }
'all ok'
exit 0
