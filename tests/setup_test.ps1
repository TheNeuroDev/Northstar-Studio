# Welcome screen, gateway side (desktop\gw\setup.ps1 + the download-and-use part of gw\models.ps1): when it opens by
# itself, what each setting writes, what is refused, and that a finished download becomes Chat's / Code's model.
# No desktop, no GPU, no network: fake files in a temp folder.   powershell -File tests\setup_test.ps1
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Web.Extensions
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
$tmp = Join-Path $env:TEMP "ns-setup-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
$models = Join-Path $tmp 'models'; $cfgDir = Join-Path $tmp 'config'
New-Item -ItemType Directory $models | Out-Null
$desk = Join-Path (Split-Path -Parent $PSScriptRoot) 'desktop'
. "$desk\llm-config.ps1"
$LlmCfgDir = $cfgDir; $LlmModels = $models; $Root = $tmp; $NorthstarRoot = $tmp; $Smi = $null
$Utf8 = New-Object Text.UTF8Encoding($false); $ModelCache = @{ at = [DateTime]::MinValue; value = $null }
$Profiles = @{}; $NorthstarCfg = @{}; $Tasks = @{}
$Brand = [ordered]@{ appName = 'Northstar'; shortName = 'Northstar'; slug = 'northstar'; accent = ''; density = '' }
function Log($m) {}
. "$desk\gw\models.ps1"
function Update-OcModels {}   # would start mode.ps1
New-Item -ItemType Directory "$tmp\tools" | Out-Null; Copy-Item "$desk\tools\shortcuts.ps1" "$tmp\tools"; $Port = 1240
. "$desk\gw\setup.ps1"; . "$desk\tools\install-state.ps1"
function Get-LinkDirs { @{ desktop = "$tmp\Desktop"; start = "$tmp\Programs" } }; $script:owner = $true; function Test-OwnerHere($req) { $script:owner }
$script:old = @(); function Install-Old($k) { $k -in $script:old }; function Install-Pending($k) { '' }; function Install-CanRunCode { $false }; function Set-InstallPart {}; function Read-Install {}   # gw\install.ps1: nothing is being installed
# What the gateway gives the route: the request body in, the answer out.
$script:body = @{}; $script:code = 0; $script:answer = $null; $script:work = $null
function Read-Json($ctx) { return $script:body }
function Send-Json($ctx, [int]$code, $obj) { $script:code = $code; $script:answer = $obj }
function Start-Work($script, $params) { $script:work = $params }
function Get-FreeBytes($path) { return [long]5GB }
function Installed { return @{ voice = $false; music = $false; clip = $false; code = $true } }
function Post($o) { $script:body = $o; [void](Handle-Setup $null 'POST' '/gw/setup'); return $script:code }
function Cfg { return $LlmSer.DeserializeObject([IO.File]::ReadAllText("$cfgDir\northstar.json")) }

