# Models and files, managed from the page (the Manage sheet, web\models.js). Dot-sourced by gateway.ps1 at this point.
# Two model folders: <engine>\models (Chat/Code: llama.cpp GGUF files and vision projectors) and <engine>\image-models
# (image engine: its sub-folders diffusion_models, text_encoders, vae, upscale_models...). A finished file has a
# "<file>.done" marker next to it (downloads write it; the image engine only counts files that have one).
#   GET  /gw/models                    {llm:{dir, files}, image:{dir, folders, files}, free, storage:[{key, label, path, bytes, files}],
#                                       downloads:[task]}   file: {kind, path, name, bytes, parts, complete, used:[...]}
#   POST /gw/models/download {kind, url, folder?, name?, use?:[chat|code], group?, count?, main?}    -> {task}   any https link; resumable; a Hugging Face
#                                       token in secrets\huggingface-token.txt is sent to huggingface.co only (gated models)
#                                       use: once all count downloads of a group have ended and the model (main) is
#                                       whole, it becomes Chat's / Code's model, even if the page was closed
#   POST /gw/models/cancel   {task}    stops a download and deletes its partial file
#   POST /gw/models/upload?kind=&folder=&name=   raw body (a model file) -> {ok, bytes}
#   POST /gw/models/rename   {kind, path, to}   renames the file (all parts of a split GGUF, and its .done) and every
#                                       setting that names it (chat-model.json, code-model.json, models.json)
#   POST /gw/models/delete   {kind, paths, force}   409 {error, used} when a setting uses one, unless force
#   POST /gw/models/engine-delete {key: music|voice|clip, dir, force}   deletes one part of an engine's model folder
#   POST /gw/models/use      {role: chat|code|upscale, path}   makes it Chat's or Code's model (takes effect on the next load), or
#                                       the file Upscale uses (one in image-models\upscale_models)
#   POST /gw/models/note               the page's "OK" to what it said about a changed engine
# A file a running engine holds open can't be renamed or deleted: the answer says to free the GPU first.

$ModelDirs = @{ llm = $LlmModels; image = "$Root\image-models" }
$ModelExt = '.gguf', '.safetensors', '.ckpt', '.pt', '.pth', '.bin', '.onnx'
$HfTokenFile = "$Root\secrets\huggingface-token.txt"

