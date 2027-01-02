# First start: the welcome screen (web\setup.js). Everything it saves is an ordinary setting that can be changed later;
# this file only covers the ones no other route owns. Dot-sourced by gateway.ps1.
#   GET  /gw/setup   {first, gpu, vram_gb, ram_gb, free, checks:[{key, label, engine, about, ok, need, get, line, removable, uninstall_only, bytes, model, model_ok}], appName, accent, density, startView, ctx, cpu_moe}
#                    get: bytes to download when it isn't here (tools\install-state.ps1). line: only the install line can set it up (Code, without administrator rights)
#                    bytes only with ?sizes=1: adding up the folders takes many seconds, so the page asks for it afterwards
#                    shortcuts: what GET /gw/shortcuts says. sac: Windows' Smart App Control is on, which can block an engine
#   GET  /gw/shortcuts   {here, asked, desktop, start, taken}   this computer's own icons (tools\shortcuts.ps1). here: asked at this PC by its owner. taken: a "Northstar" that opens something else
#   POST /gw/shortcuts   {desktop?, start?} true or false   makes or removes them -> the same answer. At this PC by its owner only
#   POST /gw/setup/remove {key, models?}   removes an optional part's folders (image, voice, music, clip, cad) -> {ok}; models = 'stay':
#                    without the models that lie in them (Voice, Music). Only at this
#                    computer, as uninstalling: gigabytes that a phone can't put back
#   POST /gw/setup   {done?, appName?, accent?, density?, startView?}   -> config\northstar.json (setupDone, brand, startView).
#                    done false = setup was begun here (the page says so when it opens by itself), true = finished or skipped
#                    {ctx?, cpu_moe?}                          -> chat-model.json and code-model.json (next model load)
# "First start" = setup was begun and not finished or skipped. Where nothing says that it was begun: no Chat, Code or image
# model is configured, so an install that already works never sees the screen by itself. (By the models alone, setup that was
# closed after its first model never came back.) Manage > "Run setup again" opens it any time.

