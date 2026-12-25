# Code > Voice Control: Freefall on your laptop (or this PC) uses this PC's Chat model. docs\VOICE-CONTROL.md
# Dot-sourced by gateway.ps1 (shares its variables and functions). Map: AGENTS.md "Code map".
#   For the page (same-origin rule in gw\routes.ps1, like every other route):
#     GET  /gw/voice-control                        {key, phoneCheck, thinking, model, loaded, computers: [{name, online, age, freefall, version, locked}]}
#     POST /gw/voice-control/key {remove?}          a new key (shown once, replaces the old one), or none
#     GET  /gw/voice-control/models                 {models: [{path, name, bytes}]}: downloaded models that can see
#     POST /gw/voice-control/settings {phoneCheck?, thinking?, model?}   model: a path from that list, '' = Chat's model
# Freefall's own model (config\freefall-model.json, optional) loads as GPU mode 'freefall' (POST /gw/use, mode.ps1): one
# small enough for the GPU answers a step in about a second, where a big one partly on the CPU needs many.
#   For the bridge and Freefall (laptop\voice_bridge.py), which are programs, not the page. They send no Origin, so
#   these three exact paths ask for the key instead ("Authorization: Bearer vc_..."). Nothing else accepts it:
#     POST /gw/voice-control/hello                  "this computer is here", every few seconds
#     GET  /gw/voice-control/v1/models, POST /gw/voice-control/v1/chat/completions   -> llama-server
# Only the key's SHA-256 is kept (secrets\voice-control-key.txt), so the key itself can't be read back from this PC.
$VcKeyFile = "$Root\secrets\voice-control-key.txt"
$VcComputers = @{}   # name -> last hello; in memory only
$VcOnlineSec = 20    # the bridge says hello every 5 s
$VcMax = 8           # computers remembered

function Vc-Hash([string]$s) {
    $sha = [Security.Cryptography.SHA256]::Create()
    try { return [BitConverter]::ToString($sha.ComputeHash([Text.Encoding]::UTF8.GetBytes($s))).Replace('-', '').ToLowerInvariant() } finally { $sha.Dispose() }
}
function Vc-SavedHash { if (Test-Path -LiteralPath $VcKeyFile) { try { return ([IO.File]::ReadAllText($VcKeyFile)).Trim() } catch {} }; return '' }
# The paths a program may call with the key instead of the page's Origin.
function Test-VcCall($m, $path) {
    return (($m -eq 'POST' -and $path -cin '/gw/voice-control/hello', '/gw/voice-control/v1/chat/completions') -or ($m -eq 'GET' -and $path -ceq '/gw/voice-control/v1/models'))
}
# A web page is never let in this way, even with the key: browsers put an Origin on every POST.
function Test-VcKey($req) {
    if ($req.Headers['Origin']) { return $false }
    if ([string]$req.Headers['Authorization'] -cnotmatch '^Bearer (vc_[0-9a-f]{64})$') { return $false }
    $given = Vc-Hash $Matches[1]; $saved = Vc-SavedHash
    return [bool]($saved -match '^[0-9a-f]{64}$' -and $given -ceq $saved)
}
function Vc-New-Key {
    $b = New-Object byte[] 32; $rng = [Security.Cryptography.RandomNumberGenerator]::Create()
    try { $rng.GetBytes($b) } finally { $rng.Dispose() }
    $key = 'vc_' + [BitConverter]::ToString($b).Replace('-', '').ToLowerInvariant()
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $VcKeyFile) | Out-Null
    [IO.File]::WriteAllText($VcKeyFile, (Vc-Hash $key), $Utf8)
    return $key
}
function Vc-Setting($k, $default) { $v = $NorthstarCfg['voiceControl']; if ($v -is [Collections.IDictionary] -and $v[$k] -is [bool]) { return $v[$k] }; return $default }
function Vc-OwnModel { $d = Read-LlmFile 'freefall'; return [bool]($d -and $d['gguf']) }
function Vc-State {
    $now = Get-Date
    $list = @(foreach ($c in @($VcComputers.Values | Sort-Object { $_.at } -Descending)) {
        $age = [int]($now - $c.at).TotalSeconds
        [ordered]@{ name = $c.name; online = [bool]($age -le $VcOnlineSec); age = $age; freefall = $c.freefall; version = $c.version; locked = $c.locked }
    })
    $own = Vc-OwnModel; $cfg = Get-LlmCfg 'freefall'; $lst = Get-LlmState
    return [ordered]@{ key = [bool](Vc-SavedHash); phoneCheck = (Vc-Setting 'phoneCheck' $true); thinking = (Vc-Setting 'thinking' $false)
        model = $(if ($own) { [string]$cfg.name } else { '' }); loaded = [bool]($own -and $lst -and $lst['sig'] -eq (Get-LlmSig $cfg)); computers = $list }
}