# A relative path inside a model folder, or $null if it isn't a plain one (no .., no drive, no odd characters).
function Model-Full($kind, $rel) {
    $base = $ModelDirs[[string]$kind]; if (-not $base) { return $null }
    $r = ([string]$rel) -replace '\\', '/'
    if (-not $r -or $r.StartsWith('/') -or $r -match '^[A-Za-z]:' -or $r -match '(^|/)\.\.?(/|$)' -or $r -match '[<>:"|?*\x00-\x1f]') { return $null }
    return Inside $base $r
}
function Model-SafeName($n) { return ((([string]$n) -replace '^.*[\\/]', '') -replace '[<>:"|?*\x00-\x1f]', '' -replace '\s+', ' ').Trim(' ', '.') }
# The files of one model: a split GGUF (name-00001-of-00003.gguf) is all its parts.
function Model-Parts($full) {
    $leaf = Split-Path -Leaf $full
    if ($leaf -match '^(.*)-00001-of-(\d{5})\.gguf$') {
        $stem = $Matches[1]; $n = $Matches[2]; $dir = Split-Path $full
        return @(1..([int]$n) | ForEach-Object { Join-Path $dir ('{0}-{1:D5}-of-{2}.gguf' -f $stem, $_, $n) } | Where-Object { Test-Path -LiteralPath $_ })
    }
    return @($full)
}
function Same-Path($a, $b) {
    if (-not $a -or -not $b) { return $false }
    if ((Split-Path -Leaf $a) -ne (Split-Path -Leaf $b)) { return $false }
    try { return [IO.Path]::GetFullPath($a) -eq [IO.Path]::GetFullPath($b) -or ((Get-Item -LiteralPath $a).LastWriteTimeUtc -eq (Get-Item -LiteralPath $b).LastWriteTimeUtc) } catch { return $false }
}
# What the app uses each image profile for: its quality buttons (models.json ui.picker, through ui.alias), Edit, Video,
# the backup and the preloaded model. A profile nothing points at is listed but not in use.
function Image-Roles {
    $ui = Get-UiConfig; $roles = @{}
    $add = { param($p, $r) if ($p -and $Profiles.Contains($p)) { if (-not $roles[$p]) { $roles[$p] = New-Object System.Collections.ArrayList }; if ($roles[$p] -notcontains $r) { [void]$roles[$p].Add($r) } } }
    foreach ($row in $ui.picker) { $k = [string]$row[0]; & $add $(if ($ui.alias.Contains($k)) { [string]$ui.alias[$k] } else { $k }) ([string]$row[1]) }
    & $add $ui.editProfile 'Edit'; foreach ($e in $ui.editModels) { & $add ([string]$e[0]) 'Edit' }; & $add 'video' 'Video'; & $add $ui.fallbackProfile 'Backup'; & $add $ui.preloadProfile 'Preloaded'
    return $roles
}
# Which settings use a model file: Chat / Code (model or vision projector), image profiles the app uses ("Image: <label>
# (<what for>)"), the preloaded image model, Upscale.
function Model-UsedBy($kind, $full, $rel) {
    $used = New-Object System.Collections.ArrayList
    if ($kind -eq 'llm') {
        foreach ($role in 'chat', 'code', 'freefall') {
            if ($role -eq 'freefall' -and -not (Vc-OwnModel)) { continue }
            $c = Get-LlmCfg $role; $label = @{ chat = 'Chat'; code = 'Code'; freefall = 'Voice Control' }[$role]
            if (Same-Path $c.gguf $full) { [void]$used.Add($label) } elseif (Same-Path $c.mmproj $full) { [void]$used.Add("$label (vision)") }
        }
    } else {
        $r = ([string]$rel) -replace '\\', '/'
        $roles = Image-Roles
        foreach ($k in $Profiles.Keys) { if ($roles[$k] -and @($Profiles[$k].models.Values) -contains $r) { [void]$used.Add("Image: $([string]$Profiles[$k].label)$(if (-not $Profiles[$k].label) { $k }) ($($roles[$k] -join ', '))") } }
        if (@($ModelsCfg.preload.Values) -contains $r -and -not $used.Count) { [void]$used.Add('Image (preloaded)') }
        if ($r -match '^upscale_models/[^/]+$') { $up = Upscaler-File; if ($up -and $r -eq "upscale_models/$(Split-Path -Leaf $up)") { [void]$used.Add('Upscale') } }
    }
    return ,$used.ToArray()
}
function Model-List($kind) {
    $base = $ModelDirs[$kind]; $out = New-Object System.Collections.ArrayList
    if (-not (Test-Path -LiteralPath $base)) { return ,$out.ToArray() }
    foreach ($f in @(Get-ChildItem -LiteralPath $base -File -Recurse -ErrorAction SilentlyContinue | Where-Object { $_.Extension -in $ModelExt } | Sort-Object FullName)) {
        $bytes = [long]$f.Length; $parts = 1
        if ($f.Name -match '-(\d{5})-of-(\d{5})\.gguf$') {
            if ([int]$Matches[1] -ne 1) { continue }
            $p = Model-Parts $f.FullName; $parts = $p.Count; $bytes = [long](($p | ForEach-Object { (Get-Item -LiteralPath $_).Length }) | Measure-Object -Sum).Sum
        }
        $rel = $f.FullName.Substring($base.Length + 1) -replace '\\', '/'
        [void]$out.Add([ordered]@{ kind = $kind; path = $rel; name = [string]$f.Name; bytes = $bytes; parts = $parts
            vision = [bool]($kind -eq 'llm' -and (Test-VisionFile $f.FullName)); complete = (Test-ModelHere $f.FullName)
            modified = [long]([DateTimeOffset]$f.LastWriteTimeUtc).ToUnixTimeMilliseconds(); used = (Model-UsedBy $kind $f.FullName $rel) })
    }
    return ,$out.ToArray()
}
# Size and file count of each place the app keeps your work. Walks the folders, so it runs off the main loop.
# Files only (links are skipped: a Hugging Face cache links snapshots to its blobs, which are counted once).
$StorageScript = {
    param($ctx, $out, $places, $engines)
    $size = { param($d) $b = [long]0; $n = 0
        if ($d -and [IO.Directory]::Exists($d)) {
            try { foreach ($f in [IO.Directory]::EnumerateFiles($d, '*', [IO.SearchOption]::AllDirectories)) {
                try { $fi = New-Object IO.FileInfo $f; if (-not ($fi.Attributes -band [IO.FileAttributes]::ReparsePoint)) { $n++; $b += $fi.Length } } catch {} } } catch {}
        }
        , @($b, $n) }
    # Voice / music / Clip engines keep their own model files: each folder and its top-level parts, read-only here.
    $eng = New-Object System.Collections.ArrayList
    foreach ($e in $engines) {
        if (-not [IO.Directory]::Exists($e.path)) { continue }
        # ArrayList, not @(foreach ...): Windows PowerShell's JSON writer refuses pipeline-wrapped items (circular reference).
        $parts = New-Object System.Collections.ArrayList
        $dirs = try { [IO.Directory]::GetDirectories($e.path) } catch { @() }   # a folder this account may not list
        foreach ($d in $dirs) {
            $z = & $size $d
            if ($z[0] -gt 0) { [void]$parts.Add([ordered]@{ dir = [string][IO.Path]::GetFileName($d); name = [string]([IO.Path]::GetFileName($d) -replace '^models--', '' -replace '--', '/'); bytes = [long]$z[0] }) }
        }
        $z = & $size $e.path
        if ($z[0] -gt 0) { [void]$eng.Add([ordered]@{ key = [string]$e.key; label = [string]$e.label; path = [string]$e.path; bytes = [long]$z[0]; used = [string]$e.used; parts = $parts.ToArray() }) }
    }
    $out['engines'] = $eng.ToArray()
    $list = New-Object System.Collections.ArrayList
    foreach ($p in $places) {
        $b = [long]0; $n = 0
        if ($p.path -and [IO.Directory]::Exists($p.path)) {
            try { foreach ($f in [IO.Directory]::EnumerateFiles($p.path, '*', [IO.SearchOption]::AllDirectories)) { $n++; try { $b += (New-Object IO.FileInfo $f).Length } catch {} } } catch {}
        }
        [void]$list.Add([ordered]@{ key = $p.key; label = $p.label; path = $p.path; bytes = $b; files = $n })
    }
    $out['storage'] = $list.ToArray()
    Add-Type -AssemblyName System.Web.Extensions
    $ser = New-Object System.Web.Script.Serialization.JavaScriptSerializer; $ser.MaxJsonLength = [int]::MaxValue
    $res = $ctx.Response
    try {
        $code = 200
        try { $txt = $ser.Serialize($out) } catch { $code = 500; $txt = $ser.Serialize(@{ error = "Could not send the model list: $($_.Exception.Message)" }) }
        $buf = [Text.Encoding]::UTF8.GetBytes($txt)
        $res.StatusCode = $code; $res.ContentType = 'application/json; charset=utf-8'; $res.ContentLength64 = $buf.Length
        $res.OutputStream.Write($buf, 0, $buf.Length)
    } catch {} finally { try { $res.Close() } catch {} }
}
# A download: streamed to <file>.part (resumes one left by a cancelled run? no: Cancel deletes it), then renamed and
# marked .done. Runs in the work pool; $s is shared with the main loop for progress and Cancel.
$ModelDownloadScript = {
    param($url, $dest, $token, $reserve, $s, $allowLan, $stallSec, $sha)
    $part = "$dest.part"; $c = $null
    # A target is allowed when it is a public http/https address: loopback and link-local never are (they reach
    # this PC's own services), and private LAN ranges only with downloadAllowLan in northstar.json.
    $checkTarget = {
        param($u)
        if ($u.Scheme -notin 'http', 'https') { throw 'Only http and https downloads are allowed.' }
        $ips = @()
        try { $ips = @([Net.DNS]::GetHostAddresses($u.Host)) } catch { throw "The address '$($u.Host)' could not be looked up." }
        foreach ($ip in $ips) {
            if ($ip.IsIPv4MappedToIPv6) { $ip = $ip.MapToIPv4() }   # ::ffff:127.0.0.1 is 127.0.0.1
            $b = $ip.GetAddressBytes()
            if ([Net.IPAddress]::IsLoopback($ip) -or $ip.Equals([Net.IPAddress]::IPv6Any) -or ($b.Length -eq 4 -and $b[0] -eq 0)) { throw 'Downloads to this computer itself are not allowed.' }
            if ($b.Length -eq 4) {
                if ($b[0] -eq 169 -and $b[1] -eq 254) { throw 'Downloads to link-local addresses are not allowed.' }
                if (($b[0] -eq 10) -or ($b[0] -eq 172 -and $b[1] -ge 16 -and $b[1] -le 31) -or ($b[0] -eq 192 -and $b[1] -eq 168) -or ($b[0] -eq 100 -and ($b[1] -band 0xC0) -eq 64)) {   # 100.64/10: Tailscale, this computer's own tailnet address too
                    if (-not $allowLan) { throw 'Downloads to private (LAN) addresses are off. Turn on downloadAllowLan in northstar.json to allow them.' }
                }
            }
            elseif ($b[0] -eq 0xFE -and (($b[1] -band 0xC0) -eq 0x80)) { throw 'Downloads to link-local addresses are not allowed.' }
            elseif (($b[0] -band 0xFE) -eq 0xFC) {
                if (-not $allowLan) { throw 'Downloads to private (LAN) addresses are off. Turn on downloadAllowLan in northstar.json to allow them.' }
            }
        }
    }
    try {
        Add-Type -AssemblyName System.Net.Http
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        # Redirects are followed by hand (at most four), every target checked: a pasted link can't 302 the gateway
        # into its own internal services. The client's own timeout stays infinite so a long body read is never cut;
        # the waits below cap the start (10 minutes) and any stall (downloadStallSec in northstar.json).
        $h = New-Object System.Net.Http.HttpClientHandler; $h.AllowAutoRedirect = $false
        $c = New-Object System.Net.Http.HttpClient $h; $c.Timeout = [Threading.Timeout]::InfiniteTimeSpan
        $c.DefaultRequestHeaders.UserAgent.ParseAdd('Northstar-Studio/1.0')
        $u = $url; $r = $null; $code = 0
        for ($hop = 0; ; $hop++) {
            $cu = [Uri]$u
            & $checkTarget $cu
            $m = New-Object System.Net.Http.HttpRequestMessage 'GET', $u
            # The token goes to huggingface.co only, never to a redirect target: a CDN fetches with a signed URL, no token.
            if ($token -and $cu.Scheme -eq 'https' -and $cu.Host -eq 'huggingface.co') { $m.Headers.Authorization = New-Object System.Net.Http.Headers.AuthenticationHeaderValue 'Bearer', $token }
            $t = $c.SendAsync($m, [System.Net.Http.HttpCompletionOption]::ResponseHeadersRead)
            if (-not $t.Wait(600000)) { throw 'The site took more than 10 minutes to answer; the download was stopped.' }
            $r = $t.Result
            $code = [int]$r.StatusCode
            if ($code -in 301, 302, 303, 307, 308) {
                $loc = $r.Headers.Location
                if (-not $loc) { throw "The download failed: HTTP $code with no new address." }
                $u = $(if ($loc.IsAbsoluteUri) { $loc.AbsoluteUri } else { (New-Object Uri ($r.RequestMessage.RequestUri, $loc)).AbsoluteUri })
                $r.Dispose(); $r = $null
                if ($hop -ge 4) { throw 'The download was redirected too many times; it was stopped.' }
                continue
            }
            break
        }
        if ($code -eq 401 -or $code -eq 403) { throw "The site said no (HTTP $code). A gated Hugging Face model needs you to accept its terms on the site and a token in secrets\huggingface-token.txt." }
        if (-not $r.IsSuccessStatusCode) { throw "The download failed: HTTP $code." }
        $total = $r.Content.Headers.ContentLength; if ($total) { $s.total = [long]$total }
        $free = $null; try { $free = [long](New-Object IO.DriveInfo ([IO.Path]::GetPathRoot($dest))).AvailableFreeSpace } catch {}
        if ($total -and $free -ne $null -and $free -lt [long]$total + $reserve) { throw "Not enough free space: this file is $([Math]::Round($total / 1GB, 1)) GB." }
        [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($dest))
        $src = $r.Content.ReadAsStreamAsync().Result; $fs = [IO.File]::Create($part)
        $cts = New-Object System.Threading.CancellationTokenSource
        try {
            $buf = New-Object byte[] 4194304
            $stallMs = [int]$stallSec * 1000
            while ($true) {
                if ($s.cancel) { throw 'Cancelled.' }
                # A server that accepts the connection and then sends nothing is cut off after downloadStallSec,
                # so it cannot hold a work-pool slot for good.
                $rt = $src.ReadAsync($buf, 0, $buf.Length, $cts.Token)
                if (-not $rt.Wait($stallMs)) { try { $cts.Cancel() } catch {}; throw "The download sent no bytes for $([int]$stallSec) seconds; it was stopped." }
                $n = $rt.Result
                if ($n -le 0) { break }
                $fs.Write($buf, 0, $n); $s.bytes += $n
            }
        } finally { $cts.Dispose(); $fs.Dispose(); $src.Dispose() }
        if ($total -and $s.bytes -ne $total) { throw "The download stopped early ($([Math]::Round($s.bytes / 1MB)) of $([Math]::Round($total / 1MB)) MB)." }
        # A file whose SHA-256 the source published (Hugging Face and ModelScope list it) must match it.
        if ($sha) {
            $s.stage = 'checking'; $hs = [IO.File]::OpenRead($part)
            try { $got = -join ([Security.Cryptography.SHA256]::Create().ComputeHash($hs) | ForEach-Object { $_.ToString('x2') }) } finally { $hs.Dispose() }
            if ($got -ne ([string]$sha).ToLowerInvariant()) { throw "The download didn't match its SHA-256 checksum, so it was deleted. Try again; if it happens again, the file on the site may have changed." }
        }
        if ([IO.File]::Exists($dest)) { [IO.File]::Delete($dest) }
        [IO.File]::Move($part, $dest)
        [IO.File]::WriteAllText("$dest.done", '')
        $s.stage = 'done'
    } catch {
        $e = $_.Exception; while ($e.InnerException) { $e = $e.InnerException }
        $s.error = "$($e.Message)"; try { if ([IO.File]::Exists($part)) { [IO.File]::Delete($part) } } catch {}
    } finally { if ($c) { $c.Dispose() }; $s.finished = $true }
}
# Starts one model file download as a task (the page shows it in Manage). $sha: the SHA-256 it must match, or $null.
function Start-ModelDownload($kind, $url, $rel, $name, $sha, $extra) {
    $u = [Uri]$url; $full = Model-Full $kind $rel
    $token = $null; if ($u.Host -eq 'huggingface.co' -and (Test-Path -LiteralPath $HfTokenFile)) { $token = ([IO.File]::ReadAllText($HfTokenFile)).Trim() }
    $sync = [hashtable]::Synchronized(@{ bytes = [long]0; total = [long]0; error = $null; finished = $false; cancel = $false; stage = 'starting' })
    $x = @{ sync = $sync; kind2 = $kind; path = $rel; full = $full; name = $name }; foreach ($k in $extra.Keys) { $x[$k] = $extra[$k] }
    $t = New-Task 'model' $x
    $t.stage = 'starting'
    $t.job = Start-Work $ModelDownloadScript @($u.AbsoluteUri, $full, $token, [long]$DiskReserve, $sync, $Limits.downloadAllowLan, $Limits.downloadStallSec, $sha)
    Log "model download: $($u.Host) -> $kind $rel"
    return $t
}
function Tick-ModelDownload($t) {
    $s = $t.sync
    $t.progress = if ($s.total) { [Math]::Round(100.0 * $s.bytes / $s.total) } else { $null }
    $t.stage = if ($s.stage -eq 'checking') { 'checking the file' } else { "downloading $([Math]::Round($s.bytes / 1GB, 2)) GB$(if ($s.total) { " of $([Math]::Round($s.total / 1GB, 2)) GB" })" }
    if (-not $s.finished) { return }
    if ($s.error) { if ($s.cancel) { $t.status = 'cancelled'; $t.error = 'Cancelled.'; $t.finished = Get-Date; Log "model download cancelled: $($t.name)" } else { Fail-Task $t $s.error "the model download: $(Error-Kind $s.error)" } }
    else {
        $t.status = 'done'; $t.finished = Get-Date; $t.stage = 'done'; Log "model downloaded: $($t.kind2) $($t.path)"
        if (-not $t.quiet) { [void](Notify 'studio' 'Model downloaded' $t.name 'studio') }   # quiet: a pick of many files says so once
    }
    if ($t.use) { Use-FinishedModel $t.group }
    if ($t.picker) { Finish-PickerInstall $t.picker }   # gw\picker.ps1
    if ($t.apicker) { Finish-AudioPick $t.apicker }     # gw\picker-audio.ps1
    if ($t.status -eq 'done' -and $t.kind2 -eq 'llm') { Update-OcModels }
}
# A model downloaded "for Chat / Code" is several files (parts, a vision file). When the last one has ended, switch to
# it if every part of the model arrived (a missing vision file only means it can't see images).
function Use-FinishedModel($group) {
    $g = @($Tasks.Values | Where-Object { $_.kind -eq 'model' -and $_.group -eq $group })
    $main = $g | Where-Object { $_.main } | Select-Object -First 1
    if (-not $main -or $g.Count -lt $main.files -or @($g | Where-Object { $_.status -eq 'running' }).Count) { return }
    $want = if ($main.full -match '-00001-of-(\d{5})\.gguf$') { [int]$Matches[1] } else { 1 }
    $have = @(Model-Parts $main.full | Where-Object { (Test-Path -LiteralPath $_) -and (Test-Path -LiteralPath "$_.done") }).Count
    if ($have -ne $want) { Log "model not switched: $($main.name) is incomplete ($have of $want parts)"; return }
    foreach ($role in $main.use) { [void](Set-LlmModel $role $main.full) }
}
# Rewrites a setting's value everywhere a file name appears in models.json, keeping the file as you wrote it.
function Rename-InModelsJson($old, $new) {
    $f = "$LlmCfgDir\models.json"
    if (-not (Test-Path -LiteralPath $f)) { return }
    $txt = [IO.File]::ReadAllText($f)
    $q = { param($v) '"' + ($v -replace '\\', '\\' -replace '"', '\"') + '"' }
    $t2 = $txt.Replace((& $q $old), (& $q $new))
    if ($t2 -cne $txt) { [IO.File]::WriteAllText($f, $t2, (New-Object Text.UTF8Encoding $false)); $script:ModelsCfg = Get-ModelsCfg; $script:Profiles = $ModelsCfg.profiles }
}
function Set-LlmFileSetting($role, $key, $value) {
    $d = Read-LlmFile $role; $cfg = [ordered]@{}
    if ($d) { foreach ($k in $d.Keys) { $cfg[$k] = $d[$k] } }
    $cfg[$key] = $value
    New-Item -ItemType Directory -Force -Path $LlmCfgDir | Out-Null
    [IO.File]::WriteAllText("$LlmCfgDir\$role-model.json", ($cfg | ConvertTo-Json -Depth 5), $Utf8)
    $ModelCache.at = [DateTime]::MinValue
}
# Writes the downloaded models into OpenCode's settings, so its own chooser lists them (mode.ps1 rules: no restart, OpenCode
# reads the file again by itself).
function Update-OcModels {
    Start-Process -FilePath 'powershell.exe' -WindowStyle Hidden -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "$Root\mode.ps1", 'rules') | Out-Null
}
# Makes a model file Chat's or Code's (chat-model.json / code-model.json). Its own name and the vision projector that
# belongs to it (the vision file sharing the longest name prefix, >= 16 characters) come along; what was tuned for the
# old model is dropped: its flags, and how many layers of experts stay in memory (-1: llama.cpp places the new one). Picking the other role's model copies its name and server settings too, so Chat and Code share one
# llama-server (no reload on switch). Back to the default model clears the overrides.
function Set-LlmModel($role, $full) {
    $other = if ($role -eq 'chat') { 'code' } else { 'chat' }
    $file = Split-Path -Leaf $full
    $d = Read-LlmFile $role; $cfg = [ordered]@{}
    if ($d) { foreach ($k in $d.Keys) { $cfg[$k] = $d[$k] } }
    $def = Get-LlmDefault
    if ($full -eq $def.gguf) { $cfg.Remove('gguf'); $cfg.Remove('name'); $cfg.Remove('mmproj') }
    else {
        $cfg['gguf'] = $full; $cfg['name'] = [IO.Path]::GetFileNameWithoutExtension(($file -replace '-00001-of-\d{5}\.gguf$', '.gguf'))
        $cfg['mmproj'] = Find-LlmVision $full
        # The first model on this PC: nobody has tuned it for this card yet, so let llama.cpp place it.
        if (-not ($d -and $d['gguf']) -and -not $cfg.Contains('cpu_moe')) { $cfg['cpu_moe'] = -1 }
    }
    if ((Get-LlmCfg $role).gguf -ne $full) { foreach ($k in 'extra_args', 'cpu_moe') { if ($cfg.Contains($k)) { $cfg.Remove($k) } }; if ($full -ne $def.gguf) { $cfg['cpu_moe'] = -1 } }
    $o = Get-LlmCfg $other
    if ($full -eq $o.gguf) { foreach ($k in 'name', 'ctx', 'cpu_moe', 'kv_type', 'extra_args') { $cfg[$k] = $o[$k] } }
    New-Item -ItemType Directory -Force -Path $LlmCfgDir | Out-Null
    [IO.File]::WriteAllText("$LlmCfgDir\$role-model.json", ($cfg | ConvertTo-Json -Depth 5), $Utf8)
    $ModelCache.at = [DateTime]::MinValue
    Log "$role model -> $file"
    if ($role -eq 'code') { Update-OcModels }
    return (Get-LlmCfg $role)
}
# Voice / music / Clip engines keep their own model files (listed read-only in /gw/models, deletable one part at a time).
function Engine-ModelDirs {
    $hub = if ($env:HF_HOME) { "$env:HF_HOME\hub" } else { Join-Path $env:USERPROFILE '.cache\huggingface\hub' }
    return @(
        @{ key = 'music'; label = 'Music engine models'; path = "$Root\audio\ace-step\checkpoints"; used = 'Music' },
        @{ key = 'voice'; label = 'Voice engine models (Hugging Face download cache)'; path = $hub; used = 'Voice' },
        @{ key = 'clip'; label = 'Clip speech-to-text models'; path = "$Root\clip\hf\hub"; used = 'Clip' })
}
$InUseMsg = 'An engine is using this file right now. Free the GPU (the power button at the top) and try again.'