# The icons on this computer's Desktop and in its Start menu. Setup asks once (iconsAsked), Manage changes them later.
. "$PSScriptRoot\..\tools\shortcuts.ps1"
function Get-Icons($req) {
    $r = [ordered]@{ here = [bool](Test-OwnerHere $req); asked = [bool]$NorthstarCfg['iconsAsked']; desktop = $false; start = $false; taken = $false }
    if ($r.here) { $d = Get-LinkDirs; foreach ($k in 'desktop', 'start') { $r[$k] = [bool](Get-OurLinks $d[$k] $Port); if ((Test-OurLink "$($d[$k])\$($LinkNames[0])" $Port) -eq $false) { $r.taken = $true } } }
    return $r
}
function Handle-Shortcuts($ctx, $m) {
    if ($m -eq 'GET') { Send-Json $ctx 200 (Get-Icons $ctx.Request); return $true }
    if ($m -ne 'POST') { Send-Json $ctx 405 @{ error = 'method' }; return $true }
    $data = Read-Json $ctx
    $want = @(if ($data -is [System.Collections.IDictionary]) { 'desktop', 'start' | Where-Object { $data.ContainsKey($_) } })
    if (-not $want.Count -or @($want | Where-Object { $data[$_] -isnot [bool] }).Count) { Send-Json $ctx 400 @{ error = 'desktop and start must be true or false.' }; return $true }
    if (-not (Test-OwnerHere $ctx.Request)) { Send-Json $ctx 403 @{ error = 'Icons can only be added at the computer that runs Northstar, by the Windows user it runs as.' }; return $true }
    try { $d = Get-LinkDirs; foreach ($k in $want) { $l = Set-OurLink $d[$k] $data[$k] "$Root\northstar.ico" $Port; Log "icon ($k): $(if ($l) { $l } else { 'none' })" } }
    catch { Send-Json $ctx 409 @{ error = "The icon could not be changed: $($_.Exception.Message)" }; return $true }
    $bad = Set-NorthstarCfg ([ordered]@{ iconsAsked = $true }); if ($bad) { Send-Json $ctx 409 @{ error = $bad }; return $true }
    Send-Json $ctx 200 (Get-Icons $ctx.Request); return $true
}
function Test-FirstStart {
    if (@($NorthstarCfg.Keys) -contains 'setupDone') { return -not $NorthstarCfg['setupDone'] }
    if ($Profiles.Count) { return $false }
    return -not ((Get-LlmCfg 'chat').gguf -or (Get-LlmCfg 'code').gguf)
}
# The page to open on: Studio until one is picked; '' = the view this device had open last ("Where I left off").
function Get-StartView { if (@($NorthstarCfg.Keys) -contains 'startView') { return [string]$NorthstarCfg['startView'] }; return 'studio' }
# Which Northstar this is: 'v1.0.0 (abc1234)' or 'abc1234', '' when nothing says. From whichever came last: deploy.ps1's
# DEPLOYED.txt, or the VERSION file (GitHub fills it in when it makes a ZIP, install.ps1 when it runs from a git folder).
function Get-Version {
    $f = @("$Root\DEPLOYED.txt", "$Root\VERSION" | Where-Object { Test-Path -LiteralPath $_ } | Get-Item | Sort-Object LastWriteTimeUtc -Descending | ForEach-Object FullName)
    foreach ($x in $f) {
        $t = try { [IO.File]::ReadAllText($x) } catch { '' }
        if ($t -match '^commit ([0-9a-f]{7,40})\b') { return $Matches[1] }
        if ($t -match '^([0-9a-f]{7,40})\b(?:.*?tag: (v?\d[\w.-]*))?') { return $(if ($Matches[2]) { "$($Matches[2]) ($($Matches[1]))" } else { $Matches[1] }) }
    }
    return ''
}
# Everything the page gets at load (/gw/ui.js): image models and name, the view to open, and the first start.
function Get-PageConfig {
    $r = Get-UiConfig
    $r.startView = Get-StartView
    $r.version = [string](Get-Version)                  # Manage shows it, for a bug report
    $r.setup = [bool](Test-FirstStart)                  # the welcome screen opens by itself
    $r.skipped = @($NorthstarCfg['skipped'] | Where-Object { $_ } | ForEach-Object { [string]$_ })   # Studio hides these modes while they have no model
    return $r
}
# Changes keys in northstar.json and keeps the rest. A file that exists but can't be read is left alone (it may hold
# publicHost, which remote access depends on). Returns '' or what went wrong.
function Set-NorthstarCfg($changes) {   # $null takes a setting out
    $f = "$LlmCfgDir\northstar.json"; $cfg = [ordered]@{}
    if (Test-Path -LiteralPath $f) {
        $d = $null; try { $d = $LlmSer.DeserializeObject([IO.File]::ReadAllText($f)) } catch {}
        if ($d -isnot [System.Collections.IDictionary]) { return "config\northstar.json can't be read, so nothing was saved. Fix or rename that file first." }
        foreach ($k in $d.Keys) { $cfg[$k] = $d[$k] }
    }
    foreach ($k in $changes.Keys) { if ($null -eq $changes[$k]) { $cfg.Remove($k) } else { $cfg[$k] = $changes[$k] } }
    New-Item -ItemType Directory -Force -Path $LlmCfgDir | Out-Null
    [IO.File]::WriteAllText("$f.tmp", ($cfg | ConvertTo-Json -Depth 10), (New-Object Text.UTF8Encoding $false))
    Move-Item -LiteralPath "$f.tmp" -Destination $f -Force
    $script:NorthstarCfg = Get-NorthstarCfg
    return ''
}
# What each part of Northstar needs on this PC. Only the first is needed to start.
# Parts the page can remove (Your PC step): the folders that hold each one, its program and downloaded models. Voice's
# models sit in the shared Hugging Face cache and stay (Manage lists them). What you made stays in the Studio folder.
# Code is not here: it also made a sign-in user and tailnet settings, so it goes only with Uninstall.
$SetupParts = [ordered]@{ image = @{ label = 'The image engine'; dirs = @("$Root\sd") }; voice = @{ label = 'Voice'; dirs = @("$Root\audio\voice"); models = 'models' }
                          music = @{ label = 'Music'; dirs = @("$Root\audio\ace-step"); models = 'checkpoints' }; clip = @{ label = 'Clip'; dirs = @("$Root\clip") }; cad = @{ label = 'Model (3D CAD)'; dirs = @("$Root\cad") } }