function Handle-VoiceControl($ctx, $m, $path) {
    if (Test-VcCall $m $path) {
        if (-not (Test-VcKey $ctx.Request)) { Send-Json $ctx 401 @{ error = 'That key is not valid here. Make a new one in Code > Voice Control and run the bridge''s setup again.' }; return $true }
        if ($path -ceq '/gw/voice-control/hello') {
            $d = $null; try { $d = Read-Json $ctx } catch {}
            $name = if ($d -is [Collections.IDictionary]) { (([string]$d['name']) -replace '[^\w .()-]', '').Trim() } else { '' }
            if (-not $name -or $name.Length -gt 40) { Send-Json $ctx 400 @{ error = 'Which computer is this?' }; return $true }
            if (-not $VcComputers.ContainsKey($name) -and $VcComputers.Count -ge $VcMax) {
                $VcComputers.Remove([string]@($VcComputers.Values | Sort-Object { $_.at })[0].name)
            }
            $ver = [string]$d['version']; if ($ver -notmatch '^[0-9A-Za-z.+-]{1,20}$') { $ver = '' }
            # Locked unless the bridge plainly says it isn't.
            $VcComputers[$name] = @{ name = $name; at = Get-Date; freefall = ($d['freefall'] -eq $true); version = $ver; locked = ($d['locked'] -ne $false) }
            Send-Json $ctx 200 @{ ok = $true }; return $true
        }
        # Thinking off unless switched on: Freefall never asks for either, and a thinking model spends seconds (or its
        # whole reply) on it at every step.
        $extra = if (Vc-Setting 'thinking' $false) { '' } else { '"chat_template_kwargs":{"enable_thinking":false},' }
        Start-LlmProxy $ctx "$Llm$($path.Substring('/gw/voice-control'.Length))" $null $extra
        return $true
    }
    if ($m -eq 'GET' -and $path -eq '/gw/voice-control') { Send-Json $ctx 200 (Vc-State); return $true }
    if ($m -eq 'GET' -and $path -eq '/gw/voice-control/models') {
        $out = New-Object System.Collections.ArrayList
        foreach ($x in (Model-List 'llm')) {
            if ($x.vision) { continue }
            $full = Model-Full 'llm' $x.path
            if ($full -and (Find-LlmVision $full)) { [void]$out.Add([ordered]@{ path = [string]$x.path; name = [string]$x.name; bytes = [long]$x.bytes; now = [bool]((Vc-OwnModel) -and (Same-Path (Get-LlmCfg 'freefall').gguf $full)) }) }
        }
        Send-Json $ctx 200 @{ models = $out.ToArray() }; return $true
    }
    if ($m -eq 'POST' -and $path -eq '/gw/voice-control/key') {
        $VcComputers.Clear()
        if ((Read-Json $ctx)['remove'] -eq $true) {
            if (Test-Path -LiteralPath $VcKeyFile) { Remove-Item -LiteralPath $VcKeyFile -Force }
            Log 'voice control: key removed'; Send-Json $ctx 200 (Vc-State); return $true
        }
        $key = Vc-New-Key; Log 'voice control: new key'
        $r = Vc-State; $r['new'] = $key; Send-Json $ctx 200 $r; return $true
    }
    if ($m -eq 'POST' -and $path -eq '/gw/voice-control/settings') {
        $d = Read-Json $ctx; $set = [ordered]@{ phoneCheck = (Vc-Setting 'phoneCheck' $true); thinking = (Vc-Setting 'thinking' $false) }
        foreach ($k in @($set.Keys)) {
            if (-not $d.ContainsKey($k)) { continue }
            if ($d[$k] -isnot [bool]) { Send-Json $ctx 400 @{ error = "$k must be true or false." }; return $true }
            $set[$k] = $d[$k]
        }
        if ($d.ContainsKey('model')) {
            $file = "$LlmCfgDir\freefall-model.json"
            if (-not [string]$d['model']) { if (Test-Path -LiteralPath $file) { Remove-Item -LiteralPath $file -Force } }
            else {
                $full = Model-Full 'llm' $d['model']; $see = ''
                if ($full -and (Test-Path -LiteralPath $full -PathType Leaf) -and -not (Test-VisionFile $full)) { $see = [string](Find-LlmVision $full) }
                if (-not $see) { Send-Json $ctx 400 @{ error = 'Pick a downloaded model that has its vision file: Freefall works from screenshots.' }; return $true }
                $chat = Get-LlmCfg 'chat'; $old = Read-LlmFile 'freefall'
                # Freefall sends one screenshot and a short list of steps. -1: llama.cpp puts what fits on the GPU.
                $cfg = [ordered]@{ name = [IO.Path]::GetFileNameWithoutExtension(((Split-Path -Leaf $full) -replace '-00001-of-\d{5}\.gguf$', '.gguf')); gguf = $full; mmproj = $see
                                   ctx = 16384; cpu_moe = -1; kv_type = [string]$chat.kv_type; server = [string]$chat.server }
                if ($old) { foreach ($k in 'ctx', 'kv_type', 'server') { if ($old[$k]) { $cfg[$k] = $old[$k] } } }
                New-Item -ItemType Directory -Force -Path $LlmCfgDir | Out-Null
                [IO.File]::WriteAllText($file, ($cfg | ConvertTo-Json -Depth 5), $Utf8)
            }
            Log "voice control model -> $(if ($d['model']) { Split-Path -Leaf ([string]$d['model']) } else { 'same as Chat' })"
        }
        $err = Set-NorthstarCfg @{ voiceControl = $set }
        if ($err) { Send-Json $ctx 500 @{ error = $err }; return $true }
        Send-Json $ctx 200 (Vc-State); return $true
    }
    return $false
}
