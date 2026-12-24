# First start: the welcome screen (web\setup.js). Everything it saves is an ordinary setting that can be changed later;
# this file only covers the ones no other route owns. Dot-sourced by gateway.ps1.
#   GET  /gw/setup   {first, gpu, vram_gb, ram_gb, free, checks:[{key, label, ok, need, how}], appName, accent, startView, ctx, cpu_moe}
#   POST /gw/setup   {done?, appName?, accent?, startView?}   -> config\northstar.json (setupDone, brand, startView)
#                    {ctx?, cpu_moe?}                          -> chat-model.json and code-model.json (next model load)
# "First start" = setup was never finished or skipped, and no Chat, Code or image model is configured: an install that
# already works never sees the screen by itself. Manage > "Run setup again" opens it any time.

function Test-FirstStart {
    if ($NorthstarCfg['setupDone'] -or $Profiles.Count) { return $false }
    return -not ((Get-LlmCfg 'chat').gguf -or (Get-LlmCfg 'code').gguf)
}
# Everything the page gets at load (/gw/ui.js): image models and name, the view to open, and the first start.
function Get-PageConfig {
    $r = Get-UiConfig
    $r.startView = [string]$NorthstarCfg['startView']   # '' = the view this device had open last
    $r.setup = [bool](Test-FirstStart)                  # the welcome screen opens by itself
    return $r
}
# Changes keys in northstar.json and keeps the rest. A file that exists but can't be read is left alone (it may hold
# publicHost, which remote access depends on). Returns '' or what went wrong.
function Set-NorthstarCfg($changes) {
    $f = "$LlmCfgDir\northstar.json"; $cfg = [ordered]@{}
    if (Test-Path -LiteralPath $f) {
        $d = $null; try { $d = $LlmSer.DeserializeObject([IO.File]::ReadAllText($f)) } catch {}
        if ($d -isnot [System.Collections.IDictionary]) { return "config\northstar.json can't be read, so nothing was saved. Fix or rename that file first." }
        foreach ($k in $d.Keys) { $cfg[$k] = $d[$k] }
    }
    foreach ($k in $changes.Keys) { $cfg[$k] = $changes[$k] }
    New-Item -ItemType Directory -Force -Path $LlmCfgDir | Out-Null
    [IO.File]::WriteAllText("$f.tmp", ($cfg | ConvertTo-Json -Depth 10), (New-Object Text.UTF8Encoding $false))
    Move-Item -LiteralPath "$f.tmp" -Destination $f -Force
    $script:NorthstarCfg = Get-NorthstarCfg
    return ''
}
# What each part of Northstar needs on this PC. Only the first is needed to start.
function Setup-Checks {
    $i = Installed; $list = New-Object System.Collections.ArrayList
    $add = { param($key, $label, $ok, $how) [void]$list.Add([ordered]@{ key = $key; label = $label; ok = [bool]$ok; how = $how }) }
    & $add 'llm' 'Chat and Code engine (llama.cpp)' (Test-Path -LiteralPath (Get-LlmCfg 'chat').server) 'Run Install.cmd in the Northstar repo again, or docs\INSTALL.md step 4: unzip its Windows CUDA build into llama.cpp in the Northstar folder.'
    & $add 'image' 'Image engine (stable-diffusion.cpp)' (Test-Path -LiteralPath "$Root\sd\sd-server.exe") 'Run Install.cmd in the Northstar repo again, or docs\INSTALL.md step 4: unzip its Windows CUDA build into sd in the Northstar folder.'
    & $add 'voice' 'Voice' $i['voice'] 'Run Install.cmd in the Northstar repo again, or tools\setup-audio.ps1 in the Northstar folder.'
    & $add 'music' 'Music' $i['music'] 'Run Install.cmd in the Northstar repo again, or tools\setup-audio.ps1 in the Northstar folder.'
    & $add 'clip' 'Clip' $i['clip'] 'Run Install.cmd in the Northstar repo again, or tools\setup-clip.ps1 in the Northstar folder.'
    & $add 'cad' 'Model (3D CAD)' $i['cad'] 'Run tools\setup-cad.ps1 in the Northstar folder.'
    & $add 'code' 'Code workspace' $i['code'] 'Install Tailscale and sign in, then run Install.cmd in the Northstar repo again (or tools\setup-code.ps1 in the Northstar folder).'
    return , $list.ToArray()
}
# The hardware part runs off the main loop: nvidia-smi can take a second.
$SetupScript = {
    param($ctx, $out, $smi)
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
    if ($path -ne '/gw/setup') { return $false }
    if ($m -eq 'GET') {
        $c = Get-LlmCfg 'chat'; $own = Read-LlmFile 'chat'
        $out = [ordered]@{ first = [bool](Test-FirstStart); gpu = ''; vram_gb = 0; ram_gb = 0; free = [long](Get-FreeBytes $LlmModels); checks = (Setup-Checks)
                           appName = [string]$Brand.appName; accent = [string]$Brand.accent; startView = [string]$NorthstarCfg['startView']
                           ctx = [int]$c.ctx; cpu_moe = $(if ($c.gguf -or ($own -and $own.ContainsKey('cpu_moe'))) { [int]$c.cpu_moe } else { -1 }) }
        Start-Work $SetupScript @($ctx, $out, $Smi) | Out-Null; return $true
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
    foreach ($k in 'appName', 'shortName', 'accent') { if ($look.Contains($k)) { $script:Brand[$k] = [string]$look[$k] } }
    foreach ($role in 'chat', 'code') { foreach ($k in $llm.Keys) { Set-LlmFileSetting $role $k $llm[$k] } }
    Send-Json $ctx 200 @{ ok = $true }; return $true
}

# Manage > Uninstall Northstar (web\models.js). Runs tools\uninstall.ps1, the same script as Uninstall.cmd in the repo.
#   GET  /gw/uninstall   {here, admin, command, plan}   plan = uninstall.ps1 -Plan's text (it changes nothing)
#   POST /gw/uninstall   {confirm: 'REMOVE', deleteMyFiles}   -> 202 {log}: starts it; the gateway is removed with the rest
# Only the Windows user who runs Northstar, on this PC, can remove it from the page: the request is traced to the process
# that opened it (NsCaller, gw\agentguard.ps1), which must run as this gateway's own user. A phone or laptop on the
# tailnet (tailscale serve runs as SYSTEM) and the Code agent's user get the plan and the command, never the removal.
$OwnSid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$IsAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
$UninstallCmd = "powershell -ExecutionPolicy Bypass -File `"$Root\tools\uninstall.ps1`""
function Test-OwnerHere($req) {
    $ep = $req.RemoteEndPoint
    $procId = [NsCaller]::Pid($ep.Port, $req.LocalEndPoint.Port, $ep.AddressFamily -eq 'InterNetworkV6')
    return [bool]($procId -and [NsCaller]::Sid($procId) -eq $OwnSid)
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
function Handle-Uninstall($ctx, $m, $path) {
    if ($path -ne '/gw/uninstall') { return $false }
    $file = "$Root\tools\uninstall.ps1"
    $here = Test-OwnerHere $ctx.Request
    if ($m -eq 'GET') {
        $out = [ordered]@{ here = $here; admin = [bool]$IsAdmin; command = $UninstallCmd; plan = '' }
        Start-Work $UninstallPlanScript @($ctx, $out, $file) | Out-Null; return $true
    }
    if ($m -ne 'POST') { Send-Json $ctx 405 @{ error = 'method' }; return $true }
    $data = Read-Json $ctx
    if ($data -isnot [System.Collections.IDictionary]) { Send-Json $ctx 400 @{ error = 'JSON object expected.' }; return $true }
    if ([string]$data['confirm'] -cne 'REMOVE') { Send-Json $ctx 400 @{ error = 'Type REMOVE to confirm.' }; return $true }
    if ($data.ContainsKey('deleteMyFiles') -and $data['deleteMyFiles'] -isnot [bool]) { Send-Json $ctx 400 @{ error = 'deleteMyFiles must be true or false.' }; return $true }
    if (-not $here) { Send-Json $ctx 403 @{ error = 'Northstar can only be removed on the PC that runs it, by the Windows user it runs as.'; command = $UninstallCmd }; return $true }
    if (-not $IsAdmin) { Send-Json $ctx 409 @{ error = 'Northstar runs without administrator rights, so it can''t remove itself from the page. Run the command in an administrator PowerShell on this PC, or double-click Uninstall.cmd in the repo.'; command = $UninstallCmd }; return $true }
    if (-not (Test-Path -LiteralPath $file)) { Send-Json $ctx 409 @{ error = "$file is missing. Double-click Uninstall.cmd in the repo instead."; command = $UninstallCmd }; return $true }
    # A copy outside the engine folder does the work: the script deletes that folder and stops every PowerShell that runs
    # from it, this gateway included. Win32_Process.Create starts it outside the gateway's scheduled task, so stopping
    # the task (the uninstaller's first step) doesn't stop it too.
    $dir = Join-Path $env:TEMP "northstar-uninstall-run-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    Copy-Item -LiteralPath $file, "$Root\tools\agent-lsa.ps1" -Destination $dir -ErrorAction SilentlyContinue
    $cmd = "powershell.exe -NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$dir\uninstall.ps1`" -Root `"$Root`" -Yes$(if ($data['deleteMyFiles']) { ' -DeleteMyFiles' })"
    $r = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = $cmd; CurrentDirectory = $env:TEMP }
    if ($r.ReturnValue -ne 0) { Send-Json $ctx 500 @{ error = "The uninstaller did not start (Windows error $($r.ReturnValue)). Run the command instead."; command = $UninstallCmd }; return $true }
    Log "uninstall started from the page (process $($r.ProcessId), delete my files: $([bool]$data['deleteMyFiles']))"
    Send-Json $ctx 202 @{ ok = $true; log = "$env:TEMP\northstar-uninstall-<time>.log" }
    return $true
}