# A removal renames the folder to <name>.removing-<id> at once and deletes it in the background; one cut short by a
# restart is finished here.
function Keep-PartModels($gone, $dir, $name) { if ($name -and [IO.Directory]::Exists("$gone\$name") -and -not [IO.Directory]::Exists("$dir\$name")) { [void][IO.Directory]::CreateDirectory($dir); try { [IO.Directory]::Move("$gone\$name", "$dir\$name") } catch { [IO.Directory]::Delete($dir); throw } } }
foreach ($d in @(Get-ChildItem -LiteralPath $Root, "$Root\audio" -Directory -Filter '*.removing-*' -ErrorAction SilentlyContinue)) {
    # (.removing-k...: its models were to stay, and a restart came between the two)
    if ($d.Name -match '^(.+)\.removing-k[0-9a-f]{8}$') { $was = Join-Path $d.Parent.FullName $Matches[1]; $part = @($SetupParts.Values | Where-Object { @($_.dirs) -contains $was })[0]; if ($part) { try { Keep-PartModels $d.FullName $was $part.models } catch { continue } } }
    try { Remove-Item -LiteralPath $d.FullName -Recurse -Force -ErrorAction Stop; Log "setup: finished removing $($d.Name)" } catch {}
}
# Each part is a feature's program (its engine). Its models are a separate thing, so each says where they come from
# (model) and whether one is here yet (model_ok; $null = no model of its own): the page must not read "Installed" as
# "its models are downloaded". model: 'chat' = picked in setup's Your model step, 'studio' = picked per feature in Your
# Studio, 'clip' = downloaded by its own setup, 'uses-chat' / 'uses-code' = runs on the Chat or Code model.
# Code comes right after Chat and has uninstall_only: it goes only with Uninstall (see $SetupParts), and the page says so.
function Setup-Checks {
    $i = Installed; $list = New-Object System.Collections.ArrayList
    $add = { param($key, $label, $engine, $about, $ok, $model, $modelOk) $ok = $ok -and -not (Install-Pending $key) -and -not (Install-Old $key); [void]$list.Add([ordered]@{ key = $key; label = $label; engine = $engine; about = $about; ok = [bool]$ok; get = [long]$InstallSizes[$key][0]; line = [bool]($key -eq 'code' -and -not (Install-CanRunCode)); removable = [bool]($ok -and $SetupParts.Contains($key)); uninstall_only = $key -eq 'code'; bytes = 0; model = $model; model_ok = $modelOk }) }
    $chat = Get-LlmCfg 'chat'; $chatModel = [bool]($chat.gguf -and (Test-Path -LiteralPath $chat.gguf))
    $imageModel = [bool](@($Profiles.Keys | Where-Object { $i[$_] }).Count)
    & $add 'llm' 'Chat' 'llama.cpp' 'Runs your model. Chat and Code both need it.' (Test-Path -LiteralPath $chat.server) 'chat' $chatModel
    & $add 'code' 'Code' 'OpenCode' 'Lets your model write and run code in projects.' $i['code'] 'uses-code' $null
    if ($InstalledCache.wall) { $list[$list.Count - 1]['off'] = $InstalledCache.wall }   # its program is here, but its wall didn't hold: why it is off
    & $add 'image' 'Image and video' 'stable-diffusion.cpp' 'Makes, edits and upscales pictures, and makes short videos, in Studio.' (Test-Path -LiteralPath "$Root\sd\sd-server.exe") 'studio' $imageModel
    & $add 'voice' 'Voice' 'Chatterbox' 'Reads text aloud in your voice.' $i['voice'] 'studio' ([bool]$i['voice_model'])
    & $add 'music' 'Music' 'ACE-Step' 'Makes songs from a description.' $i['music'] 'studio' ([bool]$i['music_model'])
    & $add 'clip' 'Clip' 'autoclip' 'Cuts short captioned clips from a video.' $i['clip'] 'clip' ([bool]$i['clip_model'])
    & $add 'cad' '3D CAD' 'CadQuery' 'Designs 3D parts you can print.' $i['cad'] 'uses-chat' $null
    return , $list.ToArray()
}
# Deletes a renamed part folder off the main loop, then answers.
$PartRemoveScript = {
    param($ctx, [string[]]$dirs, [string]$label)
    $code = 200; $out = @{ ok = $true }
    foreach ($d in $dirs) { try { [IO.Directory]::Delete($d, $true) } catch { $code = 500; $out = @{ error = "$label was only partly removed: a file is still in use. Restart the computer and it finishes by itself." } } }
    Add-Type -AssemblyName System.Web.Extensions
    $res = $ctx.Response
    try {
        $buf = [Text.Encoding]::UTF8.GetBytes((New-Object System.Web.Script.Serialization.JavaScriptSerializer).Serialize($out))
        $res.StatusCode = $code; $res.ContentType = 'application/json; charset=utf-8'; $res.ContentLength64 = $buf.Length
        $res.OutputStream.Write($buf, 0, $buf.Length)
    } catch {} finally { try { $res.Close() } catch {} }
}
# The hardware part runs off the main loop: nvidia-smi can take a second.
$SetupScript = {
    param($ctx, $out, $smi, $parts)
    # What removing each installed optional part would free: the bytes in its folders, without following links (a
    # junction could point anywhere).
    foreach ($c in $out['checks']) {
        if (-not $parts -or -not $c['removable']) { continue }
        $n = [long]0; $stack = New-Object System.Collections.Stack
        foreach ($d in $parts[$c['key']].dirs) { $stack.Push($d) }
        while ($stack.Count) {
            $cur = $stack.Pop()
            try { foreach ($f in [IO.Directory]::EnumerateFiles($cur)) { try { $n += (New-Object IO.FileInfo $f).Length } catch {} } } catch {}
            try { foreach ($sd in [IO.Directory]::EnumerateDirectories($cur)) { if (-not ((New-Object IO.DirectoryInfo $sd).Attributes -band [IO.FileAttributes]::ReparsePoint)) { $stack.Push($sd) } } } catch {}
        }
        $c['bytes'] = $n
    }
    try {
        if ($smi) {
            $l = @(& $smi '--query-gpu=name,memory.total' '--format=csv,noheader,nounits' 2>$null)[0]
            if ($l -match '^(.+),\s*(\d+)\s*$') { $out['gpu'] = [string]$Matches[1].Trim(); $out['vram_gb'] = [Math]::Round([int]$Matches[2] / 1024) }
        }
    } catch {}
    try { Add-Type -AssemblyName Microsoft.VisualBasic; $out['ram_gb'] = [Math]::Round((New-Object Microsoft.VisualBasic.Devices.ComputerInfo).TotalPhysicalMemory / 1GB) } catch {}
    Add-Type -AssemblyName System.Web.Extensions
    $res = $ctx.Response
    try {
        $buf = [Text.Encoding]::UTF8.GetBytes((New-Object System.Web.Script.Serialization.JavaScriptSerializer).Serialize($out))
        $res.StatusCode = 200; $res.ContentType = 'application/json; charset=utf-8'; $res.ContentLength64 = $buf.Length
        $res.OutputStream.Write($buf, 0, $buf.Length)
    } catch {} finally { try { $res.Close() } catch {} }
}

