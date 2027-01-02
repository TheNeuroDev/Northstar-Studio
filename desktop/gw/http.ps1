# App icons, HTTP helpers (Send, Send-File with ranges/ETags), non-blocking waits, request bodies, proxy/relay to engines.
# Dot-sourced by gateway.ps1 at this point (shares its variables and functions). Map: AGENTS.md "Code map".

# App icons: files in desktop\web (favicon.ico, icon.svg, icon-192/512.png, apple-touch-icon.png, startup-WxH.png), made by
# scripts\make-icon.py with the shortcut icon northstar-icon.ico, so they all match. routes.ps1 serves them.

# ---------------- HTTP helpers ----------------
$Mime = @{ '.html' = 'text/html; charset=utf-8'; '.png' = 'image/png'; '.jpg' = 'image/jpeg'; '.jpeg' = 'image/jpeg'
           '.webp' = 'image/webp'; '.webmanifest' = 'application/manifest+json'; '.json' = 'application/json'
           '.svg' = 'image/svg+xml'; '.ico' = 'image/x-icon'; '.js' = 'text/javascript'; '.css' = 'text/css'
           '.webm' = 'video/webm'; '.mp4' = 'video/mp4'; '.avi' = 'video/x-msvideo'
           '.mp3' = 'audio/mpeg'; '.wav' = 'audio/wav'; '.flac' = 'audio/flac'; '.ogg' = 'audio/ogg'; '.opus' = 'audio/ogg' }