try {
    Check 'nothing set up = first start' (Test-FirstStart)
    Check 'no start page picked = Studio' ((Get-StartView) -eq 'studio')
    $NorthstarCfg = @{ startView = '' }; Check 'Where I left off is kept as empty' ((Get-StartView) -eq ''); $NorthstarCfg = @{}
    $Profiles = @{ a = 1 }; Check 'an image model means it is set up' (-not (Test-FirstStart)); $Profiles = @{}

    # Icons on the Desktop and in the Start menu: only what was asked for, and never in place of someone else's.
    $ask = { param($m, $b) $script:body = $b; [void](Handle-Shortcuts $null $m); $script:answer }; $sh = New-Object -ComObject WScript.Shell; $ours = "$tmp\Desktop\Northstar.lnk"; $start = "$tmp\Programs\Northstar.lnk"
    $r = & $ask 'GET'; Check 'no icon is there before the question, and it was not asked' ($r.here -and -not $r.asked -and -not $r.desktop -and -not $r.start -and -not $r.taken)
    $r = & $ask 'POST' @{ desktop = $true; start = $false }
    Check 'Desktop only: that icon opens this computer''s page, with the star, and there is none in the Start menu' ($r.desktop -and -not $r.start -and $r.asked -and (Cfg)['iconsAsked'] -eq $true -and $sh.CreateShortcut($ours).TargetPath -like '*\explorer.exe' -and $sh.CreateShortcut($ours).Arguments -eq 'http://127.0.0.1:1240/' -and $sh.CreateShortcut($ours).IconLocation -like '*northstar.ico,0' -and -not (Test-Path $start))
    $r = & $ask 'POST' @{ desktop = $false; start = $true }; Check 'changed later: the one goes, the other comes' (-not $r.desktop -and $r.start -and -not (Test-Path $ours) -and (Test-Path $start))
    $x = $sh.CreateShortcut($ours); $x.TargetPath = "$env:WINDIR\explorer.exe"; $x.Arguments = 'https://other.example.ts.net/'; $x.Save()
    $r = & $ask 'POST' @{ desktop = $true }; $mine = "$tmp\Desktop\Northstar on this computer.lnk"
    Check 'a "Northstar" that opens another computer''s stays, and this one''s goes beside it under its own name' ($r.desktop -and $r.taken -and $r.start -and $sh.CreateShortcut($ours).Arguments -eq 'https://other.example.ts.net/' -and $sh.CreateShortcut($mine).Arguments -eq 'http://127.0.0.1:1240/')
    $r = & $ask 'POST' @{ desktop = $false }; Check 'off takes away only its own' (-not $r.desktop -and (Test-Path $ours) -and -not (Test-Path $mine))
    [void](& $ask 'POST' @{ desktop = 'yes' }); $bad = $script:code; [void](& $ask 'POST' @{}); Check 'anything but true or false is refused' ($bad -eq 400 -and $script:code -eq 400)
    $script:owner = $false; [void](& $ask 'POST' @{ desktop = $true }); $no = $script:code; $r = & $ask 'GET'; Check 'a phone can''t add one, and isn''t asked' ($no -eq 403 -and -not $r.here -and -not (Test-Path $mine)); $script:owner = $true
    Remove-Item "$cfgDir\northstar.json"; $NorthstarCfg = @{}; $script:NorthstarCfg = @{}

    [void](Handle-Setup $null 'GET' '/gw/setup'); $o = $script:work[1]
    Check 'the screen does not wait for the sizes of the parts' ($null -eq $script:work[3])
    [void](Handle-Setup @{ Request = @{ Url = [uri]'http://x/gw/setup?sizes=1' } } 'GET' '/gw/setup'); Check 'and can ask for them' ($script:work[3].Contains('music')); $o = $script:work[1]
    Check 'the answer has the checks and the settings' ($o.first -and $o.checks.Count -eq 7 -and $o.cpu_moe -eq -1 -and $o.free -eq 5GB)
    $json = ''; try { $json = (New-Object System.Web.Script.Serialization.JavaScriptSerializer).Serialize($o) } catch { "  $_" }
    Check 'and it can be sent as JSON' ($json -match '"key":"code"' -and $json -match '"ok":true')

    # Which version this is, from either file, whichever came last.
    Check 'no version file: nothing is claimed' ((Get-Version) -eq '')
    [IO.File]::WriteAllText("$tmp\VERSION", '$Format:%h %D$'); Check 'nor from a file GitHub has not filled in' ((Get-Version) -eq '')
    [IO.File]::WriteAllText("$tmp\VERSION", 'abc1234 HEAD -> main, tag: v1.0.0'); Check 'a release says its number' ((Get-Version) -eq 'v1.0.0 (abc1234)')
    [IO.File]::WriteAllText("$tmp\VERSION", 'abc1234 '); Check 'any other download its commit' ((Get-Version) -eq 'abc1234')
    [IO.File]::WriteAllText("$tmp\DEPLOYED.txt", "commit 9f8e7d6 on main`r`ndeployed 2026-01-01"); (Get-Item "$tmp\DEPLOYED.txt").LastWriteTime = (Get-Date).AddMinutes(1); Check 'a later deploy its own' ((Get-Version) -eq '9f8e7d6')

    # Code's program is there but its wall didn't hold (gw\engines.ps1 Installed): not "Engine installed", and it says why.
    $InstalledCache = @{ wall = "Code is off because the agent's wall failed its test." }
    function Installed { return @{ voice = $false; music = $false; clip = $false; code = $false } }
    $all = Setup-Checks; $c = @($all | Where-Object { $_.key -eq 'code' })[0]; Check "a wall that didn't hold: setup doesn't call Code installed, and says why" (-not $c.ok -and $c.off -match 'wall failed its test')
    function Installed { return @{ voice = $false; music = $false; clip = $false; code = $true } }; $InstalledCache = @{ wall = '' }
    $v = { @(Setup-Checks | Where-Object { $_.key -eq 'code' })[0].ok }; $b4 = & $v; $script:old = @('code'); $af = & $v; $script:old = @(); Check 'files of an older Northstar that nobody has asked for count as not added' ($b4 -eq $true -and $af -eq $false); "    $b4, $af"

    # northstar.json keeps what it had.
    New-Item -ItemType Directory -Force $cfgDir | Out-Null
    [IO.File]::WriteAllText("$cfgDir\northstar.json", '{"publicHost":"pc.example.ts.net","brand":{"slug":"mine"}}'); $NorthstarCfg = Get-NorthstarCfg
    Check 'name, color and start page are saved' ((Post @{ appName = ' My Studio '; accent = '#3b9dff'; startView = 'chat' }) -eq 200)
    $c = Cfg; Check 'next to what was there' ($c['publicHost'] -eq 'pc.example.ts.net' -and $c['brand']['slug'] -eq 'mine' -and $c['brand']['appName'] -eq 'My Studio' -and $c['brand']['accent'] -eq '#3b9dff' -and $c['startView'] -eq 'chat')
    Check 'and apply without a restart' ($Brand.appName -eq 'My Studio' -and $Brand.accent -eq '#3b9dff' -and $NorthstarCfg['startView'] -eq 'chat')
    Check 'a size is saved and applies' ((Post @{ density = 'tight' }) -eq 200 -and (Cfg)['brand']['density'] -eq 'tight' -and $Brand.density -eq 'tight')
    [void](Post @{ density = '' }); Check 'spacious (the default) comes back' ((Cfg)['brand']['density'] -eq '' -and $Brand.density -eq '')
    [void](Post @{ accent = '' }); Check 'the built-in colors come back' ((Cfg)['brand']['accent'] -eq '' -and $Brand.accent -eq '' -and $Brand.appName -eq 'My Studio')
    foreach ($bad in @{ appName = '<b>' }, @{ appName = '' }, @{ accent = 'red;}' }, @{ density = 'huge' }, @{ startView = 'x' }, @{ ctx = 5 }, @{ ctx = 'lots' }, @{ cpu_moe = -2 }) {
        Check "refused: $($bad.Keys) = $($bad.Values)" ((Post $bad) -eq 400)
    }
    [IO.File]::WriteAllText("$cfgDir\northstar.json", '{broken'); Check 'an unreadable northstar.json is not overwritten' ((Post @{ done = $true }) -eq 409 -and [IO.File]::ReadAllText("$cfgDir\northstar.json") -eq '{broken')
    [IO.File]::WriteAllText("$cfgDir\northstar.json", '{}')

    # Memory settings go to both roles, before there is a model too, and are shown again.
    [void](Post @{ ctx = 65536 }); Check 'context is saved for Chat and Code' ((Get-LlmCfg 'chat').ctx -eq 65536 -and (Get-LlmCfg 'code').ctx -eq 65536)
    [void](Handle-Setup $null 'GET' '/gw/setup'); Check 'fitting stays automatic until changed' ($script:work[1].cpu_moe -eq -1)
    Check 'still a first start: no model yet' (Test-FirstStart)

    # A model in two parts plus its vision file, downloaded for Chat and Code.
    function Add-Dl($id, $leaf, $main) {
        $f = Join-Path $models $leaf; $Tasks[$id] = @{ kind = 'model'; group = 'g1'; files = 3; main = $main; use = @('chat', 'code'); full = $f; name = $leaf; status = 'running' }
    }
    function End-Dl($id) { $f = $Tasks[$id].full; [IO.File]::WriteAllText($f, 'x'); [IO.File]::WriteAllText("$f.done", ''); $Tasks[$id].status = 'done'; Use-FinishedModel 'g1' }
    $p1 = 'Big-00001-of-00002.gguf'
    Add-Dl 'a' $p1 $true; End-Dl 'a'; Check 'one part is not enough' (-not (Get-LlmCfg 'chat').gguf)
    Add-Dl 'b' 'Big-00002-of-00002.gguf' $false; Add-Dl 'c' 'Big-mmproj.gguf' $false
    End-Dl 'b'; Check 'not while the vision file still downloads' (-not (Get-LlmCfg 'chat').gguf)
    End-Dl 'c'; $chat = Get-LlmCfg 'chat'; $code = Get-LlmCfg 'code'
    Check 'then Chat and Code both use it' ($chat.gguf -eq (Join-Path $models $p1) -and $code.gguf -eq $chat.gguf)
    Check 'under its short name' ($chat.name -eq 'Big')
    Check 'with its vision file, though the name is short' ($chat.mmproj -eq (Join-Path $models 'Big-mmproj.gguf'))
    Check 'the chosen context is kept' ($chat.ctx -eq 65536)
    Check 'both share one llama-server' ((Get-LlmSig $chat) -eq (Get-LlmSig $code))
    $a = Get-LlmArgs $chat 'x' 1; Check 'llama.cpp places it: no -ngl, no --n-cpu-moe' ($chat.cpu_moe -eq -1 -and $a -notmatch '-ngl|--n-cpu-moe' -and $a -match ' -c 65536 ')
    [void](Post @{ cpu_moe = 12 }); $a = Get-LlmArgs (Get-LlmCfg 'chat') 'x' 1; Check 'set by hand: both flags are back' ($a -match '-ngl 99 --n-cpu-moe 12 ')
    Check 'a model means it is set up' (-not (Test-FirstStart))
    [void](Post @{ done = $false }); Check 'but setup that was begun and closed comes back, model or not' (Test-FirstStart)
    [void](Post @{ done = $true }); Check 'until it is finished' (-not (Test-FirstStart)); [IO.File]::WriteAllText("$cfgDir\northstar.json", '{}'); $NorthstarCfg = @{}

    # A failed part: no switch.
    $Tasks.Clear(); Add-Dl 'd' 'Half-00001-of-00002.gguf' $true; Add-Dl 'e' 'Half-00002-of-00002.gguf' $false; $Tasks['d'].files = 2; $Tasks['e'].files = 2
    $Tasks['e'].status = 'error'; End-Dl 'd'; Check 'an incomplete model is never switched to' ((Get-LlmCfg 'chat').name -eq 'Big')

    # Manage > Uninstall Northstar (/gw/uninstall): who may remove, what is refused, the command it starts.
    function Test-OwnerHere($req) { return $script:here }
    $script:cim = $null
    function Invoke-CimMethod { param($ClassName, $MethodName, $Arguments) $script:cim = $Arguments; return [pscustomobject]@{ ReturnValue = 0; ProcessId = 1 } }
    function UnPost($o) { $script:body = $o; [void](Handle-Uninstall @{ Request = $null } 'POST' '/gw/uninstall'); return $script:code }
    New-Item -ItemType Directory -Force "$tmp\tools" | Out-Null
    [IO.File]::WriteAllText("$tmp\tools\uninstall.ps1", '# fake')
    $script:here = $false; $IsAdmin = $true
    [void](Handle-Uninstall @{ Request = $null } 'GET' '/gw/uninstall'); $o = $script:work[1]
    Check 'uninstall: the plan comes from uninstall.ps1, with the command to run' ($script:work[2] -eq "$tmp\tools\uninstall.ps1" -and -not $o.here -and $o.command -match 'uninstall\.ps1')
    Check 'uninstall: REMOVE must be typed exactly' ((UnPost @{ confirm = 'remove' }) -eq 400 -and (UnPost @{}) -eq 400 -and -not $script:cim)
    Check 'uninstall: deleteMyFiles is no word of this address' ((UnPost @{ confirm = 'REMOVE'; deleteMyFiles = 'yes' }) -eq 400)
    Check 'uninstall: refused from anywhere but this PC, as its own user (phone, laptop, Code agent)' ((UnPost @{ confirm = 'REMOVE' }) -eq 403 -and $script:answer.command -and -not $script:cim)
    $script:here = $true; $IsAdmin = $false
    Check 'uninstall: without admin rights it gives the command instead' ((UnPost @{ confirm = 'REMOVE' }) -eq 409 -and $script:answer.command -and -not $script:cim)
    $IsAdmin = $true
    Check 'uninstall: on this PC, as admin, it starts' ((UnPost @{ confirm = 'REMOVE'; deleteMyFiles = $false }) -eq 202)
    $c = [string]$script:cim.CommandLine; $copy = if ($c -match '-File "([^"]+)"') { $Matches[1] } else { '' }
    Check 'from a copy outside the Northstar folder, pointed back at it, keeping your files' ($copy -and $copy -notlike "$tmp\*" -and (Test-Path -LiteralPath $copy) -and @(Get-ChildItem (Split-Path $copy)).Count -eq 1 -and $c -match "-Root `"$([regex]::Escape($tmp))`"" -and $c -match ' -Yes' -and $c -notmatch 'DeleteMyFiles')
    if ($copy) { Remove-Item -LiteralPath (Split-Path $copy) -Recurse -Force -ErrorAction SilentlyContinue }
    $script:cim = $null; $r = UnPost @{ confirm = 'REMOVE'; deleteMyFiles = $true }
    Check 'your files are never deleted from here: refused, and it says what does that (independent check, H3)' ($r -eq 400 -and -not $script:cim -and $script:answer.error -match 'Uninstall\.cmd')
    # The new Settings is on: it has an uninstaller of its own, and this address is closed.
    $BehindDoor = 1241; $DataNew = $true; $EngineRoom = 'http://127.0.0.1:1/x'; New-Item -ItemType Directory -Force "$tmp\config" | Out-Null; $er = "$tmp\config\engine-room.json"; $was = if (Test-Path $er) { [IO.File]::ReadAllText($er) }
    [IO.File]::WriteAllText($er, '{"door":"new","data":"new","engines":"new","downloads":"new","frame":"new","manage":"new"}')
    $r = UnPost @{ confirm = 'REMOVE' }; Check 'the new Settings is on: 410, with one sentence, and nothing starts' ($r -eq 410 -and $script:answer.error -match 'new Settings' -and -not $script:cim)
    $script:work = $null; [void](Handle-Uninstall @{ Request = $null } 'GET' '/gw/uninstall'); Check 'and the page is told where it is, without a program being started' ($script:answer.moved -and -not $script:work)
    [IO.File]::WriteAllText($er, '{"door":"new","data":"new","engines":"new","downloads":"new","frame":"new","manage":"old"}'); Check 'switched back to today''s Settings, this one works again' ((UnPost @{ confirm = 'REMOVE' }) -eq 202)
    if ([string]$script:cim.CommandLine -match '-File "([^"]+)"') { Remove-Item -LiteralPath (Split-Path $Matches[1]) -Recurse -Force -ErrorAction SilentlyContinue }
    if ($null -ne $was) { [IO.File]::WriteAllText($er, $was) } else { Remove-Item $er }; $BehindDoor = 0; $DataNew = $false; $EngineRoom = ''

    # Your PC step: removing an optional part (/gw/setup/remove).
    $script:running = @{}; $script:clipBusy = $null
    $InstalledCache = @{ at = [DateTime]::Now; value = $null }
    function Engine-Running { return $script:running }
    function Clip-Running { return $script:clipBusy }
    function Cad-Running { return $null }
    function RmPost($o) { $script:body = $o; $script:work = $null; [void](Handle-Setup $null 'POST' '/gw/setup/remove'); return $script:code }
    $music = Join-Path $tmp 'audio\ace-step'; New-Item -ItemType Directory -Force "$music\.venv" | Out-Null; [IO.File]::WriteAllText("$music\.venv\x.bin", 'abc')
    Check 'remove: the needed engine and Code are refused' ((RmPost @{ key = 'llm' }) -eq 400 -and (RmPost @{ key = 'code' }) -eq 400 -and (RmPost @{ key = '..' }) -eq 400 -and (Test-Path $music))
    $script:here = $false
    Check 'remove: refused from a phone, a laptop or the Code agent (review problem 203)' ((RmPost @{ key = 'music' }) -eq 403 -and $script:answer.error -match 'at the computer that runs Northstar' -and (Test-Path $music) -and -not $script:work)
    $script:here = $true
    $script:running = @{ music = $true }
    Check 'remove: a part that is running is refused and kept' ((RmPost @{ key = 'music' }) -eq 409 -and (Test-Path $music) -and -not $script:work)
    $script:running = @{}
    [void](RmPost @{ key = 'music' }); $moved = @($script:work[1])
    Check 'remove: the folder is moved aside at once, then deleted off the main loop' (-not (Test-Path $music) -and $moved.Count -eq 1 -and $moved[0] -like "$music.removing-*" -and (Test-Path -LiteralPath $moved[0]))
    & $PartRemoveScript $null $moved 'Music'
    Check 'remove: and the background step deletes it' (-not (Test-Path -LiteralPath $moved[0]))
    Check 'remove: what is installed is read again' ($InstalledCache.at -eq [DateTime]::MinValue)
    # The new Manage asks for the program alone: the models that lie in its folder stay where they are.
    New-Item -ItemType Directory -Force "$music\.venv", "$music\checkpoints\mine" | Out-Null; [IO.File]::WriteAllText("$music\checkpoints\mine\m.bin", 'model')
    [void](RmPost @{ key = 'music'; models = 'stay' }); $moved = @($script:work[1]); & $PartRemoveScript $null $moved 'Music'
    Check 'remove: and keeps its models when it is asked to' ((Get-ChildItem $music -Name) -eq 'checkpoints' -and [IO.File]::ReadAllText("$music\checkpoints\mine\m.bin") -eq 'model' -and -not (Test-Path -LiteralPath $moved[0]))
    Remove-Item -Recurse -Force $music
    $o = (Setup-Checks) | ForEach-Object { $_ } | Where-Object { $_.key -eq 'music' }
    Check 'remove: removable only when installed' (-not $o.removable)
    Check 'remove: a part that is already gone is fine' ((RmPost @{ key = 'clip' }) -eq 200 -and -not $script:work)
} finally { Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue }
if ($fails) { Write-Host "setup_test: $fails failed"; exit 1 } else { Write-Host 'setup_test: all passed'; exit 0 }