function Handle-Setup($ctx, $m, $path) {
    if ($path -eq '/gw/setup/remove') {
        if ($m -ne 'POST') { Send-Json $ctx 405 @{ error = 'method' }; return $true }
        if (-not (Test-OwnerHere $ctx.Request)) { Log 'refused from another device or user: removing a feature'; Send-Json $ctx 403 @{ error = 'A feature can only be removed at the computer that runs Northstar, by the Windows user it runs as.' }; return $true }
        $data = Read-Json $ctx; $key = if ($data -is [System.Collections.IDictionary]) { [string]$data['key'] } else { '' }
        if (-not $key -or -not $SetupParts.Contains($key)) { Send-Json $ctx 400 @{ error = 'That part can''t be removed here.' }; return $true }
        $part = $SetupParts[$key]; $run = Engine-Running
        if ((Install-Pending $key) -in 'waiting', 'running') { Send-Json $ctx 409 @{ error = "$($part.label) is still being installed." }; return $true }
        $busy = (($key -in @('image', 'voice', 'music')) -and $run[$key]) -or (($key -eq 'clip') -and (Clip-Running)) -or (($key -eq 'cad') -and (Cad-Running))
        if ($busy) { Send-Json $ctx 409 @{ error = "$($part.label) is running right now. Free the GPU (the power button at the top) or wait for its job, then try again." }; return $true }
        $dirs = @($part.dirs | Where-Object { Test-Path -LiteralPath $_ -PathType Container })
        if (-not $dirs.Count) { $InstalledCache.at = [DateTime]::MinValue; Send-Json $ctx 200 @{ ok = $true }; return $true }
        foreach ($d in $dirs) { if ((New-Object IO.DirectoryInfo $d).Attributes -band [IO.FileAttributes]::ReparsePoint) { Send-Json $ctx 409 @{ error = "$d is a link, so it can only be removed outside Northstar." }; return $true } }
        # Renamed first, so the part is gone at once and a file still in use stops it before anything is deleted.
        $stay = $part.models -and [string]$data['models'] -eq 'stay'; $tag = $(if ($stay) { 'k' }) + [guid]::NewGuid().ToString('N').Substring(0, 8); $moved = @()
        foreach ($d in $dirs) {
            try { $to = "$d.removing-$tag"; [IO.Directory]::Move($d, $to); $moved += $to }
            catch { foreach ($x in $moved) { try { [IO.Directory]::Move($x, ($x -replace '\.removing-k?[0-9a-f]{8}$', '')) } catch {} }; Send-Json $ctx 409 @{ error = "A file of $($part.label) is in use, so nothing was removed. Close what uses it and try again." }; return $true }
        }
        if ($stay) { foreach ($x in $moved) { try { Keep-PartModels $x ($x -replace '\.removing-k[0-9a-f]{8}$', '') $part.models } catch { try { [IO.Directory]::Move($x, ($x -replace '\.removing-k[0-9a-f]{8}$', '')) } catch {}; Send-Json $ctx 409 @{ error = "The models of $($part.label) are in use, so nothing was removed. Close what uses them and try again." }; return $true } } }
        $InstalledCache.at = [DateTime]::MinValue; Set-InstallPart $key 'off'; Read-Install   # an update doesn't bring it back
        Log "setup: removing $key ($($dirs -join ', '))"
        Start-Work $PartRemoveScript @($ctx, [string[]]$moved, [string]$part.label) | Out-Null; return $true
    }
    if ($path -ne '/gw/setup') { return $false }
    if ($m -eq 'GET') {
        $c = Get-LlmCfg 'chat'; $own = Read-LlmFile 'chat'
        $out = [ordered]@{ first = [bool](Test-FirstStart); gpu = ''; vram_gb = 0; ram_gb = 0; free = [long](Get-FreeBytes $LlmModels); checks = (Setup-Checks)
                           appName = [string]$Brand.appName; accent = [string]$Brand.accent; density = [string]$Brand.density; startView = (Get-StartView); shortcuts = (Get-Icons $ctx.Request); sac = [bool](Test-SmartAppControl)
                           ctx = [int]$c.ctx; cpu_moe = $(if ($c.gguf -or ($own -and $own.ContainsKey('cpu_moe'))) { [int]$c.cpu_moe } else { -1 }) }
        Start-Work $SetupScript @($ctx, $out, $Smi, $(if ([string]$ctx.Request.Url.Query -match '[?&]sizes=1') { $SetupParts })) | Out-Null; return $true
    }
    if ($m -ne 'POST') { Send-Json $ctx 405 @{ error = 'method' }; return $true }
    $data = Read-Json $ctx; $set = [ordered]@{}; $look = [ordered]@{}; $llm = [ordered]@{}
    $old = $NorthstarCfg['brand']; if ($old -is [System.Collections.IDictionary]) { foreach ($k in $old.Keys) { $look[$k] = $old[$k] } }
    if ($data.ContainsKey('done')) { $set['setupDone'] = [bool]$data['done'] }
    if ($data.ContainsKey('appName')) {
        $n = ([string]$data['appName']).Trim()
        if ($n.Length -lt 1 -or $n.Length -gt 30 -or $n -match '[<>&"`\\\x00-\x1f]') { Send-Json $ctx 400 @{ error = 'Name: 1 to 30 characters, without < > & " ` or \.' }; return $true }
        $look['appName'] = $n; $look['shortName'] = $n; $set['brand'] = $look
    }
    if ($data.ContainsKey('accent')) {
        $a = [string]$data['accent']; if ($a -and $a -notmatch '^#[0-9a-fA-F]{6}$') { Send-Json $ctx 400 @{ error = 'The color must look like #ff5d8f.' }; return $true }
        $look['accent'] = $a; $set['brand'] = $look
    }
    if ($data.ContainsKey('density')) {
        $d = [string]$data['density']; if ($d -notin '', 'moderate', 'tight') { Send-Json $ctx 400 @{ error = 'Size must be spacious, moderate or tight.' }; return $true }
        $look['density'] = $d; $set['brand'] = $look
    }
    if ($data.ContainsKey('startView')) {
        $v = [string]$data['startView']; if ($v -notin '', 'studio', 'chat', 'code') { Send-Json $ctx 400 @{ error = 'startView must be studio, chat, code or empty.' }; return $true }
        $set['startView'] = $v
    }
    if ($data.ContainsKey('ctx')) {
        if ($data['ctx'] -isnot [int] -or $data['ctx'] -lt 1024) { Send-Json $ctx 400 @{ error = 'Context: a whole number of tokens, 1024 or more.' }; return $true }
        $llm['ctx'] = $data['ctx']
    }
    if ($data.ContainsKey('cpu_moe')) {
        if ($data['cpu_moe'] -isnot [int] -or $data['cpu_moe'] -lt -1) { Send-Json $ctx 400 @{ error = 'Layers in RAM: a whole number, 0 or more (-1 = automatic).' }; return $true }
        $llm['cpu_moe'] = $data['cpu_moe']
    }
    # Everything is checked before anything is saved.
    if ($set.Count) { $bad = Set-NorthstarCfg $set; if ($bad) { Send-Json $ctx 409 @{ error = $bad }; return $true } }
    foreach ($k in 'appName', 'shortName', 'accent', 'density') { if ($look.Contains($k)) { $script:Brand[$k] = [string]$look[$k] } }
    foreach ($role in 'chat', 'code') { foreach ($k in $llm.Keys) { Set-LlmFileSetting $role $k $llm[$k] } }
    Send-Json $ctx 200 @{ ok = $true }; return $true
}

