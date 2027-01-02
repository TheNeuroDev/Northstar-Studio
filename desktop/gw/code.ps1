# C:\Northstar\Engine\gw\code.ps1 - dot-sourced by C:\Northstar\Engine\gateway.ps1 at this point (shares its variables and functions).
# ---------------- Code: uploads and GitHub imports (background runspaces) ----------------
# Both can take minutes; the main loop keeps serving while they run.
$WorkPool = [RunspaceFactory]::CreateRunspacePool(1, 4)
$WorkPool.Open()
function Start-Work($script, $argList) {
    $ps = [PowerShell]::Create()
    $ps.RunspacePool = $WorkPool
    [void]$ps.AddScript($script)
    foreach ($a in $argList) { [void]$ps.AddArgument($a) }
    $job = @{ ps = $ps; handle = $ps.BeginInvoke() }
    [void]$LlmJobs.Add($job)
    return $job
}
# Deletes that could not finish (a file was still locked; the project was already moved out of the list), and
# GitHub imports cut off by a gateway restart.
foreach ($x in @(Get-ChildItem -LiteralPath $CodeRoot -Directory -ErrorAction SilentlyContinue | Where-Object { $_.Name -like '.deleting-*' -or $_.Name -like '.importing-*' })) {
    try { Remove-Item -LiteralPath $x.FullName -Recurse -Force -ErrorAction Stop; Log "code: removed $($x.Name)" } catch {}
}
function Project-Dir($name) {
    if (-not $name -or $name -match '[\\/:]' -or $name -in '.', '..' -or $name.StartsWith('.')) { return $null }
    $d = Join-Path $CodeRoot $name
    if (Test-Path -LiteralPath $d -PathType Container) { return $d }
    return $null
}
# Streams the request body to <file>.northstar-upload, then renames it over <file>. Never holds the file in memory.
$UploadScript = {
    param($ctx, $full, $limit, $marker)   # marker: an empty file written once the upload is complete (model .done)
    $res = $ctx.Response; $tmp = "$full.northstar-upload"; $code = 200; $msg = $null; $total = 0
    try {
        [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($full))
        $fs = [IO.File]::Create($tmp)
        try {
            $in = $ctx.Request.InputStream; $buf = New-Object byte[] 1048576
            while (($n = $in.Read($buf, 0, $buf.Length)) -gt 0) {
                $total += $n
                if ($total -gt $limit) { $code = 413; throw "Too big: files up to $([Math]::Round($limit / 1GB, 1)) GB here." }
                $fs.Write($buf, 0, $n)
            }
        } finally { $fs.Dispose() }
        if ([IO.File]::Exists($full)) { [IO.File]::Delete($full) }
        [IO.File]::Move($tmp, $full)
        if ($marker) { [IO.File]::WriteAllText($marker, '') }
    } catch {
        if ($code -eq 200) { $code = 500 }
        $msg = "$($_.Exception.Message)"; try { [IO.File]::Delete($tmp) } catch {}
    }
    try {
        $body = if ($msg) { '{"error":"' + ($msg -replace '\\', '\\' -replace '"', '\"' -replace '[\r\n]+', ' ') + '"}' } else { '{"ok":true,"bytes":' + $total + '}' }
        $b = [Text.Encoding]::UTF8.GetBytes($body)
        $res.StatusCode = $code; $res.ContentType = 'application/json; charset=utf-8'; $res.ContentLength64 = $b.Length
        $res.OutputStream.Write($b, 0, $b.Length)
    } catch {} finally { try { $res.Close() } catch {} }
}
# Public GitHub repo -> zip from codeload.github.com -> unpacked into $dir (the zip's top folder stripped).
$ImportScript = {
    param($owner, $repo, $branch, $dir, $sync, [long]$maxB)   # $maxB: import limit in bytes
    $zip = Join-Path $env:TEMP "northstar-import-$([Guid]::NewGuid().ToString('N')).zip"
    # Unpack next to the project, not in %TEMP%: a moved file keeps the folder rights it was made with, and the agent
    # user can't read files made in the gateway user's temp folder.
    $tmp = Join-Path (Split-Path $dir) ".importing-$([Guid]::NewGuid().ToString('N'))"; $c = $null
    try {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        Add-Type -AssemblyName System.Net.Http
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $c = New-Object System.Net.Http.HttpClient
        $c.Timeout = [TimeSpan]::FromMinutes(30)
        $c.DefaultRequestHeaders.UserAgent.ParseAdd('Northstar-Studio/1.0')
        if (-not $branch) {
            $sync.stage = 'finding the repository'
            $r = $c.GetAsync("https://api.github.com/repos/$owner/$repo").Result
            $code = [int]$r.StatusCode
            if ($code -eq 404) { throw "github.com/$owner/$repo was not found. It may be private: only public repositories can be imported for now." }
            if ($code -eq 403 -or $code -eq 429) { throw "GitHub's lookup limit was reached. Try again later, or add the branch to the link (e.g. github.com/$owner/$repo/tree/main)." }
            if (-not $r.IsSuccessStatusCode) { throw "GitHub answered HTTP $code." }
            $txt = $r.Content.ReadAsStringAsync().Result
            if ($txt -match '"default_branch"\s*:\s*"([^"]+)"') { $branch = $Matches[1] } else { $branch = 'main' }
        }
        $sync.stage = 'downloading'
        $r = $c.GetAsync("https://codeload.github.com/$owner/$repo/zip/refs/heads/$([Uri]::EscapeUriString($branch))", [System.Net.Http.HttpCompletionOption]::ResponseHeadersRead).Result
        if ([int]$r.StatusCode -eq 404) { throw "Branch '$branch' of github.com/$owner/$repo was not found (or the repository is private)." }
        if (-not $r.IsSuccessStatusCode) { throw "The download failed: HTTP $([int]$r.StatusCode)." }
        # Cap and free space checked before a byte is written: the declared size (when there is one) must sit under
        # the import limit (northstar.json importMaxMb) and leave 5 GB to spare on the drive the zip lands on
        # (%TEMP%) and the project's drive. The stream is capped too, for a server that lies or keeps streaming.
        # GitHub usually declares no size, so the free space is a second cap on the stream.
        $decl = $r.Content.Headers.ContentLength
        $room = [long]::MaxValue
        foreach ($p in @($env:TEMP, $dir)) {
            try { $room = [Math]::Min($room, [long](New-Object IO.DriveInfo ([IO.Path]::GetPathRoot($p))).AvailableFreeSpace - 5GB) } catch {}
        }
        if ($decl -and $decl -gt $maxB) { throw "This repository's zip is $([Math]::Round([long]$decl / 1MB)) MB, over the $([Math]::Round($maxB / 1MB)) MB import limit." }
        if ($room -le 0 -or ($decl -and $decl -gt $room)) { throw 'Not enough free space to download and unpack this repository.' }
        $src = $r.Content.ReadAsStreamAsync().Result
        $fs = [IO.File]::Create($zip)
        try {
            $buf = New-Object byte[] 1048576
            while (($n = $src.Read($buf, 0, $buf.Length)) -gt 0) {
                $fs.Write($buf, 0, $n); $sync.bytes += $n
                if ([long]$sync.bytes -gt $maxB) { throw "This repository's zip is over the $([Math]::Round($maxB / 1MB)) MB import limit; the download was stopped." }
                if ([long]$sync.bytes -gt $room) { throw 'Not enough free space for this repository; the download was stopped.' }
            }
        }
        finally { $fs.Dispose(); $src.Dispose() }
        $sync.stage = 'unpacking'
        # Its unpacked size must fit on the disk with room to spare (a huge or packed-tight archive would fill it).
        # And no entry may write outside $tmp (zip-slip): one bad entry refuses the whole import, nothing is unpacked.
        $tmpFull = [IO.Path]::GetFullPath($tmp)
        $z = [IO.Compression.ZipFile]::OpenRead($zip)
        try {
            $need = [long](($z.Entries | Measure-Object Length -Sum).Sum)
            foreach ($e in $z.Entries) {
                $dest = [IO.Path]::GetFullPath([IO.Path]::Combine($tmpFull, ($e.FullName -replace '/', '\')))
                if (-not $dest.StartsWith($tmpFull + '\', [StringComparison]::OrdinalIgnoreCase)) { throw "The archive contains an entry ('$($e.FullName)') that points outside its own folder; the import was refused." }
            }
        } finally { $z.Dispose() }
        $free = $null; try { $free = [long](New-Object IO.DriveInfo ([IO.Path]::GetPathRoot($dir))).AvailableFreeSpace } catch {}
        if ($free -ne $null -and $free -lt $need + 5GB) { throw "Not enough free space: the repository unpacks to $([Math]::Round($need / 1GB, 1)) GB." }
        [IO.Compression.ZipFile]::ExtractToDirectory($zip, $tmp)
        $top = @(Get-ChildItem -LiteralPath $tmp -Force)
        $from = if ($top.Count -eq 1 -and $top[0].PSIsContainer) { $top[0].FullName } else { $tmp }
        foreach ($it in @(Get-ChildItem -LiteralPath $from -Force)) { Move-Item -LiteralPath $it.FullName -Destination $dir }
        $sync.branch = $branch
        $sync.stage = 'done'
    } catch {
        $e = $_.Exception; while ($e.InnerException) { $e = $e.InnerException }
        $sync.error = "$($e.Message)"
    } finally {
        if ($c) { $c.Dispose() }
        Remove-Item -LiteralPath $zip -Force -ErrorAction SilentlyContinue
        Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
        $sync.finished = $true
    }
}
function Tick-Import($t) {
    $s = $t.sync
    if ($s.stage -eq 'downloading' -and $s.bytes) { $t.stage = "downloading ($([Math]::Round($s.bytes / 1MB, 1)) MB)" } else { $t.stage = [string]$s.stage }
    if (-not $s.finished) {
        if (((Get-Date) - $t.started).TotalMinutes -gt 40) { Fail-Task $t 'The import took too long.' }
        return
    }
    if ($s.error) {
        Fail-Task $t $s.error "the import: $(Error-Kind $s.error)"
        # Leave nothing half-made behind: remove the new folder if it is still empty.
        if (-not @(Get-ChildItem -LiteralPath $t.dir -Force -ErrorAction SilentlyContinue).Count) { Remove-Item -LiteralPath $t.dir -Force -ErrorAction SilentlyContinue }
        return
    }
    Done-Task $t ([ordered]@{ name = [string]$t.name; path = [string]$t.dir; repo = [string]$t.repo; branch = [string]$s.branch })
}

# ---------------- Code: Artifacts, Preview and Settings (2026-11-18) ----------------
#   GET  /gw/code/tree?project=<name>            files in one thread folder (no .git), newest first
#   GET  /gw/code/raw/<project>/<path>[?download=1]  one file, typed for in-page preview (sandboxed: see below)
#   GET  /gw/code/zip?projects=<a>|<b>           zip of one or more thread folders (no .git)
#   GET  /gw/code/all                            every thread folder: size, files, last change, OpenCode sessions
#   POST /gw/code/delete {names}                 delete thread folders for good (no trash)
#   POST /gw/code/rename {from, to}              rename a thread folder; its OpenCode sessions move with it
foreach ($kv in @{ '.md' = 'text/plain; charset=utf-8'; '.markdown' = 'text/plain; charset=utf-8'; '.txt' = 'text/plain; charset=utf-8'
                   '.csv' = 'text/plain; charset=utf-8'; '.tsv' = 'text/plain; charset=utf-8'; '.log' = 'text/plain; charset=utf-8'
                   '.py' = 'text/plain; charset=utf-8'; '.ts' = 'text/plain; charset=utf-8'; '.tsx' = 'text/plain; charset=utf-8'
                   '.jsx' = 'text/plain; charset=utf-8'; '.mjs' = 'text/javascript'; '.xml' = 'text/xml; charset=utf-8'
                   '.yml' = 'text/plain; charset=utf-8'; '.yaml' = 'text/plain; charset=utf-8'; '.toml' = 'text/plain; charset=utf-8'
                   '.ps1' = 'text/plain; charset=utf-8'; '.sh' = 'text/plain; charset=utf-8'; '.bat' = 'text/plain; charset=utf-8'
                   '.c' = 'text/plain; charset=utf-8'; '.h' = 'text/plain; charset=utf-8'; '.cpp' = 'text/plain; charset=utf-8'
                   '.cs' = 'text/plain; charset=utf-8'; '.java' = 'text/plain; charset=utf-8'; '.go' = 'text/plain; charset=utf-8'
                   '.rs' = 'text/plain; charset=utf-8'; '.rb' = 'text/plain; charset=utf-8'; '.php' = 'text/plain; charset=utf-8'
                   '.sql' = 'text/plain; charset=utf-8'; '.ini' = 'text/plain; charset=utf-8'; '.env' = 'text/plain; charset=utf-8'
                   '.htm' = 'text/html; charset=utf-8'; '.gif' = 'image/gif'; '.ico' = 'image/x-icon'; '.bmp' = 'image/bmp'; '.avif' = 'image/avif'
                   '.pdf' = 'application/pdf'; '.woff' = 'font/woff'; '.woff2' = 'font/woff2'; '.ttf' = 'font/ttf'; '.otf' = 'font/otf'
                   '.wasm' = 'application/wasm'; '.mov' = 'video/quicktime'; '.m4a' = 'audio/mp4'; '.glb' = 'model/gltf-binary'; '.gltf' = 'model/gltf+json' }.GetEnumerator()) {
    if (-not $Mime.ContainsKey($kv.Key)) { $Mime[$kv.Key] = $kv.Value }
}
$CodeFileCap = 5000   # entries listed per folder
function Code-Files($dir, $cap) {
    # Files under $dir (skips .git, and .opencode: the add-ons Northstar puts in each project); [ordered] rows the page turns into a tree.
    $rows = New-Object System.Collections.ArrayList; $bytes = [long]0; $count = 0; $last = [long]0
    $stack = New-Object System.Collections.Stack; $stack.Push($dir)
    # The agent wall's locked opencode.json(c) stand-ins (marker .opencode\.northstar) aren't the user's files either.
    $wall = Test-Path -LiteralPath (Join-Path $dir '.opencode\.northstar')
    while ($stack.Count) {
        $d = $stack.Pop()
        try { $subs = [IO.Directory]::GetDirectories($d) } catch { $subs = @() }
        foreach ($s in $subs) {
            if ([IO.Path]::GetFileName($s) -in '.git', '.opencode') { continue }
            # Links are not followed: Inside refuses their files anyway, and one pointing back up would never end.
            try { if ([IO.File]::GetAttributes($s) -band [IO.FileAttributes]::ReparsePoint) { continue } } catch { continue }
            $stack.Push($s)
        }
        try { $files = [IO.Directory]::GetFiles($d) } catch { $files = @() }
        foreach ($f in $files) {
            try { $fi = New-Object IO.FileInfo($f) } catch { continue }
            if ($fi.Name -match $UploadPartial) { continue }
            if ($wall -and $d -eq $dir -and $fi.Name -in 'opencode.json', 'opencode.jsonc') { continue }
            $count++; $bytes += $fi.Length
            $ms = [long]([DateTimeOffset]$fi.LastWriteTimeUtc).ToUnixTimeMilliseconds(); if ($ms -gt $last) { $last = $ms }
            if ($cap -and $rows.Count -lt $cap) {
                [void]$rows.Add([ordered]@{ p = [string]($f.Substring($dir.Length + 1) -replace '\\', '/'); s = [long]$fi.Length; m = $ms })
            }
        }
    }
    return @{ rows = $rows; bytes = $bytes; count = $count; last = $last }
}
# Project rename's OpenCode calls (busy check, chat list, moving the chats) still wait here: 2 s at most each, only on a rename.
$OcClient = New-Object System.Net.Http.HttpClient; $OcClient.Timeout = [TimeSpan]::FromSeconds(2)
# One request to OpenCode's API with its server key (secrets\opencode-server-key.txt, a new random one at each start:
# mode.ps1 Start-OpenCode). That key is not your Code sign-in. Returns the response, or $null.
function Oc-Send($method, $pathAndQuery, $body = $null) {
    try {
        $pw = ''; $pf = "$Root\secrets\opencode-server-key.txt"; if (Test-Path -LiteralPath $pf) { $pw = ([IO.File]::ReadAllText($pf)).Trim() }
        $msg = New-Object System.Net.Http.HttpRequestMessage((New-Object System.Net.Http.HttpMethod($method)), "$Code/api$pathAndQuery")
        if ($pw) { $msg.Headers.Authorization = New-Object System.Net.Http.Headers.AuthenticationHeaderValue('Basic', [Convert]::ToBase64String($Utf8.GetBytes("opencode:$pw"))) }
        if ($null -ne $body) { $msg.Content = New-Object System.Net.Http.StringContent($Json.Serialize($body), $Utf8, 'application/json') }
        return $OcClient.SendAsync($msg).Result
    } catch { return $null }
}
# OpenCode calls (Code chats, the session list in Settings) run here, on a work runspace: OpenCode can take a
# while to answer, and on the main loop each call made every page wait (up to 2 s per call, one per project).
#   $op: list | new | rename | delete | all | remove.  $dir: the project folder ('all': $extra = the response to fill in;
#   'remove': $dir = the project folders to delete, $extra = the ones refused so far, $id = Northstar's own folders: another OpenCode
#   on this computer is a program like any other).
$OcWork = {
    param($ctx, $op, $dir, $id, $title, $codeUrl, $root, $logDir, $extra)
    Add-Type -AssemblyName System.Web.Extensions
    $json = New-Object Web.Script.Serialization.JavaScriptSerializer; $json.MaxJsonLength = 64MB
    $utf8 = New-Object Text.UTF8Encoding($false)
    $send = {
        param([int]$code, $obj)
        try {
            $b = $utf8.GetBytes($json.Serialize($obj)); $res = $ctx.Response
            $res.StatusCode = $code; $res.ContentType = 'application/json; charset=utf-8'; $res.ContentLength64 = $b.Length
            $res.Headers['Cache-Control'] = 'no-store'
            $res.OutputStream.Write($b, 0, $b.Length)
        } catch {} finally { try { $ctx.Response.Close() } catch {} }
    }
    $log = { param($msg) try { [IO.File]::AppendAllText("$logDir\gateway.log", "$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss') $msg`r`n", $utf8) } catch {} }
    $http = New-Object System.Net.Http.HttpClient; $http.Timeout = [TimeSpan]::FromSeconds(10)
    $pw = ''; $pf = "$root\secrets\opencode-server-key.txt"; if (Test-Path -LiteralPath $pf) { $pw = ([IO.File]::ReadAllText($pf)).Trim() }
    $oc = {
        param($method, $pathAndQuery, $body)
        try {
            $msg = New-Object System.Net.Http.HttpRequestMessage((New-Object System.Net.Http.HttpMethod($method)), "$codeUrl/api$pathAndQuery")
            if ($pw) { $msg.Headers.Authorization = New-Object System.Net.Http.Headers.AuthenticationHeaderValue('Basic', [Convert]::ToBase64String($utf8.GetBytes("opencode:$pw"))) }
            if ($null -ne $body) { $msg.Content = New-Object System.Net.Http.StringContent($json.Serialize($body), $utf8, 'application/json') }
            $r = $http.SendAsync($msg).GetAwaiter().GetResult()   # not .Result: Windows PowerShell swallows its error, and "off" below needs it
            $txt = $r.Content.ReadAsStringAsync().Result
            return @{ ok = [bool]$r.IsSuccessStatusCode; data = $(if ($txt) { try { $json.DeserializeObject($txt) } catch { $null } }) }
        } catch { return @{ ok = $false; data = $null; off = $_.Exception.GetBaseException() -is [Net.Sockets.SocketException] } }   # off: nothing listens there
    }
    # Every chat OpenCode keeps for one folder ($archived 'false' = not archived, '' = all), following its pages.
    $list = {
        param($d, $archived)
        $all = New-Object System.Collections.ArrayList
        $q = "?limit=200&directory=$([Uri]::EscapeDataString($d))$(if ($archived) { "&archived=$archived" })"
        for ($i = 0; $i -lt 50; $i++) {
            $r = & $oc 'GET' "/session$q" $null
            if (-not $r.ok -or -not ($r.data -is [Collections.IDictionary])) { break }
            foreach ($x in @($r.data['data'])) {
                if (-not ($x -is [Collections.IDictionary]) -or -not $x.ContainsKey('id')) { continue }
                $xd = ''; try { $xd = [string]$x['location']['directory'] } catch {}
                if ($xd.TrimEnd('\') -ne ([string]$d).TrimEnd('\')) { continue }
                [void]$all.Add($x)
            }
            $next = $null; try { $next = $r.data['cursor']['next'] } catch {}
            if (-not $next) { break }
            $q = "?limit=200&cursor=$([Uri]::EscapeDataString([string]$next))"
        }
        return , $all.ToArray()
    }
    # Chats of one folder, newest first: not sub-agent runs (parentID), not archived, and not from an earlier project
    # of the same name (OpenCode files chats by folder: a chat older than the folder belonged to a deleted one).
    $sessions = {
        param($d)
        $out = New-Object System.Collections.ArrayList
        $born = [long]0; try { $born = [long]([DateTimeOffset][IO.Directory]::GetCreationTimeUtc($d)).ToUnixTimeMilliseconds() - 5000 } catch {}
        foreach ($x in (& $list $d 'false')) {
            if ($x['parentID']) { continue }
            $up = [long]0; $cr = [long]0; $ar = [long]0; try { $up = [long]$x['time']['updated']; $cr = [long]$x['time']['created']; $ar = [long]$x['time']['archived'] } catch {}
            if ($ar -or ($born -gt 0 -and $cr -gt 0 -and $cr -lt $born)) { continue }
            [void]$out.Add([ordered]@{ id = [string]$x['id']; title = [string]$x['title']; updated = $up; created = $cr })
        }
        $a = $out.ToArray(); $k = New-Object 'long[]' $a.Length
        for ($i = 0; $i -lt $a.Length; $i++) { $k[$i] = -[long]$a[$i]['updated'] }
        [Array]::Sort($k, $a)
        return , $a
    }
    # Before a project is deleted: '' when Code is not working in it and has been told to let go of it, else why not.
    # Code keeps a project loaded for an hour after its last use and watches folders inside it (.git, .opencode), and
    # Windows moves no folder while something inside it is held. Only this project is let go; work in others goes on.
    $letGo = {
        param($d)
        $in = { param($p) ("$p".TrimEnd('\') + '\').StartsWith("$d\", [StringComparison]::OrdinalIgnoreCase) }
        $act = & $oc 'GET' '/session/active' $null
        if ($act.off) { return '' }
        if (-not $act.ok) { return "Code isn't answering, so Northstar can't tell whether the agent is working in it. Try again in a moment." }
        foreach ($id in @($act.data['data'].Keys)) {
            $at = ''; try { $at = [string](& $oc 'GET' "/session/$id" $null).data['data']['location']['directory'] } catch {}
            if (-not $at -or (& $in $at)) { return 'The agent is working in it right now. Let it finish or stop it, then delete it.' }
        }
        foreach ($x in @((& $oc 'GET' '/debug/location' $null).data)) {
            if ($x -and (& $in $x['directory'])) { [void](& $oc 'DELETE' "/debug/location?location%5Bdirectory%5D=$([Uri]::EscapeDataString([string]$x['directory']))" $null) }
        }
        return ''
    }
    # Which programs hold something inside $d, as far as Windows tells: @{ id; path }, folders before files, 5 s at most.
    # Not this process: asking opens each file too.
    $holders = {
        param($d)
        if (-not ('NsHeld' -as [type])) {
            Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using Microsoft.Win32.SafeHandles;
public static class NsHeld {
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern SafeFileHandle CreateFileW(string name, uint access, uint share, IntPtr sec, uint how, uint flags, IntPtr template);
    [DllImport("ntdll.dll")] static extern int NtQueryInformationFile(SafeFileHandle h, [In, Out] IntPtr[] io, [In, Out] IntPtr[] buf, int size, int what);
    public static long[] By(string path) {   // the processes that have this file or folder open (FileProcessIdsUsingFileInformation)
        using (var h = CreateFileW(path, 0x80, 7, IntPtr.Zero, 3, 0x02200000, IntPtr.Zero)) {
            var buf = new IntPtr[512];
            if (h.IsInvalid || NtQueryInformationFile(h, new IntPtr[2], buf, buf.Length * IntPtr.Size, 47) != 0) return new long[0];
            var ids = new long[Math.Min((int)(buf[0].ToInt64() & 0xffff), buf.Length - 1)];
            for (int i = 0; i < ids.Length; i++) ids[i] = buf[i + 1].ToInt64();
            return ids;
        }
    }
}
'@
        }
        $end = [DateTime]::UtcNow.AddSeconds(5); $out = New-Object System.Collections.ArrayList; $dirs = New-Object System.Collections.ArrayList; [void]$dirs.Add($d)
        $look = { param($p) foreach ($id in [NsHeld]::By($p)) { if ($id -ne $PID) { [void]$out.Add(@{ id = $id; path = $p }) } } }
        for ($i = 0; $i -lt $dirs.Count -and [DateTime]::UtcNow -lt $end; $i++) {
            & $look $dirs[$i]
            try { foreach ($s in [IO.Directory]::GetDirectories($dirs[$i])) { if (-not ([IO.File]::GetAttributes($s) -band [IO.FileAttributes]::ReparsePoint)) { [void]$dirs.Add($s) } } } catch {}
        }
        for ($i = 0; $i -lt $dirs.Count -and -not $out.Count; $i++) {
            try { foreach ($f in [IO.Directory]::GetFiles($dirs[$i])) { if ([DateTime]::UtcNow -ge $end) { break }; & $look $f } } catch {}
        }
        return , $out.ToArray()
    }
    try {
        switch ($op) {
            'all' {
                foreach ($p in $extra['projects']) { $p['sessions'] = & $sessions ([string]$p['path']) }
                & $send 200 $extra
            }
            'remove' {
                $gone = New-Object System.Collections.ArrayList; $aside = New-Object System.Collections.ArrayList
                $ours = { param($p) if ($p.Name -ne 'opencode') { return $false }; $x = $p.Path; -not $x -or [bool]@($id | Where-Object { $x.StartsWith($_, 'OrdinalIgnoreCase') }).Count }   # as Get-OwnProcess
                $code = [bool]@(Get-Process | Where-Object { & $ours $_ }).Count; $isCode = { param($i) $p = Get-Process -Id $i -ErrorAction SilentlyContinue; $p -and (& $ours $p) }
                foreach ($d in $dir) {
                    # Move it aside first (one rename: all or nothing), so a locked file can't leave a half-deleted project.
                    $tmp = Join-Path (Split-Path -Parent $d) ".deleting-$([DateTime]::Now.Ticks)"; $held = @(); $why = ''; $err = ''; $moved = $false
                    for ($try = 1; $try -le 10 -and -not $moved; $try++) {   # Code lets go a moment after it was told to
                        if ($code) { $why = & $letGo $d; if ($why) { break } }
                        try { [IO.Directory]::Move($d, $tmp); $moved = $true; break } catch { $err = $_.Exception.GetBaseException().Message }
                        if ($try -eq 5 -or $try -eq 10) { $held = & $holders $d }
                        # A file opened in one of Code's tabs stays watched for a day, whatever is let go: end that by name.
                        if ($try -eq 5) {
                            foreach ($p in @($held | Where-Object { $_.path -ne $d -and (& $isCode $_.id) } | ForEach-Object { $_.path })) {
                                if ([IO.Directory]::Exists($p)) { foreach ($f in @([IO.Directory]::GetFiles($p) | Select-Object -First 500)) { [void](& $oc 'DELETE' "/experimental/fs/watch?location%5Bdirectory%5D=$([Uri]::EscapeDataString($d))" @{ path = $f.Substring($d.Length + 1) }) } }
                            }
                        }
                        if ($try -lt 10) { Start-Sleep -Milliseconds 200 }
                    }
                    if ($moved) {
                        # Its chats go too, sub-agent runs included, so a new project of that name starts empty (with Code off they stay in OpenCode, hidden from it).
                        $n = 0; if ($code) { foreach ($x in (& $list $d '')) { if ((& $oc 'DELETE' "/session/$($x['id'])" $null).ok) { $n++ } } }
                        [void]$gone.Add([string](Split-Path -Leaf $d)); [void]$aside.Add($tmp); & $log "code project deleted: $d ($n chats)"; continue
                    }
                    $restart = $false
                    if (-not $why) {
                        # Something inside it always stops the move, the folder itself only when a program works in it: Code's own look at it doesn't.
                        $h = @($held | Where-Object { $_.path -ne $d }) + @($held | Where-Object { -not (& $isCode $_.id) }) + $held | Select-Object -First 1
                        $p = if ($h) { Get-Process -Id $h.id -ErrorAction SilentlyContinue }
                        if (-not $p) { $why = 'Windows refuses to move its folder and shows no other program that has it open. If a download of it is running in Northstar, let it finish and try again.' }
                        else {
                            $what = if ($h.path -eq $d) { 'its folder' } else { $h.path.Substring($d.Length + 1) }
                            $restart = [bool](& $ours $p); $by = $h.id; $mine = $false
                            for ($i = 0; $i -lt 8 -and $by -and -not $mine; $i++) { $by = (Get-CimInstance Win32_Process -Filter "ProcessId=$by" -ErrorAction SilentlyContinue).ParentProcessId; $mine = $by -and (& $isCode $by) }
                            $n = $null; try { $n = $p.MainModule.FileVersionInfo.FileDescription } catch {}; if (-not $n) { $n = $p.Name }
                            $why = if ($restart) { "Code itself still has $what open. Restart the workspace (a reply in progress stops), then delete it again." }
                                elseif ($mine) { "$n (process $($h.id)), which the agent started, still has $what open. Ask the agent to stop it, or end it in Task Manager." }
                                else { "$n (process $($h.id)) has $what open. Close it there, then delete it again." }
                        }
                    }
                    [void]$extra.Add([ordered]@{ name = [string](Split-Path -Leaf $d); error = [string]$why; restart = $restart }); & $log "code project delete refused: $d ($why$(if ($err) { " / $err" }))"
                }
                & $send 200 ([ordered]@{ ok = ($extra.Count -eq 0); deleted = $gone.ToArray(); failed = $extra.ToArray() })
                foreach ($t in $aside) { try { Remove-Item -LiteralPath $t -Recurse -Force -ErrorAction Stop } catch { & $log "code: $t left for the next start ($($_.Exception.Message))" } }
            }
            'list' { & $send 200 ([ordered]@{ project = [string](Split-Path -Leaf $dir); chats = (& $sessions $dir) }) }
            'new' {
                # On Code's current model ($extra = its id): OpenCode would otherwise start on the one it used last.
                $body = @{ location = @{ directory = [string]$dir } }; if ($extra) { $body.model = @{ id = [string]$extra; providerID = 'northstar' } }
                $r = & $oc 'POST' '/session' $body
                $s = if ($r.ok -and $r.data -is [Collections.IDictionary]) { $r.data['data'] } else { $null }
                if (-not $s) { & $send 502 @{ error = "Couldn't start a chat." }; break }
                & $log "code chat started: $dir $($s['id'])"
                & $send 200 ([ordered]@{ id = [string]$s['id']; title = [string]$s['title'] })
            }
            default {
                # rename / delete: only a chat that belongs to this project's folder
                if (-not @((& $sessions $dir) | Where-Object { $_['id'] -ceq $id }).Count) { & $send 404 @{ error = 'That chat is not in this project.' }; break }
                if ($op -eq 'rename') {
                    $r = & $oc 'PATCH' "/session/$id" @{ title = $title }
                    if (-not $r.ok) { & $send 502 @{ error = "Couldn't rename the chat." }; break }
                    & $send 200 ([ordered]@{ ok = $true; id = $id; title = $title }); break
                }
                # /session/active lists the chats whose agent is running; the rest are idle.
                $st = & $oc 'GET' '/session/active' $null
                if ($st.ok -and $st.data -is [Collections.IDictionary] -and $st.data['data'] -is [Collections.IDictionary] -and $st.data['data'].ContainsKey($id)) {
                    & $send 409 @{ error = 'The agent is still working in this chat. Stop it first.' }; break
                }
                $r = & $oc 'DELETE' "/session/$id" $null
                if (-not $r.ok) { & $send 502 @{ error = "Couldn't delete the chat." }; break }
                & $log "code chat deleted: $dir $id"
                & $send 200 ([ordered]@{ ok = $true; id = $id })
            }
        }
    } catch { & $log "code chats ($op) error: $_"; & $send 500 @{ error = "$_" } }
    finally { $http.Dispose() }
}
# ---------------- Code: chats (OpenCode sessions) per project (2026-11-19) ----------------
#   GET  /gw/code/chats?project=<name>           the project's chats, newest first
#   POST /gw/code/chats/new {project}             start a chat in that folder (fenced to it like every session)
#   POST /gw/code/chats/rename {project, id, title}
#   POST /gw/code/chats/delete {project, id}      for good; the project's files stay
# Rename/delete only touch a chat that belongs to that project's folder.
function Handle-CodeChats($ctx, $m, $path) {
    if ($path -ne '/gw/code/chats' -and $path -notlike '/gw/code/chats/*') { return $false }
    $data = if ($m -eq 'POST') { Read-Json $ctx } else { , [Web.HttpUtility]::ParseQueryString($ctx.Request.Url.Query) }   # comma: don't unroll it into its keys
    $dir = Project-Dir ([string]$data['project'])
    if (-not $dir) { Send-Json $ctx 404 @{ error = 'No such project.' }; return $true }
    if (-not (Engine-Ready 'ws')) { Send-Json $ctx 503 @{ error = "The coding workspace isn't running." }; return $true }
    $op = switch ($path) { '/gw/code/chats' { if ($m -eq 'GET') { 'list' } } '/gw/code/chats/new' { 'new' } '/gw/code/chats/rename' { 'rename' } '/gw/code/chats/delete' { 'delete' } }
    if (-not $op -or ($op -ne 'list' -and $m -ne 'POST')) { Send-Json $ctx $(if ($op) { 405 } else { 404 }) @{ error = $(if ($op) { 'method' } else { 'not found' }) }; return $true }
    $id = [string]$data['id']; $title = $null
    if (($op -in 'rename', 'delete') -and $id -notmatch '^ses_?[A-Za-z0-9]+$') { Send-Json $ctx 404 @{ error = 'That chat is not in this project.' }; return $true }
    if ($op -eq 'rename') {
        $title = (([string]$data['title']) -replace '[\x00-\x1f\x7f]', ' ' -replace '\s+', ' ').Trim()
        if (-not $title -or $title.Length -gt 100) { Send-Json $ctx 400 @{ error = 'Use 1 to 100 characters.' }; return $true }
    }
    Start-Work $OcWork @($ctx, $op, $dir, $id, $title, $Code, $Root, $LogDir, [string](Model-Names).code_id) | Out-Null; return $true
}
# Streams a zip of $dirs (each as its own top folder, .git left out) from a temp file, on a work runspace.
$ZipScript = {
    param($ctx, $dirs, $name)
    $res = $ctx.Response
    $tmp = Join-Path $env:TEMP ("northstar-zip-" + [Guid]::NewGuid().ToString('N') + '.zip')
    try {
        Add-Type -AssemblyName System.IO.Compression
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $fs = [IO.File]::Create($tmp)
        $za = New-Object IO.Compression.ZipArchive($fs, [IO.Compression.ZipArchiveMode]::Create)
        try {
            foreach ($d in $dirs) {
                $base = [IO.Path]::GetDirectoryName($d)
                $wall = Test-Path -LiteralPath (Join-Path $d '.opencode\.northstar')
                $top = (Split-Path -Leaf $d) + '/'
                # Manual walk: EnumerateFiles 'AllDirectories' follows junctions, which would zip files from
                # outside the project. A directory that is a reparse point is skipped, not descended into.
                $stack = New-Object System.Collections.Stack; $stack.Push($d)
                while ($stack.Count) {
                    $cur = $stack.Pop()
                    try { $subs = [IO.Directory]::EnumerateDirectories($cur) } catch { $subs = @() }
                    foreach ($s in @($subs)) {
                        $di = New-Object IO.DirectoryInfo($s)
                        if (-not ($di.Attributes -band [IO.FileAttributes]::ReparsePoint)) { $stack.Push($s) }
                    }
                    try { $files = [IO.Directory]::EnumerateFiles($cur) } catch { $files = @() }
                    foreach ($f in @($files)) {
                        $rel = $f.Substring($base.Length + 1) -replace '\\', '/'
                        if ($wall -and $rel -in "${top}opencode.json", "${top}opencode.jsonc") { continue }
                        if ($rel -match '(^|/)\.(git|opencode)/' -or $rel -match '\.northstar-upload$') { continue }   # runs on its own runspace: $UploadPartial isn't visible here
                        try { if ([IO.File]::GetAttributes($f) -band [IO.FileAttributes]::ReparsePoint) { continue } } catch { continue }   # a file link points outside too
                        try { [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($za, $f, $rel) } catch {}
                    }
                }
            }
        } finally { $za.Dispose(); $fs.Dispose() }
        $in = [IO.File]::OpenRead($tmp)
        try {
            $res.StatusCode = 200; $res.ContentType = 'application/zip'
            $res.Headers['Content-Disposition'] = "attachment; filename=`"$name`""; $res.Headers['Cache-Control'] = 'no-store'
            $res.ContentLength64 = $in.Length
            $in.CopyTo($res.OutputStream, 1048576)
        } finally { $in.Dispose() }
    } catch { try { $res.StatusCode = 500 } catch {} }
    finally { try { $res.Close() } catch {}; Remove-Item -LiteralPath $tmp -Force -ErrorAction SilentlyContinue }
}
$PreviewShim = '<script>(function(){function m(){var d={};return{getItem:function(k){return Object.prototype.hasOwnProperty.call(d,k)?d[k]:null},setItem:function(k,v){d[k]=String(v)},removeItem:function(k){delete d[k]},clear:function(){d={}},key:function(i){return Object.keys(d)[i]||null},get length(){return Object.keys(d).length}}}["localStorage","sessionStorage"].forEach(function(n){try{window[n].length}catch(e){try{Object.defineProperty(window,n,{value:m(),configurable:true})}catch(_){}}})})();</script>'
# Returns $true when it answered the request.
function Handle-CodeFiles($ctx, $m, $path) {
    $req = $ctx.Request
    if ($m -eq 'GET' -and $path -eq '/gw/code/tree') {
        $q = [Web.HttpUtility]::ParseQueryString($req.Url.Query)
        $dir = Project-Dir ([string]$q['project'])
        if (-not $dir) { Send-Json $ctx 404 @{ error = 'No such project.' }; return $true }
        $r = Code-Files $dir $CodeFileCap
        # Newest first, sorted with .NET (rows from a pipeline come out PSObject-wrapped, which $Json.Serialize rejects).
        $rows = $r.rows.ToArray(); $keys = New-Object 'long[]' $rows.Length
        for ($k = 0; $k -lt $rows.Length; $k++) { $keys[$k] = -[long]$rows[$k]['m'] }
        [Array]::Sort($keys, $rows)
        Send-Json $ctx 200 ([ordered]@{ project = [string](Split-Path -Leaf $dir); path = [string]$dir; files = $rows; count = $r.count; bytes = $r.bytes
                                        last = $r.last; truncated = [bool]($r.count -gt $CodeFileCap) }); return $true
    }
    if ($m -in 'GET', 'HEAD' -and $path -like '/gw/code/raw/*') {
        $rest = $path.Substring(13); $i = $rest.IndexOf('/')
        if ($i -lt 1) { Send-Json $ctx 404 @{ error = 'not found' }; return $true }
        $dir = Project-Dir ([Uri]::UnescapeDataString($rest.Substring(0, $i)))
        $rel = [Uri]::UnescapeDataString($rest.Substring($i + 1))
        $full = if ($dir -and $rel -and $rel -notmatch '(^|/)\.(git|opencode)(/|$)') { Inside $dir $rel } else { $null }
        if (-not $full) { Send-Json $ctx 404 @{ error = 'not found' }; return $true }
        if ((Test-Path -LiteralPath $full -PathType Container)) { $full = Inside $dir "$rel/index.html"; if (-not $full) { Send-Json $ctx 404 @{ error = 'not found' }; return $true } }
        # Pages the model wrote run with an opaque origin: they can't read Northstar's data or call its API.
        $ctx.Response.Headers['Content-Security-Policy'] = 'sandbox allow-scripts allow-forms allow-modals allow-popups allow-downloads'
        $q = [Web.HttpUtility]::ParseQueryString($req.Url.Query)
        if ($q['download']) { $ctx.Response.Headers['Content-Disposition'] = "attachment; filename=`"$([IO.Path]::GetFileName($full) -replace '"', '')`"" }
        # HTML previews get a tiny shim: in the sandbox, localStorage/sessionStorage throw, which breaks many pages
        # (saved scores, settings). The shim swaps in an in-memory store (kept until the preview reloads).
        if (-not $q['download'] -and [IO.Path]::GetExtension($full).ToLower() -in '.html', '.htm' -and (Test-Path -LiteralPath $full -PathType Leaf)) {
            $fi = New-Object IO.FileInfo($full)
            if ($fi.Length -lt 20MB) {
                $html = [IO.File]::ReadAllText($full)
                $at = 0; $mm = [regex]::Match($html, '<head\b[^>]*>', 'IgnoreCase'); if ($mm.Success) { $at = $mm.Index + $mm.Length }
                $html = $html.Insert($at, $PreviewShim)
                Send $ctx 200 ($Utf8.GetBytes($html)) 'text/html; charset=utf-8' 'no-cache'; return $true
            }
        }
        Send-File $ctx $full 'no-cache'; return $true
    }
    # Edit a text file in place from Preview: {project, path, text, m}. Only files that exist (no new files), only
    # through real folders (a link the agent made could point anywhere: the gateway writes with more rights than it),
    # and only if nothing changed the file since the page loaded it (m = its time then, from /gw/code/tree).
    if ($m -eq 'POST' -and $path -eq '/gw/code/save') {
        $data = Read-Json $ctx
        $dir = Project-Dir ([string]$data['project']); $rel = [string]$data['path']; $text = [string]$data['text']
        $full = if ($dir -and $rel -and $rel -notmatch '(^|/)\.(git|opencode)(/|$)') { Inside $dir $rel } else { $null }
        if (-not $full -or -not (Test-Path -LiteralPath $full -PathType Leaf)) { Send-Json $ctx 404 @{ error = 'That file is gone. Refresh Artifacts.' }; return $true }
        for ($p = $full; $p.Length -gt $dir.Length; $p = [IO.Path]::GetDirectoryName($p)) {
            if ([IO.File]::GetAttributes($p) -band [IO.FileAttributes]::ReparsePoint) { Send-Json $ctx 403 @{ error = 'This file is reached through a link, so it can only be changed outside Northstar.' }; return $true }
        }
        $fi = New-Object IO.FileInfo($full)
        if ($fi.Length -gt 2MB -or $text.Length -gt 2MB) { Send-Json $ctx 413 @{ error = 'Too big to edit here (2 MB at most). Download it instead.' }; return $true }
        $now = [long]([DateTimeOffset]$fi.LastWriteTimeUtc).ToUnixTimeMilliseconds()
        # m is required: without it a save can't be checked for staleness, so it is refused (the page always sends it).
        $mv = [long]0
        if (-not [long]::TryParse([string]$data['m'], [ref]$mv)) { Send-Json $ctx 400 @{ error = 'This save has no version (m) to check against. Reload the file, then edit again.' }; return $true }
        if ($mv -ne $now) { Send-Json $ctx 409 @{ error = 'The file changed since you opened it (the agent may be working on it). Reload it, then edit again.'; m = $now }; return $true }
        try {
            # Keep the file's line endings and byte-order mark, so Windows PowerShell 5.1 still reads it the same way.
            $old = [IO.File]::ReadAllBytes($full)
            $bom = $old.Length -ge 3 -and $old[0] -eq 0xEF -and $old[1] -eq 0xBB -and $old[2] -eq 0xBF
            $text = $text -replace "`r`n", "`n"
            if ($Utf8.GetString($old).Contains("`r`n")) { $text = $text -replace "`n", "`r`n" }
            [IO.File]::WriteAllText($full, $text, (New-Object Text.UTF8Encoding $bom))
        } catch { Send-Json $ctx 500 @{ error = "Couldn't save it: $($_.Exception.Message)" }; return $true }
        Log "a code file was edited ($($text.Length) characters)"
        Send-Json $ctx 200 @{ ok = $true; m = [long]([DateTimeOffset](New-Object IO.FileInfo($full)).LastWriteTimeUtc).ToUnixTimeMilliseconds() }; return $true
    }
    if ($m -eq 'GET' -and $path -eq '/gw/code/zip') {
        $q = [Web.HttpUtility]::ParseQueryString($req.Url.Query)
        $dirs = @(); foreach ($n in ([string]$q['projects']).Split('|')) { $d = Project-Dir $n; if ($d) { $dirs += $d } }
        if (-not $dirs.Count) { Send-Json $ctx 404 @{ error = 'No such project.' }; return $true }
        $name = if ($dirs.Count -eq 1) { (Split-Path -Leaf $dirs[0]) + '.zip' } else { "northstar-code-$($dirs.Count)-projects-$(Get-Date -Format 'yyyy-MM-dd').zip" }
        $name = $name -replace '[^\w .\-]', '_'
        Start-Work $ZipScript @($ctx, $dirs, $name) | Out-Null; return $true
    }
    if ($m -eq 'GET' -and $path -eq '/gw/code/all') {
        $list = New-Object System.Collections.ArrayList; $total = [long]0
        $ocUp = [bool](Engine-Ready 'ws')
        if (Test-Path -LiteralPath $CodeRoot) {
            foreach ($d in @(Get-ChildItem -LiteralPath $CodeRoot -Directory -ErrorAction SilentlyContinue | Where-Object { $_.Name -notlike '.*' })) {
                $r = Code-Files $d.FullName 0; $total += $r.bytes
                $last = if ($r.last) { $r.last } else { [long]([DateTimeOffset]$d.LastWriteTimeUtc).ToUnixTimeMilliseconds() }
                [void]$list.Add([ordered]@{ name = [string]$d.Name; path = [string]$d.FullName; bytes = $r.bytes; files = $r.count; modified = $last
                                            created = [long]([DateTimeOffset]$d.CreationTimeUtc).ToUnixTimeMilliseconds()
                                            git = [bool](Test-Path -LiteralPath (Join-Path $d.FullName '.git')); sessions = @() })
            }
        }
        $free = $null; try { $free = [long](New-Object IO.DriveInfo ([IO.Path]::GetPathRoot($CodeRoot))).AvailableFreeSpace } catch {}
        $out = [ordered]@{ root = [string]$CodeRoot; projects = $list.ToArray(); bytes = $total; free = $free; sessions_known = $ocUp }
        # Each project's chats come from OpenCode: ask it off the main loop (one call per project).
        if ($ocUp -and $list.Count) { Start-Work $OcWork @($ctx, 'all', $null, $null, $null, $Code, $Root, $LogDir, $out) | Out-Null; return $true }
        Send-Json $ctx 200 $out; return $true
    }
    if ($m -eq 'POST' -and $path -eq '/gw/code/delete') {
        $data = Read-Json $ctx
        $dirs = @(); $failed = New-Object System.Collections.ArrayList
        foreach ($n in @($data['names'] | Select-Object -Unique)) {
            $d = Project-Dir ([string]$n)
            if (-not $d) { continue }
            if (@($Tasks.Values | Where-Object { $_.kind -eq 'import' -and $_.status -eq 'running' -and [string]$_.dir -eq $d }).Count) {
                [void]$failed.Add([ordered]@{ name = [string]$n; error = 'It is still being imported. Delete it when that finishes.' }); continue
            }
            if (AgentJob-In $d) { [void]$failed.Add([ordered]@{ name = [string]$n; error = 'The agent waits for something that Studio makes for it. Let that finish or stop it, then delete it.' }); continue }
            $dirs += [string]$d
        }
        Start-Work $OcWork @($ctx, 'remove', $dirs, $NorthstarHomes, $null, $Code, $Root, $LogDir, $failed) | Out-Null; return $true
    }
    if ($m -eq 'POST' -and $path -eq '/gw/code/rename') {
        $data = Read-Json $ctx
        $r = Rename-CodeProject ([string]$data['from']) ([string]$data['to'])
        Send-Json $ctx $r.code $r.body; return $true
    }
    return $false
}
# Renames a project folder and moves its OpenCode chats to the new folder (OpenCode's own /session/{id}/move),
# so the project's chats stay with it. Refuses while the agent is working there or files are still arriving, and
# while the workspace is off (the chats can only move while OpenCode runs).
function Rename-CodeProject($from, $to) {
    $fail = { param($c, $e) @{ code = $c; body = @{ error = $e } } }
    $old = Project-Dir $from
    if (-not $old) { return & $fail 404 'No such project.' }
    # Same rules as New project.
    $name = ($to.Trim() -replace '[^\w .\-]', '' -replace '\s+', ' ').Trim(' ', '.')
    if (-not $name -or $name.Length -gt 60) { return & $fail 400 'Use letters, numbers, spaces, dots or dashes (up to 60).' }
    if ($name -ne $to.Trim()) { return & $fail 400 "Names can only use letters, numbers, spaces, dots and dashes. Try `"$name`"." }
    if (($name -replace '\..*$', '') -match '^(con|prn|aux|nul|com\d|lpt\d)$') { return & $fail 400 "Windows doesn't allow a folder called $name." }
    $oldName = Split-Path -Leaf $old
    if ($name -ceq $oldName) { return @{ code = 200; body = [ordered]@{ ok = $true; name = $name; path = [string]$old; sessions = 0 } } }
    $new = Join-Path $CodeRoot $name
    $caseOnly = $name -eq $oldName   # -eq ignores case: Windows sees the same folder
    if (-not $caseOnly -and (Test-Path -LiteralPath $new)) { return & $fail 409 "There's already a project called $name." }
    # Busy checks: a GitHub import still unpacking, an upload still streaming in, or the agent mid-answer.
    foreach ($t in @($Tasks.Values)) {
        if ($t.kind -eq 'import' -and $t.status -eq 'running' -and [string]$t.dir -eq $old) { return & $fail 409 'This project is still being imported. Rename it when that finishes.' }
    }
    if (AgentJob-In $old) { return & $fail 409 'The agent waits for something that Studio makes for this project. Let that finish or stop it, then rename.' }
    if (@(Get-ChildItem -LiteralPath $old -Recurse -Force -Filter '*-upload' -ErrorAction SilentlyContinue | Where-Object Name -match $UploadPartial | Select-Object -First 1).Count) {
        return & $fail 409 'Files are still uploading into this project. Rename it when they finish.'
    }
    if (-not (Engine-Ready 'ws')) { return & $fail 409 'Open Code first (its workspace has to run), so the project''s chats can move with it.' }
    $ids = New-Object System.Collections.ArrayList
    $q = "?limit=200&directory=$([Uri]::EscapeDataString($old))"
    for ($i = 0; $i -lt 50; $i++) {
        $r = Oc-Send 'GET' "/session$q"
        if (-not $r -or -not $r.IsSuccessStatusCode) { return & $fail 502 "Couldn't read the project's chats from the workspace, so nothing was renamed." }
        $page = $Json.DeserializeObject($r.Content.ReadAsStringAsync().Result)
        foreach ($x in @($page['data'])) { if ($x -is [Collections.IDictionary] -and [string]$x['location']['directory'] -eq $old) { [void]$ids.Add([string]$x['id']) } }
        $next = $null; try { $next = $page['cursor']['next'] } catch {}
        if (-not $next) { break }
        $q = "?limit=200&cursor=$([Uri]::EscapeDataString([string]$next))"
    }
    $st = Oc-Send 'GET' '/session/active'
    if ($st -and $st.IsSuccessStatusCode) {
        $act = $Json.DeserializeObject($st.Content.ReadAsStringAsync().Result)['data']
        if ($act -is [Collections.IDictionary] -and @($ids | Where-Object { $act.ContainsKey($_) }).Count) {
            return & $fail 409 'Northstar Code is working in this project right now. Let it finish (or stop it), then rename.'
        }
    }
    # Rename the folder (a case-only change goes through a temporary name). Code watches folders inside a project it has
    # loaded: it is told to let go of this one, and gets a moment to.
    $moved = $false; $err = $null
    for ($i = 0; $i -lt 6 -and -not $moved; $i++) {
        [void](Oc-Send 'DELETE' "/debug/location?location%5Bdirectory%5D=$([Uri]::EscapeDataString($old))")
        try {
            if ($caseOnly) { $tmp = "$old.northstar-rename"; [IO.Directory]::Move($old, $tmp); [IO.Directory]::Move($tmp, $new) }
            else { [IO.Directory]::Move($old, $new) }
            $moved = $true
        } catch { $err = $_.Exception.GetBaseException().GetType().Name; Start-Sleep -Milliseconds 500 }
    }
    if (-not $moved) {
        if ($caseOnly -and (Test-Path -LiteralPath "$old.northstar-rename")) { try { [IO.Directory]::Move("$old.northstar-rename", $old) } catch {} }
        Log "a code project could not be renamed ($err)"
        return & $fail 409 'A program on your computer has a file in this project open, so it could not be renamed. Close it and try again.'
    }
    # Move the chats. One that won't move stays filed under the old folder name: say so rather than hide it.
    $n = 0; $lost = 0
    foreach ($id in $ids) {
        $r = Oc-Send 'POST' "/session/$id/move" @{ directory = [string]$new }
        if ($r -and $r.IsSuccessStatusCode) { $n++ } else { $lost++ }
    }
    if ($lost) { Log "a code project was renamed ($n chats moved, $lost could not be moved)"; return @{ code = 200; body = [ordered]@{ ok = $true; name = $name; path = [string]$new; sessions = $n; warning = "$lost chat(s) couldn't move to the new name." } } }
    Log "a code project was renamed ($n chats moved)"
    return @{ code = 200; body = [ordered]@{ ok = $true; name = $name; path = [string]$new; sessions = $n } }
}

# ---------------- Code settings: what the agent may do (C:\Northstar\Engine\config\code-settings.json, llm-config.ps1) ----------------
#   GET  /gw/code/settings   {websearch, webfetch, webfetch_ask, bash, explain, fence, github, github_token, mcp:[{name, enabled, kind, host, builtin, asks, token, tools:{tools, tokens, shown}|null}], mcp_share, github_tools,
#                             catalog:[{id, title, about, sends, who, added}], skills:[{name, source, editable, overrides, description}], workspace}
#   POST /gw/code/settings   {websearch?, webfetch?, webfetch_ask?, bash?, explain?, fence?, github?, mcp?:{name: on}, mcp_remove?:name,
#                             mcp_add?:{catalog} | {name, url, key?} | {name, command, key_env?, key?},
#                             key?:{name: 'github' | add-on name, value: the key, '' removes it},
#                             skill_save?:{name, text}, skill_delete?:name}   keys are write-only; skills are your own
#                            -> same as GET; saved for the next start
#   POST /gw/code/settings/start   starts OpenCode if it is off, without a model (mode.ps1 workspace)
#   POST /gw/code/settings/apply   rewrites OpenCode's config and restarts the workspace if it runs (mode.ps1 ocsync)
#   GET  /gw/code/skill?name=   one of your own skills' text (for editing); 404 if it isn't yours
function Code-SettingsOut {
    $cs = Get-CodeSettings; $sizes = Get-McpSizes $cs   # what each add-on's tools take of the context, once Code has run with it
    $list = New-Object System.Collections.ArrayList
    foreach ($k in $cs.mcp.Keys) {
        $e = $cs.mcp[$k]
        $u = $null; $host_ = if ($e['type'] -eq 'remote' -and [Uri]::TryCreate([string]$e['url'], [UriKind]::Absolute, [ref]$u)) { $u.Host } else { '' }
        $builtin = Test-McpBuiltin $k $e
        [void]$list.Add([ordered]@{ name = [string]$k; enabled = -not ($e['enabled'] -eq $false); kind = [string]$e['type']
            host = $host_; builtin = $builtin; asks = -not $builtin; token = [bool](Test-Path -LiteralPath (Get-McpTokenFile $k))
            title = $(if ($builtin) { $CodeMcpCatalog[$k].title } else { [string]$k })
            command = $(if ($e['type'] -eq 'local') { (@($e['command']) | ForEach-Object { if ("$_" -match '\s') { "`"$_`"" } else { "$_" } }) -join ' ' } else { '' })
            key_env = [string]$e['key_env']; tools = $sizes[$k] })
    }
    $cat = New-Object System.Collections.ArrayList
    foreach ($k in $CodeMcpCatalog.Keys) { $c = $CodeMcpCatalog[$k]; [void]$cat.Add([ordered]@{ id = $k; title = $c.title; about = $c.about; sends = $c.sends; who = $c.who; added = $cs.mcp.Contains($k) }) }
    $fo = New-Object System.Collections.ArrayList   # a foreach statement: dictionaries from a pipeline come out PSObject-wrapped
    foreach ($f in @($cs.folders)) { if ($f) { [void]$fo.Add([ordered]@{ path = [string]$f.path; write = [bool]$f.write; exists = [bool](Test-Path -LiteralPath $f.path -PathType Container) }) } }
    return [ordered]@{
        websearch = [bool]$cs.websearch; webfetch = [bool]$cs.webfetch; webfetch_ask = [bool]$cs.webfetch_ask; bash = [string]$cs.bash; explain = [bool]$cs.explain; fence = [bool]$cs.fence; admin = [bool]$cs.admin; habits = [bool]$cs.habits; bigjobs = [bool]$cs.bigjobs; loopguard = [bool]$cs.loopguard; loop_reads = [int]$cs.loop_reads; loop_compactions = [int]$cs.loop_compactions; mcp_share = [int]$cs.mcp_share; freshsummary = [bool]$cs.freshsummary; aboutpc = [bool]$cs.aboutpc; pastchats = [bool]$cs.pastchats; studio = [bool]$cs.studio; github = [bool]$cs.github
        github_token = [bool](Test-Path -LiteralPath $CodeGithubToken)   # only whether it exists; never its value
        github_tools = $sizes['github']; mcp = $list.ToArray(); catalog = $cat.ToArray(); workspace = [bool](Engine-Ready 'ws')
        gwadmin = [bool]$IsAdmin   # gw\setup.ps1: whether Northstar itself has admin rights (the agent's admin switch needs them)
        sandbox = [bool](Get-AgentSandbox); wall_open = @(@(if ($aw = Get-AgentWall) { $aw['open'] }) | Where-Object { $_ } | ForEach-Object { [string]$_ }); folders = $fo.ToArray(); skills = @(Get-Skills)
        applying = [bool]((Test-CodeApplying) -or $script:CodeApplyAgain)   # the page waits for this before it reloads
    }
}
$CodeApply = $null        # @{ proc; outFile; started }: the running mode.ps1 ocsync
$CodeApplyAgain = $false  # an apply came in while one ran: its settings were saved after that run read them, so run again
function Test-CodeApplying { return [bool]($script:CodeApply -and -not $script:CodeApply.proc.HasExited) }
function Start-CodeApply($mode = 'ocsync') {
    $out = Join-Path $env:TEMP 'northstar-mode-ocsync.txt'
    $p = Start-Process -FilePath 'powershell.exe' -WindowStyle Hidden -PassThru -RedirectStandardOutput $out `
        -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "$Root\mode.ps1", $mode)
    $script:CodeApply = @{ proc = $p; outFile = $out; started = Get-Date }; $script:CodeApplyAgain = $false
    Log "code settings: applying (mode.ps1 $mode)"
}
# Main loop: start the queued apply once the running one is done (and no model switch is under way).
function Tick-CodeApply {
    if (-not $script:CodeApplyAgain -or (Test-CodeApplying)) { return }
    if ($script:Switch -and $script:Switch.stage -notin 'done', 'error') { return }
    Start-CodeApply
}
# GET/POST /gw/code/profile {text}: your own words for the agent (agent-profile.md). Saving rewrites the agent's rules
# (mode.ps1 rules, no restart): OpenCode picks them up on the next message, in open chats too.
function Handle-CodeProfile($ctx, $m) {
    if ($m -eq 'POST') {
        $t = (([string](Read-Json $ctx)['text']) -replace "`r`n", "`n").Trim()
        if ($t.Length -gt 20000) { Send-Json $ctx 400 @{ error = 'Keep your profile under 20,000 characters: it goes into every chat.' }; return }
        try {
            if ($t) { [IO.File]::WriteAllText($AgentProfileFile, $t + "`n", (New-Object Text.UTF8Encoding $false)) }
            elseif (Test-Path -LiteralPath $AgentProfileFile) { Remove-Item -LiteralPath $AgentProfileFile -Force }
        } catch { Send-Json $ctx 500 @{ error = "Couldn't save your profile: $($_.Exception.Message)" }; return }
        Start-Process -FilePath 'powershell.exe' -WindowStyle Hidden -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "$Root\mode.ps1", 'rules') | Out-Null
        Log "code profile: saved ($($t.Length) characters)"
    } elseif ($m -ne 'GET') { Send-Json $ctx 405 @{ error = 'method' }; return }
    $t = if (Test-Path -LiteralPath $AgentProfileFile) { [IO.File]::ReadAllText($AgentProfileFile).TrimEnd() } else { '' }
    Send-Json $ctx 200 @{ text = $t }
}
# Which change in a Code settings request loosens the agent's wall: '' for none, else what it is (for the message).
# Turning a switch back to the safe side is never one.
function Get-RiskyCodeChange($data, $cs) {
    if ($data.ContainsKey('fence') -and -not [bool]$data['fence'] -and $cs.fence) { return 'Turning the fence off' }
    if ($data.ContainsKey('admin') -and [bool]$data['admin'] -and -not $cs.admin) { return 'Admin rights for the agent' }
    if ([string]$data['bash'] -eq 'allow' -and $cs.bash -ne 'allow') { return 'Running commands without asking' }
    if ($data.ContainsKey('webfetch_ask') -and -not [bool]$data['webfetch_ask'] -and $cs.webfetch_ask) { return 'Opening web pages without asking' }
    if ($data['folders'] -is [array]) {
        $had = @{}; foreach ($f in @($cs.folders)) { $had[([string]$f['path']).Trim().TrimEnd('\').ToLowerInvariant()] = [bool]$f['write'] }
        foreach ($x in $data['folders']) {
            $fp = ([string]$x['path']).Trim().TrimEnd('\').ToLowerInvariant()
            if ($fp -and (-not $had.ContainsKey($fp) -or ([bool]$x['write'] -and -not $had[$fp]))) { return 'Giving the agent another folder' }
        }
    }
    if ($data['mcp_add'] -is [System.Collections.IDictionary] -and $data['mcp_add']['command']) { return 'An add-on that runs a program on this computer' }
    return ''
}
function Handle-CodeSettings($ctx, $m, $path) {
    if ($path -eq '/gw/code/profile') { Handle-CodeProfile $ctx $m; return $true }
    if ($path -eq '/gw/code/skill') {   # read one of your own skills to edit it (GET ?name=)
        if ($m -ne 'GET') { Send-Json $ctx 405 @{ error = 'method' }; return $true }
        $q = [Web.HttpUtility]::ParseQueryString($ctx.Request.Url.Query)
        $r = Get-SkillText ([string]$q['name'])
        if ($r.error) { Send-Json $ctx 404 @{ error = $r.error }; return $true }
        Send-Json $ctx 200 ([ordered]@{ name = ([string]$q['name']).Trim(); text = $r.text }); return $true
    }
    if ($path -notin '/gw/code/settings', '/gw/code/settings/apply', '/gw/code/settings/start') { return $false }
    if ($m -eq 'GET' -and $path -eq '/gw/code/settings') { Send-Json $ctx 200 (Code-SettingsOut); return $true }
    if ($m -ne 'POST') { Send-Json $ctx 405 @{ error = 'method' }; return $true }
    if ($path -eq '/gw/code/settings') {
        $data = Read-Json $ctx
        $cs = Get-CodeSettings
        # Loosening the agent's wall is the owner's, at this PC (gw\setup.ps1 Test-RiskyChangeAllowed). Checked before
        # anything is saved, keys included.
        $risky = Get-RiskyCodeChange $data $cs
        if ($risky -and -not (Test-RiskyChangeAllowed $ctx.Request)) { Send-OwnerOnly $ctx $risky; return $true }
        foreach ($k in 'websearch', 'webfetch', 'webfetch_ask', 'explain', 'fence', 'admin', 'habits', 'bigjobs', 'loopguard', 'freshsummary', 'aboutpc', 'pastchats', 'studio', 'github') { if ($data.ContainsKey($k)) { $cs[$k] = [bool]$data[$k] } }
        foreach ($k in 'loop_reads', 'loop_compactions') {
            if (-not $data.ContainsKey($k)) { continue }
            if ($data[$k] -isnot [int] -or $data[$k] -lt 1 -or $data[$k] -gt 99) { Send-Json $ctx 400 @{ error = 'The loop breaker limits are whole numbers from 1 to 99.' }; return $true }
            $cs[$k] = $data[$k]
        }
        if ($data.ContainsKey('mcp_share')) {
            if ($data['mcp_share'] -isnot [int] -or $data['mcp_share'] -lt 0 -or $data['mcp_share'] -gt 100) { Send-Json $ctx 400 @{ error = 'The share for add-ons is a whole number from 0 to 100.' }; return $true }
            $cs.mcp_share = $data['mcp_share']
        }
        if ($data['folders'] -is [array]) {
            $fl = New-Object System.Collections.ArrayList
            foreach ($x in $data['folders']) {
                $fp = ([string]$x['path']).Trim().TrimEnd('\')
                if (-not $fp) { continue }
                if (-not [IO.Path]::IsPathRooted($fp) -or -not (Test-Path -LiteralPath $fp -PathType Container)) { Send-Json $ctx 400 @{ error = "Not a folder on your computer: $fp" }; return $true }
                [void]$fl.Add([ordered]@{ path = [IO.Path]::GetFullPath($fp); write = [bool]$x['write'] })
            }
            $cs.folders = $fl.ToArray()
        }
        if ($data.ContainsKey('bash')) {
            if ([string]$data['bash'] -notin 'ask', 'allow') { Send-Json $ctx 400 @{ error = "bash must be 'ask' or 'allow'." }; return $true }
            $cs.bash = [string]$data['bash']
        }
        if ($data['mcp'] -is [System.Collections.IDictionary]) {
            foreach ($k in $data['mcp'].Keys) { if ($cs.mcp.Contains($k)) { $cs.mcp[$k]['enabled'] = [bool]$data['mcp'][$k] } }
        }
        # Add an add-on: a built-in one by id, the user's own remote server (name + address), or a program on this PC
        # (name + command; it runs with the agent's rights, and the page asks first). An optional key goes to secrets\.
        $keyFor = $null
        if ($data['mcp_add'] -is [System.Collections.IDictionary]) {
            $a = $data['mcp_add']; $id = [string]$a['catalog']; $name = ([string]$a['name']).Trim()
            if ($id) {
                if (-not $CodeMcpCatalog.Contains($id)) { Send-Json $ctx 400 @{ error = 'Unknown add-on.' }; return $true }
                $name = $id; $entry = [ordered]@{ type = 'remote'; url = $CodeMcpCatalog[$id].url; oauth = $false; enabled = $true }
            } elseif ($a['command']) {
                $bad = Test-McpName $name $cs; $sp = Split-McpCommand ([string]$a['command']); if (-not $bad) { $bad = $sp.error }
                $ke = ([string]$a['key_env']).Trim()
                if (-not $bad -and $ke -and $ke -notmatch '^[A-Za-z_][A-Za-z0-9_]{0,63}$') { $bad = 'Key variable: letters, numbers and _ only, e.g. MY_API_KEY.' }
                if ($bad) { Send-Json $ctx 400 @{ error = $bad }; return $true }
                $entry = [ordered]@{ type = 'local'; command = $sp.argv; enabled = $true }
                if ($ke) { $entry['key_env'] = $ke }
            } else {
                $url = ([string]$a['url']).Trim(); $bad = Test-McpAddon $name $url $cs
                if ($bad) { Send-Json $ctx 400 @{ error = $bad }; return $true }
                $entry = [ordered]@{ type = 'remote'; url = $url; oauth = $false; enabled = $true }
            }
            if ([string]$a['key']) { $bad = Set-McpKey $name ([string]$a['key']); if ($bad) { Send-Json $ctx 400 @{ error = $bad }; return $true } }
            $cs.mcp[$name] = $entry
            Log "code settings: add-on added: $name ($(if ($entry.type -eq 'local') { 'program on this computer: ' + @($entry.command)[0] } else { ([Uri]$entry.url).Host }))$(if ([string]$a['key']) { ', key saved' })"
        }
        # An add-on's key (or the GitHub token): saved to secrets\, never sent back; '' removes it.
        if ($data['key'] -is [System.Collections.IDictionary]) {
            $kn = [string]$data['key']['name']
            if ($kn -ne 'github' -and -not $cs.mcp.Contains($kn)) { Send-Json $ctx 404 @{ error = 'No such add-on.' }; return $true }
            $bad = Set-McpKey $kn ([string]$data['key']['value']); if ($bad) { Send-Json $ctx 400 @{ error = $bad }; return $true }
            if ($kn -eq 'github' -and [string]$data['key']['value']) { $cs.github = $true }   # adding the token turns the add-on on
            Log "code settings: key for $kn $(if ([string]$data['key']['value']) { 'saved' } else { 'removed' })"
        }
        if ($data['mcp_remove']) {
            $name = [string]$data['mcp_remove']
            if ($cs.mcp.Contains($name)) { $cs.mcp.Remove($name); [void](Set-McpKey $name ''); Log "code settings: add-on removed: $name (and its key)" }
        }
        # Your own skills (config\skills\<name>\SKILL.md). Built-ins come from the repo and are not edited here; a user
        # skill with a built-in's name overrides it. Saved to disk, so the page applies (ocsync) to reach OpenCode.
        if ($data['skill_save'] -is [System.Collections.IDictionary]) {
            $s = $data['skill_save']; $sn = ([string]$s['name']).Trim()
            $bad = Set-Skill $sn ([string]$s['text'])
            if ($bad) { Send-Json $ctx 400 @{ error = $bad }; return $true }
            Log "code settings: skill saved: $sn"
        }
        if ($data['skill_delete']) {
            $sn = ([string]$data['skill_delete']).Trim()
            $bad = Remove-Skill $sn
            if ($bad) { Send-Json $ctx 400 @{ error = $bad }; return $true }
            Log "code settings: skill deleted: $sn"
        }
        try { Save-CodeSettings $cs } catch { Send-Json $ctx 500 @{ error = "Couldn't save the settings: $($_.Exception.Message)" }; return $true }
        Log "code settings: websearch=$($cs.websearch) webfetch=$($cs.webfetch)/ask=$($cs.webfetch_ask) bash=$($cs.bash) explain=$($cs.explain) fence=$($cs.fence) admin=$($cs.admin) habits=$($cs.habits) bigjobs=$($cs.bigjobs) loopguard=$($cs.loopguard)/$($cs.loop_reads)/$($cs.loop_compactions) mcp_share=$($cs.mcp_share) freshsummary=$($cs.freshsummary) aboutpc=$($cs.aboutpc) pastchats=$($cs.pastchats) studio=$($cs.studio) folders=$(@($cs.folders).Count) github=$($cs.github)"
        Send-Json $ctx 200 (Code-SettingsOut); return $true
    }
    # apply: a short PowerShell run, off the main loop (the page polls GET until 'workspace' is back)
    if ($script:Switch -and $script:Switch.stage -notin 'done', 'error') { Send-Json $ctx 409 @{ error = 'Your computer is switching models. Try again in a moment.' }; return $true }
    # start: OpenCode alone, no model and no GPU change, so Code can be looked around (it is off after a reboot).
    if ($path -eq '/gw/code/settings/start') {
        $w = Get-WallProblem (Get-CodeSettings); if ($w) { Send-Json $ctx 409 @{ error = $w }; return $true }
        if (-not (Engine-Ready 'ws') -and -not (Test-CodeApplying)) { Start-CodeApply 'workspace' }
        Send-Json $ctx 202 @{ ok = $true }; return $true
    }
    # One already running read the settings before this request's changes: queue one more run (Tick-CodeApply).
    if (Test-CodeApplying) { $script:CodeApplyAgain = $true; Log 'code settings: apply queued behind the running one' }
    else { Start-CodeApply }
    Send-Json $ctx 202 @{ ok = $true; applying = $true }; return $true
}