# Compression: text answers (the page, scripts, styles, JSON) go out gzipped when the browser accepts it. A phone on the
# Tailscale relay otherwise downloads about 1 MB of scripts and styles on its first visit and after every deploy
# (about 340 KB gzipped). Pictures, video and audio are already compressed and are never touched.
$GzTypes = '^(text/|application/(json|javascript|manifest\+json)|image/svg\+xml)'
$GzMin = 1024   # smaller answers aren't worth it
$GzCache = @{}  # script/style file content hash -> its gzipped bytes (Send-Asset), so each file is compressed once per deploy
function Accepts-Gzip($ctx) { $a = [string]$ctx.Request.Headers['Accept-Encoding']; return ($a -match '(^|,)\s*gzip\b' -and $a -notmatch 'gzip\s*;\s*q\s*=\s*0(\.0*)?\s*(,|$)') }
function Gzip-Bytes([byte[]]$bytes, [string]$level = 'Fastest') {
    $ms = New-Object IO.MemoryStream
    $gz = New-Object IO.Compression.GZipStream($ms, [IO.Compression.CompressionLevel]::$level, $true)
    try { $gz.Write($bytes, 0, $bytes.Length) } finally { $gz.Dispose() }
    return , $ms.ToArray()
}
function Send($ctx, [int]$code, [byte[]]$bytes, $type, $cache = 'no-store') {
    $res = $ctx.Response
    try {
        $res.StatusCode = $code
        if ($type) { $res.ContentType = $type }
        $res.Headers['Cache-Control'] = $cache
        $res.Headers['X-Content-Type-Options'] = 'nosniff'
        if ($type -and $type -match $GzTypes) {
            $res.Headers['Vary'] = 'Accept-Encoding'
            if (-not $res.Headers['Content-Encoding'] -and $bytes.Length -ge $GzMin -and (Accepts-Gzip $ctx)) { $bytes = Gzip-Bytes $bytes; $res.Headers['Content-Encoding'] = 'gzip' }
        }
        $res.ContentLength64 = $bytes.Length
        if ($bytes.Length) { $res.OutputStream.Write($bytes, 0, $bytes.Length) }
    } catch {} finally { try { $res.Close() } catch {} }
}
function Send-Json($ctx, [int]$code, $obj) { Send $ctx $code ($Utf8.GetBytes($Json.Serialize($obj))) 'application/json; charset=utf-8' }
# Files, with byte ranges (iPhone Safari will not play video/audio without them) and ETags.
function Send-File($ctx, $path, $cache) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { Send-Json $ctx 404 @{ error = 'not found' }; return }
    $ext = [IO.Path]::GetExtension($path).ToLower()
    $type = $Mime[$ext]; if (-not $type) { $type = 'application/octet-stream' }
    $res = $ctx.Response
    # Delete share: a file still streaming to a <video> can be moved to the trash (Delete used to fail with 'in use').
    $fs = New-Object IO.FileStream($path, [IO.FileMode]::Open, [IO.FileAccess]::Read, ([IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete))
    try {
        $len = $fs.Length
        # ETag: file size + last write time (UTC ticks). Changes on every deploy, no hashing needed.
        $fw = [IO.File]::GetLastWriteTimeUtc($path).Ticks
        $etag = '"' + (($len -bxor $fw).ToString('x8') + '-' + $len.ToString('x8')) + '"'
        $res.Headers['ETag'] = $etag
        # Conditional request: answer 304 if the client already has this version.
        $ifNoneMatch = $ctx.Request.Headers['If-None-Match']
        if ($ifNoneMatch -and -not $ctx.Request.Headers['Range'] -and ($ifNoneMatch -split ',' | ForEach-Object { $_.Trim() }) -contains $etag) {
            $res.StatusCode = 304; $res.Headers['Cache-Control'] = $cache; $res.Close(); return
        }
        $start = 0; $end = $len - 1; $code = 200
        $range = $ctx.Request.Headers['Range']
        if ($range -match '^bytes=(\d*)-(\d*)$') {
            if ($Matches[1] -ne '') { $start = [long]$Matches[1]; if ($Matches[2] -ne '') { $end = [Math]::Min([long]$Matches[2], $len - 1) } }
            elseif ($Matches[2] -ne '') { $start = [Math]::Max(0, $len - [long]$Matches[2]) }
            if ($start -gt $end -or $start -ge $len) {
                $res.StatusCode = 416; $res.Headers['Content-Range'] = "bytes */$len"; $res.Close(); return
            }
            $code = 206; $res.Headers['Content-Range'] = "bytes $start-$end/$len"
        }
        $res.StatusCode = $code; $res.ContentType = $type
        $res.Headers['Accept-Ranges'] = 'bytes'; $res.Headers['Cache-Control'] = $cache
        $count = $end - $start + 1
        $res.ContentLength64 = $count
        if ($ctx.Request.HttpMethod -ne 'HEAD' -and $count -gt 1MB) {
            # Big bodies (clips, songs, videos) go out on their own runspace. Written here they block the whole gateway
            # while the client reads, and a <video> that buffers enough and stops reading would hold it until the
            # browser gives up the connection: every page would freeze.
            [void]$fs.Seek($start, 'Begin')
            $ps = [PowerShell]::Create(); $ps.RunspacePool = $FilePool
            [void]$ps.AddScript($FileScript).AddArgument($fs).AddArgument($res).AddArgument($count)
            [void]$FileJobs.Add(@{ ps = $ps; handle = $ps.BeginInvoke() })
            $fs = $null; $res = $null   # the runspace owns them now
            return
        }
        if ($ctx.Request.HttpMethod -ne 'HEAD') {
            [void]$fs.Seek($start, 'Begin')
            $buf = New-Object byte[] 262144
            while ($count -gt 0) {
                $n = $fs.Read($buf, 0, [int][Math]::Min($buf.Length, $count))
                if ($n -le 0) { break }
                $res.OutputStream.Write($buf, 0, $n); $count -= $n
            }
        }
    } catch {} finally { if ($fs) { $fs.Dispose() }; if ($res) { try { $res.Close() } catch {} } }
}
# The page itself. Every script and style link gets ?v=<hash of that file>, and a request with the current hash is
# cached for good (Send-Asset): a repeat visit asks only for this page, and a deploy changes the hashes, so it shows at once.
function Asset-Hash($file) {
    $sha = [Security.Cryptography.SHA256]::Create()
    try { return ([BitConverter]::ToString($sha.ComputeHash([IO.File]::ReadAllBytes($file)), 0, 6) -replace '-', '').ToLower() } finally { $sha.Dispose() }
}
function Send-Page($ctx) {
    $html = [IO.File]::ReadAllText("$Web\index.html", $Utf8)
    $html = [regex]::Replace($html, '(?<=(?:href|src)=")/([a-z0-9-]+\.(?:js|css))(?=")', [Text.RegularExpressions.MatchEvaluator] {
        param($x) $f = Join-Path $Web $x.Groups[1].Value
        if (Test-Path -LiteralPath $f -PathType Leaf) { "$($x.Value)?v=$(Asset-Hash $f)" } else { $x.Value }
    })
    # Your color and the page's settings go inside the page, so its first paint is already yours. As a script of its own
    # (/gw/ui.js, still there for a page saved earlier) they came last, and a phone showed the plain colors until then.
    try {
        $cfg = Get-PageConfig
        $js = (ConvertTo-Json -InputObject $cfg -Depth 12 -Compress).Replace('<', '\u003c')   # no "</script>" from a model's name
        $html = $html.Replace('<script src="/gw/ui.js"></script>', "<script>window.NORTHSTAR_UI = $js;</script>")
        if ([string]$cfg.brand.accent -match '^#[0-9a-fA-F]{6}$') { $html = $html.Replace('<html lang="en">', "<html lang=`"en`" data-accent style=`"--accent:$($cfg.brand.accent)`">") }   # as setAccent does (core.js)
        $line = Install-Line; if ($line) { $html = $html.Replace('<p id="splashText"></p>', "<p id=`"splashText`">$([Net.WebUtility]::HtmlEncode($line))</p>") }   # gw\install.ps1
    } catch { Log "page settings: $_" }   # the page then asks /gw/ui.js itself
    $b = $Utf8.GetBytes($html)
    $sha = [Security.Cryptography.SHA256]::Create()
    try { $etag = '"' + ([BitConverter]::ToString($sha.ComputeHash($b), 0, 8) -replace '-', '').ToLower() + $(if ($b.Length -ge $GzMin -and (Accepts-Gzip $ctx)) { '-gz' }) + '"' } finally { $sha.Dispose() }   # Send gzips it: another tag than the plain copy
    $ctx.Response.Headers['ETag'] = $etag
    if (([string]$ctx.Request.Headers['If-None-Match'] -split ',' | ForEach-Object { $_.Trim() -replace '^W/', '' }) -contains $etag) {
        $ctx.Response.StatusCode = 304; $ctx.Response.Headers['Cache-Control'] = 'no-cache'; $ctx.Response.Headers['Vary'] = 'Accept-Encoding'; $ctx.Response.Close(); return
    }
    Send $ctx 200 $b 'text/html; charset=utf-8' 'no-cache'
}
function Send-Asset($ctx, $file) {   # an old or missing ?v is revalidated each time, as before
    $v = [string]$ctx.Request.QueryString['v']
    if ((Accepts-Gzip $ctx) -and -not $ctx.Request.Headers['Range'] -and (Test-Path -LiteralPath $file -PathType Leaf)) {
        # Gzipped from memory: read and hash the file (as Asset-Hash does), compress it only the first time this content is seen.
        $raw = [IO.File]::ReadAllBytes($file)
        if ($raw.Length -ge $GzMin) {
            $sha = [Security.Cryptography.SHA256]::Create()
            try { $hb = $sha.ComputeHash($raw) } finally { $sha.Dispose() }
            $h = ([BitConverter]::ToString($hb) -replace '-', '').ToLower()
            $gz = $GzCache[$h]
            if (-not $gz) { $gz = Gzip-Bytes $raw 'Optimal'; if ($GzCache.Count -ge 200) { $GzCache.Clear() }; $GzCache[$h] = $gz }
            $cache = if ($v -and $v -eq $h.Substring(0, 12)) { 'public, max-age=31536000, immutable' } else { 'no-cache' }
            $etag = '"' + $h.Substring(0, 16) + '-gz"'
            $res = $ctx.Response; $res.Headers['ETag'] = $etag; $res.Headers['Vary'] = 'Accept-Encoding'
            if (([string]$ctx.Request.Headers['If-None-Match'] -split ',' | ForEach-Object { $_.Trim() -replace '^W/', '' }) -contains $etag) {
                $res.StatusCode = 304; $res.Headers['Cache-Control'] = $cache; $res.Close(); return
            }
            $type = $Mime[[IO.Path]::GetExtension($file).ToLower()]; if (-not $type) { $type = 'application/octet-stream' }
            $res.Headers['Content-Encoding'] = 'gzip'
            Send $ctx 200 $gz $type $cache; return
        }
    }
    $ctx.Response.Headers['Vary'] = 'Accept-Encoding'
    Send-File $ctx $file $(if ($v -and $v -eq (Asset-Hash $file)) { 'public, max-age=31536000, immutable' } else { 'no-cache' })
}
$FilePool = [RunspaceFactory]::CreateRunspacePool(1, 8)
$FilePool.Open()
$FileJobs = New-Object System.Collections.ArrayList
$FileScript = {
    param($fs, $res, [long]$count)
    try {
        $buf = New-Object byte[] 262144
        while ($count -gt 0) {
            $n = $fs.Read($buf, 0, [int][Math]::Min($buf.Length, $count))
            if ($n -le 0) { break }
            # A client that stops reading (a paused <video>) for 2 minutes is cut off, so it cannot hold a slot for good.
            if (-not $res.OutputStream.WriteAsync($buf, 0, $n).Wait(120000)) { $res.Abort(); $res = $null; break }
            $count -= $n
        }
    } catch {} finally { $fs.Dispose(); if ($res) { try { $res.Close() } catch { try { $res.Abort() } catch {} } } }
}
function Reap-FileJobs {
    for ($i = $FileJobs.Count - 1; $i -ge 0; $i--) {
        $j = $FileJobs[$i]
        if ($j.handle.IsCompleted) { try { [void]$j.ps.EndInvoke($j.handle) } catch {}; $j.ps.Dispose(); $FileJobs.RemoveAt($i) }
    }
}
# ---------------- waiting without blocking ----------------
# The gateway serves every device from one loop. Anything that can take more than a moment (a request body
# arriving over the slow Tailscale relay, an answer from a busy engine) starts as a .NET task and is parked
# here; the loop keeps serving everyone else and finishes each parked request when its task completes.
# Before this, one slow request froze every page on every device.
$Waits = New-Object System.Collections.ArrayList
$BodyCache = @{}   # request context -> its body, read ahead of Handle
function Park($ctx, $task, [scriptblock]$then, $state, [int]$seconds) {
    [void]$Waits.Add(@{ ctx = $ctx; task = $task; then = $then; state = $state; until = (Get-Date).AddSeconds($seconds) })
}
function Reap-Waits {
    for ($i = $Waits.Count - 1; $i -ge 0; $i--) {
        $w = $Waits[$i]
        $late = (Get-Date) -gt $w.until
        if (-not $w.task.IsCompleted -and -not $late) { continue }
        $Waits.RemoveAt($i)
        try { & $w.then $w.ctx $w.task $w.state $late }
        catch {
            Log "error on $($w.ctx.Request.HttpMethod) $($w.ctx.Request.Url.AbsolutePath): $_"
            try { Send-Json $w.ctx 500 @{ error = "$_" } } catch {}
        }
    }
}
# These read their own body as a stream (big uploads, chat answers): no read-ahead.
$NoReadAhead = '^/gw/(clip/upload|code/upload|models/upload|llm/start|voice-control/v1/chat/completions)$|^/llm/'
# Bodies being read ahead, watched so one that grows past $BodyMax (a lying Content-Length, or a chunked stream)
# is cancelled instead of filling memory. The main loop calls Tick-BodyWatches (gateway.ps1).
$BodyWatches = New-Object System.Collections.ArrayList
# The host names the gateway answers to: this PC (127.0.0.1, localhost: the laptop's SSH tunnel arrives as one of
# these) and the tailnet name (publicHost in config\northstar.json). Any other Host is refused before routing, so a web
# page whose own name was made to point at this PC (DNS rebinding) can't read chats, files or settings: its requests
# carry its own name. Uses the same list as $OriginOk, so changing publicHost changes both.
function Host-Allowed($hostHeader) { return [bool]($hostHeader -and ("http://$hostHeader" -match $OriginOk)) }
function Begin-Request($ctx) {
    $req = $ctx.Request
    # On every answer: no other site may show these pages in a frame (clickjacking of Delete or Uninstall), and links
    # out send no address of this PC.
    $ctx.Response.Headers['X-Frame-Options'] = 'SAMEORIGIN'
    $ctx.Response.Headers['Referrer-Policy'] = 'same-origin'
    # Checked before a request body is read, so a refused caller can't make the gateway hold up to $BodyMax for it.
    if (-not [Net.IPAddress]::IsLoopback($req.RemoteEndPoint.Address)) { Send-Json $ctx 403 @{ error = 'local only' }; return }
    $door = Get-DoorWord $req   # the front door has checked the name and who is asking (gw\door.ps1)
    if ($BehindDoor -and -not $door) { Send-Json $ctx 403 @{ error = "Open Northstar at http://127.0.0.1:$Port." }; return }
    if (-not $door -and -not (Host-Allowed $req.UserHostName)) {
        Log "refused $($req.HttpMethod) $($req.Url.AbsolutePath): unknown host name '$(([string]$req.UserHostName) -replace '[^\w.:\[\]-]', '?')'"
        Send-Json $ctx 403 @{ error = "Northstar only answers to this computer's own address and the tailnet name in config\northstar.json (publicHost). Open it at http://127.0.0.1:1240 or set publicHost." }; return
    }
    # Who: you at this PC, your own tailnet account (+ allowedTailnetUsers), not other Windows users (gw\agentguard.ps1 Test-Access).
    $no = if ($door) { '' } else { Test-Access $req }
    if ($no) {
        Log "refused $($req.HttpMethod) $($req.Url.AbsolutePath): $no"
        $msg = if ($no -eq $FromThisPCWhy) { "At this computer, open Northstar at http://127.0.0.1:1240. Its tailnet name isn't answered from this computer while Code's agent user is set up, because Northstar can't tell which program is asking. allowTailnetFromThisPC in config\northstar.json lifts this." } else { 'Only this computer''s own Tailscale account may use Northstar through the tailnet. To let another account in, add its login (open /gw/whoami on that device to see it) to allowedTailnetUsers in config\northstar.json, or ["*"] for everyone on your tailnet, then restart the gateway.' }
        Send-Json $ctx 403 @{ error = $msg }; return
    }
    if ($req.HasEntityBody -and $req.Url.AbsolutePath -notmatch $NoReadAhead) {
        if ($req.ContentLength64 -gt $BodyMax) { Send-Json $ctx 413 @{ error = "That request is too big ($([Math]::Round($BodyMax / 1MB)) MB at most)." }; return }
        $ms = New-Object IO.MemoryStream
        $cts = New-Object System.Threading.CancellationTokenSource
        $task = $req.InputStream.CopyToAsync($ms, 81920, $cts.Token)
        [void]$BodyWatches.Add(@{ ms = $ms; cts = $cts; task = $task })
        Park $ctx $task ${function:Body-Arrived} $ms 600
        return
    }
    Handle $ctx
}
function Tick-BodyWatches {
    for ($i = $BodyWatches.Count - 1; $i -ge 0; $i--) {
        $w = $BodyWatches[$i]
        if ($w.task.IsCompleted) { $BodyWatches.RemoveAt($i); continue }
        if ($w.ms.Length -gt $BodyMax) { try { $w.cts.Cancel() } catch {} }
    }
}
function Body-Arrived($ctx, $task, $ms, $late) {
    $over = $ms.Length -gt $BodyMax   # cancelled by the watchdog, or it arrived whole between two of its checks
    if ($late -or $over -or $task.Status -ne 'RanToCompletion') {
        Log "request body $(if ($over) { 'over the limit' } else { 'never arrived' }): $($ctx.Request.HttpMethod) $($ctx.Request.Url.AbsolutePath)"
        if ($over) { try { Send-Json $ctx 413 @{ error = "That request is too big ($([Math]::Round($BodyMax / 1MB)) MB at most)." } } catch {} }
        else { try { $ctx.Response.Abort() } catch {} }
        return
    }
    $BodyCache[$ctx] = $ms.ToArray()
    try { Handle $ctx } finally { $BodyCache.Remove($ctx) }
}
function Read-Body($ctx) {
    # The leading comma stops PowerShell from unrolling the byte array into the pipeline.
    if ($BodyCache.ContainsKey($ctx)) { return , ([byte[]]$BodyCache[$ctx]) }   # read ahead by Begin-Request
    if (-not $ctx.Request.HasEntityBody) { return , ([byte[]]@()) }
    $ms = New-Object IO.MemoryStream
    $ctx.Request.InputStream.CopyTo($ms)
    return , $ms.ToArray()
}
function Read-Json($ctx) {
    $b = Read-Body $ctx
    if ($b.Length -eq 0) { return @{} }
    try { return $Json.DeserializeObject($Utf8.GetString($b)) } catch { throw 'The request was not valid JSON.' }   # .NET's own sentence repeats what was sent, and the error goes into the log
}
# Free bytes on the drive that holds $path ($null if unknown). Writes that could fill the disk check it first.
function Get-FreeBytes($path) {
    try { return [long](New-Object IO.DriveInfo ([IO.Path]::GetPathRoot([IO.Path]::GetFullPath($path)))).AvailableFreeSpace } catch { return $null }
}
# The page's own Origin: a host we serve, and the very address this request came in on. Another app's page on this PC
# (localhost on some other port) or the Code workspace (same host, port 8443) is a different origin and is refused.
function Same-Origin($origin, $hostHeader) {
    return [bool]($origin -match $OriginOk -and ($origin -replace '^https?://', '') -eq $hostHeader)
}
$DiskReserve = 5GB   # left free after any upload or import, so Windows and the models keep working
function Inside($base, $rel) {
    # Resolve $base first: a short (8.3) name (what Windows makes of a long folder or user name) would otherwise
    # never match the long name GetFullPath returns below, and every path would be refused.
    $root = [IO.Path]::GetFullPath($base).TrimEnd('\')
    try { $full = [IO.Path]::GetFullPath((Join-Path $root ($rel -replace '/', '\'))) } catch { return $null }   # not a path at all, like C:\x inside a folder
    if (-not $full.StartsWith($root + '\', [StringComparison]::OrdinalIgnoreCase)) { return $null }
    # A junction or symlink inside $base could point anywhere on the PC: walk every component below $root and
    # refuse the path if any existing one is a reparse point.
    $cur = $root
    foreach ($part in $full.Substring($root.Length + 1) -split '\\') {
        $cur = $cur + '\' + $part
        $fi = Get-Item -LiteralPath $cur -Force -ErrorAction SilentlyContinue
        if ($fi -and ($fi.Attributes -band [IO.FileAttributes]::ReparsePoint)) { return $null }
    }
    return $full
}

# Pass a request through to sd-server and return the response. The answer is waited for off the main loop
# (Park): sd-server answers slowly while it generates, and a 30 s wait here used to freeze every page.
function Proxy($ctx, $pathAndQuery) {
    $req = $ctx.Request
    $body = Read-Body $ctx
    $msg = New-Object System.Net.Http.HttpRequestMessage((New-Object System.Net.Http.HttpMethod($req.HttpMethod)), "$Sd$pathAndQuery")
    if ($body.Length -gt 0 -or $req.HttpMethod -eq 'POST') {
        $msg.Content = New-Object System.Net.Http.ByteArrayContent(, $body)
        $ct = if ($req.ContentType) { $req.ContentType } else { 'application/json' }
        $msg.Content.Headers.ContentType = [System.Net.Http.Headers.MediaTypeHeaderValue]::Parse($ct)
    }
    $task = $null
    try { $task = $Page.SendAsync($msg) } catch {}
    if (-not $task) { Send-Json $ctx 503 @{ error = 'The image engine is not running.'; engine = 'off' }; return }
    Park $ctx $task ${function:Proxy-Done} @{ pq = $pathAndQuery; body = $body } 40
}
function Proxy-Done($ctx, $task, $st, $late) {
    $req = $ctx.Request; $pathAndQuery = $st.pq; $body = $st.body
    # With sd-server down, .Result sometimes yields $null instead of throwing (seen in PS 5.1), so check both.
    $r = $null
    if (-not $late -and $task.Status -eq 'RanToCompletion') { $r = $task.Result }
    if (-not $r) { Send-Json $ctx 503 @{ error = 'The image engine is not running.'; engine = 'off' }; return }
    $bytes = $r.Content.ReadAsByteArrayAsync().Result   # already buffered: SendAsync completes after the body
    $type = if ($r.Content.Headers.ContentType) { $r.Content.Headers.ContentType.ToString() } else { 'application/json' }
    $code = [int]$r.StatusCode

    # Remember new jobs so we can save their results.
    if ($req.HttpMethod -eq 'POST' -and $pathAndQuery -match '^/sdcpp/v1/(img_gen|vid_gen)' -and $r.IsSuccessStatusCode) {
        $gen = $Matches[1]
        try {
            $job = $Json.DeserializeObject($Utf8.GetString($bytes))
            $request = @{}; try { $request = $Json.DeserializeObject($Utf8.GetString($body)) } catch {}
            $hm = [string]$req.Headers['X-Northstar-Meta']
            $meta = @{}; try { if ($hm) { $meta = $Json.DeserializeObject($hm) } } catch {}
            Add-Pending $gen $job['id'] $request $meta
        } catch { Log "could not track job: $_" }
    }
    # A job passing by: keep its preview; save it when finished, before the page asks for the gallery.
    if ($req.HttpMethod -eq 'GET' -and $pathAndQuery -match '^/sdcpp/v1/jobs/([^/?]+)$' -and $code -eq 200 -and $Pending.ContainsKey($Matches[1])) {
        try {
            $job = $Json.DeserializeObject($Utf8.GetString($bytes))
            Note-Preview ([string]$job['id']) $job
            if ([string]$job['status'] -eq 'completed') { Save-Job $job }
        } catch { Log "intercept save failed: $_" }
    }
    Send $ctx $code $bytes $type
}

# Forward to one of the audio engines and relay the JSON answer.
function Relay($ctx, $url, $method, $obj) {
    $task = $null
    try { $task = if ($method -eq 'GET') { $Page.GetAsync($url) } else { $Page.PostAsync($url, (JsonBody $obj)) } } catch {}
    if (-not $task) { Send-Json $ctx 503 @{ error = 'The voice engine is not running.'; engine = 'off' }; return }
    Park $ctx $task ${function:Relay-Done} $null 40
}
function Relay-Done($ctx, $task, $st, $late) {
    if ($late -or $task.Status -ne 'RanToCompletion' -or -not $task.Result) { Send-Json $ctx 503 @{ error = 'The voice engine is not running.'; engine = 'off' }; return }
    $r = $task.Result
    Send $ctx ([int]$r.StatusCode) ($r.Content.ReadAsByteArrayAsync().Result) 'application/json; charset=utf-8'
}