# Manage > Uninstall Northstar (web\models.js). Runs tools\uninstall.ps1, the same script as Uninstall.cmd in the repo.
#   GET  /gw/uninstall   {here, admin, command, plan, moved}   plan = uninstall.ps1 -Plan's text (it changes nothing)
#   POST /gw/uninstall   {confirm: 'REMOVE'}   -> 202 {log}: starts it; the gateway is removed with the rest
#                        Never your files: those only Uninstall.cmd deletes, with DELETE typed by hand.
# moved: the new Settings is on, which has its own uninstaller (engine-room\src\manage\uninstall.rs). Then POST answers 410.
# Only the Windows user who runs Northstar, on this PC, can remove it from the page: the request is traced to the process
# that opened it (NsCaller, gw\agentguard.ps1), which must run as this gateway's own user. A phone or laptop on the
# tailnet (tailscale serve runs as SYSTEM) and the Code agent's user get the plan and the command, never the removal.
$OwnSid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$IsAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
$UninstallCmd = "powershell -ExecutionPolicy Bypass -File `"$Root\tools\uninstall.ps1`""
function Test-OwnerHere($req) {
    $d = Get-DoorWord $req; if ($d) { return $d.who -eq 'owner' }
    $ep = $req.RemoteEndPoint
    $procId = [NsCaller]::Pid($ep.Port, $req.LocalEndPoint.Port, $ep.AddressFamily -eq 'InterNetworkV6')
    return [bool]($procId -and [NsCaller]::Sid($procId) -eq $OwnSid)
}
# Switches that loosen the Code agent's wall (fence off, admin on, shell without asking, a folder it may reach, a program
# on this PC as an add-on). The
# gateway may run as admin, so from a phone, the laptop or another Windows user these would hand over the PC: only the
# owner at this PC may turn them on. Turning them back off works from anywhere. To allow them from every device, set
# "ownerOnlySwitches": false in config\northstar.json.
function Test-RiskyChangeAllowed($req) {
    if (@($NorthstarCfg.Keys) -contains 'ownerOnlySwitches' -and $NorthstarCfg['ownerOnlySwitches'] -eq $false) { return $true }
    return (Test-OwnerHere $req)
}
function Send-OwnerOnly($ctx, $what) {
    Log "refused from another device or user: $what"
    Send-Json $ctx 403 @{ error = "$what is only allowed at the computer that runs Northstar, by the Windows user it runs as (open http://127.0.0.1:1240 there). It loosens what Northstar may do on that computer, so a phone or another account can't. To allow it from every device, set `"ownerOnlySwitches`": false in config\northstar.json." }
}
# The plan runs off the main loop: it reads scheduled tasks, users and tailscale, which takes a few seconds.
$UninstallPlanScript = {
    param($ctx, $out, $file)
    try { $out['plan'] = ((& powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $file -Plan 2>&1) | Out-String).Trim() }
    catch { $out['plan'] = "Could not read the plan: $($_.Exception.Message)" }
    Add-Type -AssemblyName System.Web.Extensions
    $res = $ctx.Response
    try {
        $buf = [Text.Encoding]::UTF8.GetBytes((New-Object System.Web.Script.Serialization.JavaScriptSerializer).Serialize($out))
        $res.StatusCode = 200; $res.ContentType = 'application/json; charset=utf-8'; $res.ContentLength64 = $buf.Length
        $res.OutputStream.Write($buf, 0, $buf.Length)
    } catch {} finally { try { $res.Close() } catch {} }
}
# The same rule as on() in engine-room\src\manage\mod.rs: the front door has the data and the engines, and every part is new.
function Test-NewSettings {
    if (-not $BehindDoor -or -not $DataNew -or -not $EngineRoom) { return $false }
    try { $c = [IO.File]::ReadAllText("$Root\config\engine-room.json") | ConvertFrom-Json } catch { return $false }
    return ($c.manage -eq 'new' -and $c.downloads -eq 'new' -and $c.frame -in 'new', 'try')
}
function Handle-Uninstall($ctx, $m, $path) {
    if ($path -ne '/gw/uninstall') { return $false }
    $file = "$Root\tools\uninstall.ps1"
    $here = Test-OwnerHere $ctx.Request; $moved = Test-NewSettings
    if ($m -eq 'GET') {
        if ($moved) { Send-Json $ctx 200 ([ordered]@{ here = $here; admin = [bool]$IsAdmin; command = $UninstallCmd; plan = ''; moved = $true }); return $true }
        $out = [ordered]@{ here = $here; admin = [bool]$IsAdmin; command = $UninstallCmd; plan = '' }
        Start-Work $UninstallPlanScript @($ctx, $out, $file) | Out-Null; return $true
    }
    if ($m -ne 'POST') { Send-Json $ctx 405 @{ error = 'method' }; return $true }
    if ($moved) { Send-Json $ctx 410 @{ error = 'Uninstalling is in the new Settings, under About Northstar.' }; return $true }
    $data = Read-Json $ctx
    if ($data -isnot [System.Collections.IDictionary]) { Send-Json $ctx 400 @{ error = 'JSON object expected.' }; return $true }
    if ([string]$data['confirm'] -cne 'REMOVE') { Send-Json $ctx 400 @{ error = 'Type REMOVE to confirm.' }; return $true }
    if ($data.ContainsKey('deleteMyFiles') -and ($data['deleteMyFiles'] -isnot [bool] -or $data['deleteMyFiles'])) { Send-Json $ctx 400 @{ error = 'This address does not delete your files. Uninstall.cmd does, after DELETE is typed.' }; return $true }   # a page from before sends false
    if (-not $here) { Send-Json $ctx 403 @{ error = 'Northstar can only be removed on the computer that runs it, by the Windows user it runs as.'; command = $UninstallCmd }; return $true }
    if (-not $IsAdmin) { Send-Json $ctx 409 @{ error = 'Northstar runs without administrator rights, so it can''t remove itself from the page. Run the command in an administrator PowerShell on this computer, or double-click Uninstall.cmd in the repo.'; command = $UninstallCmd }; return $true }
    if (-not (Test-Path -LiteralPath $file)) { Send-Json $ctx 409 @{ error = "$file is missing. Double-click Uninstall.cmd in the repo instead."; command = $UninstallCmd }; return $true }
    # A copy outside the engine folder does the work: the script deletes that folder and stops every PowerShell that runs
    # from it, this gateway included. Win32_Process.Create starts it outside the gateway's scheduled task, so stopping
    # the task (the uninstaller's first step) doesn't stop it too.
    $dir = Join-Path $env:TEMP "northstar-uninstall-run-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    Copy-Item -LiteralPath $file -Destination $dir -ErrorAction SilentlyContinue
    $cmd = "powershell.exe -NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$dir\uninstall.ps1`" -Root `"$Root`" -Yes"
    $r = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = $cmd; CurrentDirectory = $env:TEMP }
    if ($r.ReturnValue -ne 0) { Send-Json $ctx 500 @{ error = "The uninstaller did not start (Windows error $($r.ReturnValue)). Run the command instead."; command = $UninstallCmd }; return $true }
    Log "uninstall started from the page (process $($r.ProcessId))"
    Send-Json $ctx 202 @{ ok = $true; log = "$env:TEMP\northstar-uninstall-<time>.log" }
    return $true
}