# Chat and Code could run on another engine, Magnitude, until 2026-12-30. A computer whose settings still say so goes on with llama.cpp by
# itself, at the first start of the gateway. What Northstar had started of it and left running is ended: it has port 8099 and the graphics
# card. The program, its models and one that you opened yourself are not touched. The page says it once (engineNote), until its OK.
function Stop-OldMagnitude {
    $flag = "$Root\logs\magnitude-started.txt"; $at = $null; $end = @()
    $all = @(Get-CimInstance Win32_Process -Filter "Name='powershell.exe' OR Name='pwsh.exe' OR Name='magnitude.exe'" -ErrorAction SilentlyContinue)
    $end += @($all | Where-Object { $_.Name -ne 'magnitude.exe' -and $_.CommandLine -like "*$Root\tools\magnitude-bridge.ps1*" })
    if (Test-Path -LiteralPath $flag) {   # written right after Northstar started one
        try { $at = [DateTime]::Parse([IO.File]::ReadAllText($flag).Trim(), [Globalization.CultureInfo]::InvariantCulture) } catch {}
        if ($at) { $end += @($all | Where-Object { $_.Name -eq 'magnitude.exe' -and [Math]::Abs(($_.CreationDate - $at).TotalSeconds) -le 60 }) }
        Remove-Item -LiteralPath $flag -Force -ErrorAction SilentlyContinue
    }
    foreach ($p in $end) { Log "$($p.Name) ($($p.ProcessId)) still ran for Chat on Magnitude: it is ended"; $ErrorActionPreference = 'Continue'; & "$env:SystemRoot\System32\taskkill.exe" /PID $p.ProcessId /T /F 2>&1 | Out-Null }
    return [bool]@(Get-Process magnitude -ErrorAction SilentlyContinue).Count
}
function Move-FromMagnitude {
    $was = [string]$NorthstarCfg['llmEngine'] -eq 'magnitude'
    if (-not $was -and -not (Test-Path -LiteralPath "$Root\logs\magnitude-started.txt")) { return }
    $runs = Stop-OldMagnitude; if (-not $was) { return }
    # Never without a model: the other role's, else the one that was downloaded last.
    $here = { param($f) $f -and (Test-Path -LiteralPath $f) }
    foreach ($role in 'chat', 'code') {
        if (& $here (Get-LlmCfg $role).gguf) { continue }
        $f = (Get-LlmCfg $(if ($role -eq 'chat') { 'code' } else { 'chat' })).gguf
        if (-not (& $here $f)) { $f = @((Get-LlmModels) | Where-Object { $_.complete } | Sort-Object { (Get-Item -LiteralPath $_.full).LastWriteTime } -Descending | ForEach-Object { $_.full })[0] }
        if ($f) { [void](Set-LlmModel $role $f) }
    }
    $c = Get-LlmCfg 'chat'
    $say = if (-not (& $here $c.server)) { 'Magnitude is no longer part of Northstar, and llama.cpp, which runs Chat and Code now, is not here yet. Add Chat in Settings > Add or remove features.' }
           elseif (& $here $c.gguf) { "Magnitude is no longer part of Northstar, so Chat and Code now run on llama.cpp ($($c.name))." }
           else { 'Magnitude is no longer part of Northstar. Add a model for Chat in Settings > Add a model, and it runs on llama.cpp.' }
    if ($runs) { $say += ' Magnitude is still open on your computer and may hold the graphics card: close it there.' }
    $bad = Set-NorthstarCfg ([ordered]@{ llmEngine = $null; magnitude = $null; _engine_readme = $null; engineNote = $say })
    $ModelCache.at = [DateTime]::MinValue
    Log $(if ($bad) { "moving to llama.cpp: $bad" } else { $say })
}
function Handle-Models($ctx, $m, $path) {
    $req = $ctx.Request
    if ($m -eq 'POST' -and $path -eq '/gw/models/note') { $bad = Set-NorthstarCfg @{ engineNote = $null }; if ($bad) { Send-Json $ctx 409 @{ error = $bad } } else { Send-Json $ctx 200 @{ ok = $true } }; return $true }
    if ($m -eq 'GET' -and $path -eq '/gw/models') {
        $free = Get-FreeBytes $ModelDirs.llm
        # The folders the image engine reads, there or not yet (a download or an upload makes them), and any other one there.
        $folders = [string[]]@(@('diffusion_models', 'text_encoders', 'vae', 'upscale_models') + @(if (Test-Path -LiteralPath $ModelDirs.image) { Get-ChildItem -LiteralPath $ModelDirs.image -Directory -ErrorAction SilentlyContinue | ForEach-Object { [string]$_.Name } }) | Select-Object -Unique)
        $dl = @($Tasks.Values | Where-Object { $_.kind -eq 'model' -and ($_.status -eq 'running' -or ((Get-Date) - $_.finished).TotalMinutes -lt 5) } | ForEach-Object {
            [ordered]@{ id = $_.id; kind = $_.kind2; name = $_.name; status = $_.status; stage = $_.stage; progress = $_.progress; error = $_.error; use = [string[]]@($_.use | Where-Object { $_ }) } })
        $out = [ordered]@{ llm = [ordered]@{ dir = [string]$ModelDirs.llm; files = (Model-List 'llm') }
                           image = [ordered]@{ dir = [string]$ModelDirs.image; folders = $folders; files = (Model-List 'image') }
                           free = $free; downloads = $dl; hf_token = [bool](Test-Path -LiteralPath $HfTokenFile) }
        $places = @(
            @{ key = 'studio'; label = 'Studio creations'; path = [string]$NorthstarPaths.studio },
            @{ key = 'chats'; label = 'Chats'; path = [string]$NorthstarPaths.chats },
            @{ key = 'code'; label = 'Code projects'; path = [string]$NorthstarPaths.code },
            @{ key = 'models'; label = 'Chat and Code models'; path = [string]$ModelDirs.llm },
            @{ key = 'image-models'; label = 'Image models'; path = [string]$ModelDirs.image })
        Start-Work $StorageScript @($ctx, $out, $places, (Engine-ModelDirs)) | Out-Null; return $true
    }
    if ($m -ne 'POST') { return $false }
    if ($path -eq '/gw/models/download') {
        $data = Read-Json $ctx; $kind = [string]$data['kind']
        if ($kind -notin 'llm', 'image') { Send-Json $ctx 400 @{ error = 'kind must be llm or image.' }; return $true }
        $u = $null
        if (-not [Uri]::TryCreate(([string]$data['url']).Trim(), [UriKind]::Absolute, [ref]$u) -or $u.Scheme -ne 'https') { Send-Json $ctx 400 @{ error = 'Paste the full https:// link to the file.' }; return $true }
        # A Hugging Face page link (/blob/) becomes its download link (/resolve/).
        if ($u.Host -eq 'huggingface.co' -and $u.AbsolutePath -match '/blob/') { $u = [Uri]($u.AbsoluteUri -replace '/blob/', '/resolve/') }
        $name = Model-SafeName $(if ([string]$data['name']) { $data['name'] } else { [Uri]::UnescapeDataString($u.Segments[-1]) })
        if (-not $name -or [IO.Path]::GetExtension($name).ToLowerInvariant() -notin $ModelExt) { Send-Json $ctx 400 @{ error = "Give it a model file name ending in $($ModelExt -join ', ')." }; return $true }
        $rel = if ($kind -eq 'image' -and [string]$data['folder']) { (Model-SafeName $data['folder']) + '/' + $name } else { $name }
        $full = Model-Full $kind $rel
        if (-not $full) { Send-Json $ctx 400 @{ error = 'Bad file name.' }; return $true }
        if (Test-Path -LiteralPath $full) { Send-Json $ctx 409 @{ error = "There is already a model called $rel. Rename or delete it first." }; return $true }
        if (@($Tasks.Values | Where-Object { $_.kind -eq 'model' -and $_.status -eq 'running' -and $_.full -eq $full }).Count) { Send-Json $ctx 409 @{ error = 'That file is already downloading.' }; return $true }
        $use = @(@($data['use']) | Where-Object { $_ -in 'chat', 'code' }); $group = [string]$data['group']; $count = $data['count']
        if ($use.Count -and ($kind -ne 'llm' -or $group -notmatch '^[\w-]{1,40}$' -or $count -isnot [int] -or $count -lt 1)) { Send-Json $ctx 400 @{ error = 'use needs kind llm, a group and a count.' }; return $true }
        $t = Start-ModelDownload $kind $u.AbsoluteUri $rel $name $null @{ use = $use; group = $group; files = $count; main = [bool]$data['main'] }
        Send-Json $ctx 202 ([ordered]@{ task = $t.id; path = $rel }); return $true
    }
    if ($path -eq '/gw/models/cancel') {
        $t = $Tasks[[string](Read-Json $ctx)['task']]
        if (-not $t -or $t.kind -ne 'model') { Send-Json $ctx 404 @{ error = 'unknown download' }; return $true }
        $t.sync.cancel = $true
        Send-Json $ctx 200 @{ ok = $true }; return $true
    }
    if ($path -eq '/gw/models/upload') {
        $q = [Web.HttpUtility]::ParseQueryString($req.Url.Query); $kind = [string]$q['kind']
        $name = Model-SafeName $q['name']
        if ($kind -notin 'llm', 'image' -or -not $name -or [IO.Path]::GetExtension($name).ToLowerInvariant() -notin $ModelExt) { Send-Json $ctx 400 @{ error = "Choose a model file ($($ModelExt -join ', '))." }; return $true }
        $rel = if ($kind -eq 'image' -and [string]$q['folder']) { (Model-SafeName $q['folder']) + '/' + $name } else { $name }
        $full = Model-Full $kind $rel
        if (-not $full) { Send-Json $ctx 400 @{ error = 'Bad file name.' }; return $true }
        if (Test-Path -LiteralPath $full) { Send-Json $ctx 409 @{ error = "There is already a model called $rel. Rename or delete it first." }; return $true }
        $free = Get-FreeBytes $ModelDirs[$kind]
        # Free space unknown (the drive check failed): refuse, never fall back to "unlimited".
        if ($free -eq $null -or $free -le $DiskReserve) { Send-Json $ctx 507 @{ error = 'Not enough free space on your computer for this file (or the free space could not be checked).' }; return $true }
        $limit = $free - $DiskReserve
        if ($req.ContentLength64 -gt $limit) { Send-Json $ctx 507 @{ error = 'Not enough free space on your computer for this file.' }; return $true }
        Log "model upload: $kind $rel ($([Math]::Round([Math]::Max($req.ContentLength64, 0) / 1MB)) MB)"
        Start-Work $UploadScript @($ctx, $full, [long]$limit, "$full.done") | Out-Null; return $true
    }
    if ($path -eq '/gw/models/use') {
        $data = Read-Json $ctx; $role = [string]$data['role']
        if ($role -eq 'upscale') {
            $full = Model-Full 'image' $data['path']
            if (-not $full -or "$($data['path'])" -notmatch '^upscale_models[\\/][^\\/]+\.(pth|safetensors)$' -or -not (Test-Path -LiteralPath "$full.done")) { Send-Json $ctx 404 @{ error = 'No such upscaler: a finished .pth or .safetensors file in the upscale_models folder.' }; return $true }
            $name = [IO.Path]::GetFileNameWithoutExtension($full); $bad = Set-Upscaler $name; if ($bad) { Send-Json $ctx 409 @{ error = $bad }; return $true }
            Send-Json $ctx 200 ([ordered]@{ ok = $true; role = $role; name = $name }); return $true
        }
        if ($role -notin 'chat', 'code') { Send-Json $ctx 400 @{ error = 'role must be chat, code or upscale.' }; return $true }
        $full = Model-Full 'llm' $data['path']
        if (-not $full -or -not (Test-Path -LiteralPath $full -PathType Leaf) -or (Test-VisionFile $full)) { Send-Json $ctx 404 @{ error = 'No such model.' }; return $true }
        $r = Set-LlmModel $role $full
        Send-Json $ctx 200 ([ordered]@{ ok = $true; role = $role; name = [string]$r.name }); return $true
    }
    if ($path -eq '/gw/models/rename') {
        $data = Read-Json $ctx; $kind = [string]$data['kind']
        $full = Model-Full $kind $data['path']
        if (-not $full -or -not (Test-Path -LiteralPath $full -PathType Leaf)) { Send-Json $ctx 404 @{ error = 'No such model.' }; return $true }
        $to = Model-SafeName $data['to']; $oldLeaf = Split-Path -Leaf $full
        $split = $oldLeaf -match '^(.*)-00001-of-(\d{5})\.gguf$'; $n = if ($split) { $Matches[2] } else { $null }
        if ($split) { $to = $to -replace '(-\d{5}-of-\d{5})?\.gguf$', '' } elseif ([IO.Path]::GetExtension($to) -ne [IO.Path]::GetExtension($oldLeaf)) { $to = $to + [IO.Path]::GetExtension($oldLeaf) }
        if (-not ($to -replace '\.[^.]+$', '')) { Send-Json $ctx 400 @{ error = 'Type a new name.' }; return $true }
        $dir = Split-Path $full
        $moves = @(foreach ($p in (Model-Parts $full)) {
            $nl = if ($split) { (Split-Path -Leaf $p) -replace '^.*(-\d{5}-of-\d{5}\.gguf)$', "$to`$1" } else { $to }
            ,@($p, (Join-Path $dir $nl)) })
        foreach ($mv in $moves) { if ((Test-Path -LiteralPath $mv[1]) -and $mv[1] -ne $mv[0]) { Send-Json $ctx 409 @{ error = "There is already a model called $(Split-Path -Leaf $mv[1])." }; return $true } }
        $done = @()
        try {
            foreach ($mv in $moves) {
                [IO.File]::Move($mv[0], $mv[1]); $done += ,$mv
                if (Test-Path -LiteralPath "$($mv[0]).done") { [IO.File]::Move("$($mv[0]).done", "$($mv[1]).done") }
            }
        } catch {
            foreach ($mv in $done) { try { [IO.File]::Move($mv[1], $mv[0]); if (Test-Path -LiteralPath "$($mv[1]).done") { [IO.File]::Move("$($mv[1]).done", "$($mv[0]).done") } } catch {} }   # all or nothing
            Send-Json $ctx 409 @{ error = $InUseMsg }; return $true
        }
        $newFull = $moves[0][1]
        if ($kind -eq 'llm') {
            # GetFileName, not Split-Path -Leaf: a role with no model or no vision file has "" here, which Split-Path refuses
            # (it threw after the file was moved, so the other role kept pointing at the old name).
            foreach ($role in 'chat', 'code', 'freefall') {
                $c = Get-LlmCfg $role
                if ([IO.Path]::GetFileName($c.gguf) -eq $oldLeaf -and -not (Test-Path -LiteralPath $c.gguf)) { Set-LlmFileSetting $role 'gguf' $newFull; if ((Read-LlmFile $role)['name'] -eq [IO.Path]::GetFileNameWithoutExtension($oldLeaf)) { Set-LlmFileSetting $role 'name' ([IO.Path]::GetFileNameWithoutExtension($newFull)) } }
                if ([IO.Path]::GetFileName($c.mmproj) -eq $oldLeaf -and -not (Test-Path -LiteralPath $c.mmproj)) { Set-LlmFileSetting $role 'mmproj' $newFull }
            }
        } else {
            $base = $ModelDirs.image
            Rename-InModelsJson ($full.Substring($base.Length + 1) -replace '\\', '/') ($newFull.Substring($base.Length + 1) -replace '\\', '/')
            # Upscale names its file without folder and ending.
            if ((Split-Path -Leaf $dir) -eq 'upscale_models' -and [string](Get-UiConfig).upscaler -eq [IO.Path]::GetFileNameWithoutExtension($oldLeaf)) { [void](Set-Upscaler ([IO.Path]::GetFileNameWithoutExtension($newFull))) }
        }
        Log "model renamed: $kind $oldLeaf -> $(Split-Path -Leaf $newFull)"
        if ($kind -eq 'llm') { Update-OcModels }
        Send-Json $ctx 200 ([ordered]@{ ok = $true; path = ($newFull.Substring($ModelDirs[$kind].Length + 1) -replace '\\', '/') }); return $true
    }
    if ($path -eq '/gw/models/engine-delete') {
        $data = Read-Json $ctx; $key = [string]$data['key']; $dir = [string]$data['dir']
        $e = Engine-ModelDirs | Where-Object { $_.key -eq $key } | Select-Object -First 1
        if (-not $e -or -not $dir -or $dir -match '[\\/:*?"<>|]' -or $dir -in '.', '..') { Send-Json $ctx 400 @{ error = 'Bad request.' }; return $true }
        $full = Join-Path $e.path $dir
        $di = New-Object IO.DirectoryInfo $full
        if (-not $di.Exists -or ($di.Attributes -band [IO.FileAttributes]::ReparsePoint)) { Send-Json $ctx 404 @{ error = 'No such model.' }; return $true }
        # A junction nested inside the folder would make the delete walk reach outside it: refuse, delete nothing.
        $stack = New-Object System.Collections.Stack; $stack.Push($full)
        while ($stack.Count) {
            $cur = $stack.Pop()
            try { $subs = [IO.Directory]::EnumerateDirectories($cur) } catch { $subs = @() }
            foreach ($sd in @($subs)) {
                $sdi = New-Object IO.DirectoryInfo $sd
                if ($sdi.Attributes -band [IO.FileAttributes]::ReparsePoint) { Send-Json $ctx 409 @{ error = "This folder contains a link ('$sd'), so it can only be deleted outside Northstar." }; return $true }
                $stack.Push($sd)
            }
        }
        $run = Engine-Running
        if (-not $data['force'] -and $key -in 'voice', 'music' -and $run[$key]) { Send-Json $ctx 409 ([ordered]@{ error = 'in-use'; used = @([ordered]@{ path = $dir; used = @([string]$e.used) }) }); return $true }
        try { $di.Delete($true); Log "engine model deleted: $key $dir"; Send-Json $ctx 200 ([ordered]@{ ok = $true; deleted = @($dir); failed = @() }) }
        catch { Send-Json $ctx 200 ([ordered]@{ ok = $true; deleted = @(); failed = @([ordered]@{ path = $dir; error = $InUseMsg }) }) }
        return $true
    }
    if ($path -eq '/gw/models/delete') {
        $data = Read-Json $ctx; $kind = [string]$data['kind']; $gone = New-Object System.Collections.ArrayList; $failed = New-Object System.Collections.ArrayList
        $items = @(foreach ($p in @($data['paths'])) { $f = Model-Full $kind $p; if ($f -and (Test-Path -LiteralPath $f -PathType Leaf)) { @{ rel = [string]$p; full = $f } } })
        if (-not $items.Count) { Send-Json $ctx 404 @{ error = 'No such model.' }; return $true }
        if (-not $data['force']) {
            $used = @(foreach ($it in $items) { $u = Model-UsedBy $kind $it.full $it.rel; if ($u.Count) { [ordered]@{ path = $it.rel; used = $u } } })
            if ($used.Count) { Send-Json $ctx 409 ([ordered]@{ error = 'in-use'; used = $used }); return $true }
        }
        foreach ($it in $items) {
            try { foreach ($p in (Model-Parts $it.full)) { [IO.File]::Delete($p); if (Test-Path -LiteralPath "$p.done") { [IO.File]::Delete("$p.done") } }; [void]$gone.Add($it.rel); Log "model deleted: $kind $($it.rel)" }
            catch { [void]$failed.Add([ordered]@{ path = $it.rel; error = $InUseMsg }) }
        }
        if ($kind -eq 'llm' -and $gone.Count) { Update-OcModels }
        Send-Json $ctx 200 ([ordered]@{ ok = $true; deleted = $gone.ToArray(); failed = $failed.ToArray() }); return $true
    }
    return $false
}
