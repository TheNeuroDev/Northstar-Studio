# Studio > Clip: a YouTube link or an uploaded video in, captioned short clips out (dot-sourced by gateway.ps1).
#
# Runs autoclip (github.com/artbyjazi/autoclip, MIT; installed by tools\setup-clip.ps1 into C:\AI\clip) through
# tools\clip_run.py, which writes its progress to a JSON file this script polls. autoclip transcribes with
# faster-whisper, asks the local chat model (llama-server, lumen-chat) for the best moments, tracks the speaker,
# burns in captions and exports MP4s. Finished clips are copied into the Studio folder as archive items
# (kind 'video', mode 'clip'), so they show in the archive and download like any other video.
#
#   POST /gw/clip/upload?name=<file name>  raw body (a video file, <= 4 GB) -> {upload, bytes}
#   POST /gw/clip/discard {upload}                                  drops an upload that was never clipped
#   POST /gw/clip         {url | upload, count, style, ratio} -> {task}   needs the chat model loaded (engine llm)
#                         url: a YouTube link, or a Dropbox / Google Drive / OneDrive share link or direct video
#                         link, which the desktop downloads itself (then it is handled like an upload)
#   POST /gw/clip/cancel  {task}                                    stops the job at its next check
# One clip job at a time. Logs: C:\AI\logs\clip-<task>.log; autoclip's own files: C:\AI\clip\home.
# Uploads land in C:\AI\clip\uploads\<id>\<name>. The job moves the file into autoclip's media store and deletes
# it (and its work files) when it ends; the gateway removes the upload folder too. Uploads never clipped are
# dropped after 6 hours, and all of them when the gateway starts.

$ClipDir = "$Root\clip"
$ClipPy = "$ClipDir\.venv\Scripts\python.exe"
$ClipRun = "$Root\tools\clip_run.py"
$ClipFf = "$Root\tools\ffmpeg\bin"
$ClipStyles = 'bold_pop', 'karaoke_fill', 'clean_lower', 'boxed'
$ClipUploads = "$ClipDir\uploads"
$ClipUploadMax = 4GB
$ClipVideoExt = '.mp4', '.mov', '.m4v', '.mkv', '.webm', '.avi'   # what autoclip accepts (audio files left out)

# Upload folders not in use by a running job, older than $hours (0 = all of them).
function Clip-PruneUploads($hours) {
    if (-not (Test-Path -LiteralPath $ClipUploads)) { return }
    $busy = @($Tasks.Values | Where-Object { $_.kind -eq 'clip' -and $_.status -eq 'running' -and $_.upload } | ForEach-Object { [string]$_.upload })
    foreach ($d in @(Get-ChildItem -LiteralPath $ClipUploads -Directory -ErrorAction SilentlyContinue)) {
        if ($d.FullName -in $busy) { continue }
        if ($hours -and $d.LastWriteTime -gt (Get-Date).AddHours(-$hours)) { continue }
        if (@(Get-ChildItem -LiteralPath $d.FullName -Filter '*.lumen-upload' -ErrorAction SilentlyContinue).Count -and $d.LastWriteTime -gt (Get-Date).AddHours(-1)) { continue }   # still streaming in
        try { Remove-Item -LiteralPath $d.FullName -Recurse -Force -ErrorAction Stop; Log "clip: removed upload $($d.Name)" } catch {}
    }
}
function Clip-UploadDir($id) {
    if ([string]$id -notmatch '^up[0-9a-f]{16}$') { return $null }
    $d = Join-Path $ClipUploads $id
    if (Test-Path -LiteralPath $d -PathType Container) { return $d }
    return $null
}
function Clip-DropUpload($t) {
    if (-not $t.upload) { return }
    try { if (Test-Path -LiteralPath $t.upload) { Remove-Item -LiteralPath $t.upload -Recurse -Force -ErrorAction Stop } } catch { Log "clip $($t.id): could not remove upload: $($_.Exception.Message)" }
    $t.upload = $null
}
# Streams the body into <dir>\<name>.lumen-upload, renames it when complete and answers {upload, bytes}.
$ClipUploadScript = {
    param($ctx, $full, $limit, $id)
    $res = $ctx.Response; $tmp = "$full.lumen-upload"; $code = 200; $msg = $null; $total = 0
    try {
        $fs = [IO.File]::Create($tmp)
        try {
            $in = $ctx.Request.InputStream; $buf = New-Object byte[] 1048576
            while (($n = $in.Read($buf, 0, $buf.Length)) -gt 0) {
                $total += $n
                if ($total -gt $limit) { $code = 413; throw 'Videos up to 4 GB.' }
                $fs.Write($buf, 0, $n)
            }
        } finally { $fs.Dispose() }
        if ($total -lt 1024 -or ($ctx.Request.ContentLength64 -gt 0 -and $total -ne $ctx.Request.ContentLength64)) { $code = 400; throw 'The upload was cut off. Choose the video again.' }
        [IO.File]::Move($tmp, $full)
    } catch {
        if ($code -eq 200) { $code = 500 }
        $msg = "$($_.Exception.Message)"
        try { [IO.Directory]::Delete([IO.Path]::GetDirectoryName($full), $true) } catch {}
    }
    try {
        $body = if ($msg) { '{"error":"' + ($msg -replace '\\', '\\' -replace '"', '\"' -replace '[\r\n]+', ' ') + '"}' } else { '{"ok":true,"upload":"' + $id + '","bytes":' + $total + '}' }
        $b = [Text.Encoding]::UTF8.GetBytes($body)
        $res.StatusCode = $code; $res.ContentType = 'application/json; charset=utf-8'; $res.ContentLength64 = $b.Length
        $res.OutputStream.Write($b, 0, $b.Length)
    } catch {} finally { try { $res.Close() } catch {} }
}
# A clip job left running by the last gateway (restart or crash) has no task to report to and holds the GPU and its
# folders: end it (with its yt-dlp / ffmpeg children) before the cleanup below.
$orphans = @(Get-CimInstance Win32_Process -Filter "Name='python.exe' OR Name='cmd.exe'" -ErrorAction SilentlyContinue | Where-Object { $_.CommandLine -like '*clip_run.py*' })
foreach ($p in $orphans) { & taskkill.exe /PID $p.ProcessId /T /F 2>$null | Out-Null; Log "clip: ended a job left over from before the restart ($($p.Name) pid $($p.ProcessId))" }
if ($orphans.Count) { Start-Sleep -Seconds 1 }   # let Windows release its files
Clip-PruneUploads 0   # nothing survives a gateway restart, so no upload is waiting on a job
# Leftovers of older jobs (from before jobs cleaned up after themselves, or a job killed by a restart): no job
# runs at gateway start, so autoclip's downloads, work and export folders and old status files can all go.
foreach ($sub in 'media', 'work', 'exports') {
    foreach ($d in @(Get-ChildItem -LiteralPath "$ClipDir\home\$sub" -Directory -ErrorAction SilentlyContinue)) {
        try { Remove-Item -LiteralPath $d.FullName -Recurse -Force -ErrorAction Stop; Log "clip: removed old $sub\$($d.Name)" } catch {}
    }
}
Get-ChildItem -LiteralPath "$ClipDir\home" -Filter 'status-*.json' -File -ErrorAction SilentlyContinue |
    Where-Object { $_.LastWriteTime -lt (Get-Date).AddDays(-7) } | Remove-Item -Force -ErrorAction SilentlyContinue

function Clip-Installed { return [bool]((Test-Path $ClipPy) -and (Test-Path $ClipRun) -and (Test-Path "$ClipDir\home\config.json")) }
function Clip-Running { foreach ($t in @($Tasks.Values)) { if ($t.kind -eq 'clip' -and $t.status -eq 'running') { return $t } }; return $null }

# $file: an uploaded video (its upload folder is $upload), or $null for a link in $url. A share link that is not
# YouTube also gets an empty $upload folder: clip_run.py downloads it there, then treats it as an upload.
function Start-Clip($url, $count, $style, $ratio, $file, $upload, [int]$lenMin = 0, [int]$lenMax = 0) {
    $share = (-not $file) -and $upload
    $title = if ($file) { [IO.Path]::GetFileNameWithoutExtension($file) } elseif ($share) { 'Video link' } else { $url }
    $t = New-Task 'clip' @{ url = $(if ($file) { '' } else { $url }); prompt = $title; count = $count; status_file = "$ClipDir\home\status-PENDING.json"; pct = 0.0; entries = @(); proc = $null; cancelAt = $null; upload = $upload }
    $t.status_file = "$ClipDir\home\status-$($t.id).json"
    $t.log = "$LogDir\clip-$($t.id).log"
    if ($file) { $t.stage = 'prepare'; $t.progress = 'Reading your video' } else { $t.stage = 'download'; $t.progress = 'Fetching the video' }
    $psi = New-Object Diagnostics.ProcessStartInfo
    $psi.FileName = "$env:SystemRoot\System32\cmd.exe"
    # The link travels in an environment variable, not on the command line: no quoting or cmd.exe expansion.
    $psi.Arguments = "/d /c `"`"$ClipPy`" -I -u -X utf8 `"$ClipRun`" --status `"$($t.status_file)`" --count $count --style $style --ratio $ratio$(if ($lenMax) { " --min $lenMin --max $lenMax" }) >`"$($t.log)`" 2>&1`""
    $psi.UseShellExecute = $false; $psi.CreateNoWindow = $true; $psi.WorkingDirectory = $ClipDir
    $psi.EnvironmentVariables['LUMEN_CLIP_SOURCE'] = $(if ($file) { $file } else { $url })
    if ($file) { $psi.EnvironmentVariables['LUMEN_CLIP_UPLOAD'] = '1' }   # clip_run.py moves it in and deletes it after
    if ($share) { $psi.EnvironmentVariables['LUMEN_CLIP_LINK_DIR'] = $upload }   # download here, then as an upload
    $psi.EnvironmentVariables['AUTOCLIP_HOME'] = "$ClipDir\home"
    $psi.EnvironmentVariables['HF_HOME'] = "$ClipDir\hf"
    $psi.EnvironmentVariables['HF_HUB_DISABLE_TELEMETRY'] = '1'
    $psi.EnvironmentVariables['HF_HUB_OFFLINE'] = '1'          # the Whisper model was fetched by setup-clip.ps1: no hub calls at run time
    $psi.EnvironmentVariables['AUTOCLIP_OPENAI_KEY'] = 'local'  # llama-server needs no key; skips the keyring (no logon session under the gateway task)
    $psi.EnvironmentVariables['PYTHONIOENCODING'] = 'utf-8'
    $psi.EnvironmentVariables['PATH'] = "$ClipFf;$ClipDir\.venv\Scripts;" + $psi.EnvironmentVariables['PATH']
    $t.proc = [Diagnostics.Process]::Start($psi)
    Log "clip $($t.id) started: $(if ($file) { "upload $(Split-Path -Leaf $file)" } else { $url }) ($count clips, $style, $ratio$(if ($lenMax) { ", $lenMin-$lenMax s" }))"
    return $t
}

function Clip-Probe($file) {
    try {
        $j = & "$ClipFf\ffprobe.exe" -v error -select_streams v:0 -show_entries stream=width,height:format=duration -of json $file 2>$null | Out-String
        $d = $Json.DeserializeObject($j)
        return @{ w = [int]$d['streams'][0]['width']; h = [int]$d['streams'][0]['height']; dur = [double]::Parse([string]$d['format']['duration'], [Globalization.CultureInfo]::InvariantCulture) }
    } catch { return @{ w = 1080; h = 1920; dur = 0 } }
}

# Copy the finished clips into the Studio folder and add them to the archive, best first.
function Clip-Save($t, $s) {
    $month = Get-Date -Format 'yyyy-MM'
    New-Item -ItemType Directory -Force -Path "$Out\$month", "$Thumbs\$month" | Out-Null
    $stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
    $entries = New-Object System.Collections.ArrayList
    $ms = [int](((Get-Date) - $t.started).TotalMilliseconds)
    $i = 0
    foreach ($c in @($s['clips'] | Sort-Object { [int]$_['rank'] })) {
        $i++
        $src = [string]$c['path']
        if (-not (Test-Path -LiteralPath $src)) { Log "clip $($t.id): missing export $src"; continue }
        $rel = "$month/$stamp-clip-$i.mp4"
        Copy-Item -LiteralPath $src -Destination "$Out\$($rel -replace '/', '\')" -Force
        $full = "$Out\$($rel -replace '/', '\')"
        $p = Clip-Probe $full
        $thumbRel = ".thumbs/$rel.jpg"; $thumbFull = "$Out\$($thumbRel -replace '/', '\')"
        $at = [Math]::Min(2.0, [Math]::Max(0, $p.dur / 3)).ToString('0.00', [Globalization.CultureInfo]::InvariantCulture)
        & "$ClipFf\ffmpeg.exe" -v error -y -ss $at -i $full -frames:v 1 -vf 'scale=640:-2' -q:v 4 $thumbFull 2>$null
        if (-not (Test-Path -LiteralPath $thumbFull)) { $thumbRel = $null }
        $title = ([string]$c['title']).Trim(); if (-not $title) { $title = "Clip $i" }
        $entry = [ordered]@{
            id = (NewId 'clip'); job = $t.id; kind = 'video'; mode = 'clip'; file = $rel; thumb = $thumbRel; mime = 'video/mp4'
            prompt = $title; hook = [string]$c['hook']; source = [string]$s['title']; url = [string]$t.url
            why = [string]$c['why']; said = [string]$c['said']   # for the page's "Instructions for AI" box
            rank = $i; score = [int]$c['score']; start = [double]$c['start']
            width = $p.w; height = $p.h; duration = [Math]::Round($p.dur, 2); fps = 30; ratio = [string]$s['ratio']
            model = 'autoclip'; format = 'mp4'; bytes = [long](Get-Item -LiteralPath $full).Length; ms = $ms; created = NowMs
        }
        [void]$entries.Add((Add-Entry $entry))
        try { Remove-Item -LiteralPath $src -Force -ErrorAction Stop } catch {}   # copied out: no second copy to pile up
    }
    if ($src) {   # the job's export folder (now empty, or holding only side files)
        $exp = Split-Path -Parent $src
        if ($exp -and (Split-Path -Parent $exp) -eq "$ClipDir\home\exports") { try { Remove-Item -LiteralPath $exp -Recurse -Force -ErrorAction Stop } catch {} }
    }
    return , $entries.ToArray()
}

# After a job that did not finish: anything it left in autoclip's media / work / exports folders (half-downloaded
# videos of a killed job, say). Only one clip job runs at a time, so whatever appeared since it started is its own.
function Clip-DropLeftovers($t) {
    if (-not $t.started -or ($t.proc -and -not $t.proc.HasExited)) { return }
    foreach ($sub in 'media', 'work', 'exports') {
        foreach ($d in @(Get-ChildItem -LiteralPath "$ClipDir\home\$sub" -Directory -ErrorAction SilentlyContinue | Where-Object { $_.CreationTime -ge $t.started.AddSeconds(-2) })) {
            try { Remove-Item -LiteralPath $d.FullName -Recurse -Force -ErrorAction Stop; Log "clip $($t.id): removed leftover $sub\$($d.Name)" } catch {}
        }
    }
}

function Tick-Clip($t) {
    if ((Get-Date) -lt $t.nextPoll) { return }
    $t.nextPoll = (Get-Date).AddMilliseconds(700)
    $s = $null
    if (Test-Path -LiteralPath $t.status_file) {
        try { $s = $Json.DeserializeObject([IO.File]::ReadAllText($t.status_file, $Utf8)) } catch {}   # mid-write: next tick
    }
    if ($s) {
        $t.stage = [string]$s['stage']; $t.progress = [string]$s['message']; $t.pct = [double]$s['progress']
        if ($s['title']) { $t.prompt = [string]$s['title'] }
    }
    if ($t.cancelAt) { $t.progress = 'Cancelling…' }   # not the last download line: the page shows the cancel took
    if ($s -and $s['status'] -eq 'done') {
        $entries = Clip-Save $t $s
        if (-not $entries.Count) { Fail-Task $t 'autoclip finished but no clip files were found.'; return }
        $t.entries = $entries
        $t.progress = "$($entries.Count) clips ready"
        Clip-DropUpload $t
        Done-Task $t $entries[0]
        return
    }
    if ($s -and $s['status'] -in 'failed', 'cancelled') {
        [void]$t.proc.WaitForExit(2000)   # it exits right after this last write
        Clip-DropUpload $t; Clip-DropLeftovers $t; Fail-Task $t ([string]$s['error']); return
    }
    # clip_run.py stops itself within a second or two of a cancel; this is the backstop if it hangs.
    if ($t.cancelAt -and ((Get-Date) - $t.cancelAt).TotalSeconds -gt 8 -and -not $t.proc.HasExited) {
        Log "clip $($t.id): did not stop on its own, ending it"
        & taskkill.exe /PID $t.proc.Id /T /F 2>$null | Out-Null
    }
    if ($t.proc.HasExited) {
        Start-Sleep -Milliseconds 300   # let the last status write land
        try { $s = $Json.DeserializeObject([IO.File]::ReadAllText($t.status_file, $Utf8)) } catch { $s = $null }
        if ($s -and $s['status'] -eq 'done') { return }   # picked up next tick
        Clip-DropUpload $t; Clip-DropLeftovers $t
        if ($t.cancelAt) { Fail-Task $t 'Cancelled.'; return }
        $tail = (Get-Content -LiteralPath $t.log -Tail 4 -ErrorAction SilentlyContinue) -join ' '
        $msg = if ($s -and $s['error']) { [string]$s['error'] } else { "The clip engine stopped unexpectedly. $tail" }
        Fail-Task $t $msg
    }
}

function Handle-Clip($ctx, $m, $path) {
    if ($m -eq 'POST' -and $path -eq '/gw/clip/upload') {
        $req = $ctx.Request
        if (-not (Clip-Installed)) { Send-Json $ctx 409 @{ error = 'The clip engine is not installed. Run C:\AI\tools\setup-clip.ps1 on the desktop.' }; return $true }
        $q = [Web.HttpUtility]::ParseQueryString($req.Url.Query)
        $name = (([string]$q['name'] -replace '\\', '/') -replace '^.*/', '') -replace '[<>:"|?*\x00-\x1f]', '' -replace '\s+', ' '
        $ext = [IO.Path]::GetExtension($name).ToLowerInvariant()
        if ($ext -notin $ClipVideoExt) { Send-Json $ctx 400 @{ error = 'Choose a video file (MP4, MOV, M4V, MKV, WebM or AVI).' }; return $true }
        $stem = ([IO.Path]::GetFileNameWithoutExtension($name)).Trim(' ', '.')
        if (-not $stem) { $stem = 'video' }
        if ($stem.Length -gt 80) { $stem = $stem.Substring(0, 80) }
        $len = $req.ContentLength64
        if ($len -gt $ClipUploadMax) { Send-Json $ctx 413 @{ error = 'Videos up to 4 GB. Trim it or export it smaller first.' }; return $true }
        if ($len -lt 0) { Send-Json $ctx 411 @{ error = 'The browser did not say how big the file is. Try again.' }; return $true }
        Clip-PruneUploads 6
        New-Item -ItemType Directory -Force -Path $ClipUploads | Out-Null
        $free = $null; try { $free = [long](New-Object IO.DriveInfo ([IO.Path]::GetPathRoot((Resolve-Path -LiteralPath $ClipUploads).ProviderPath))).AvailableFreeSpace } catch {}
        if ($free -ne $null -and $free -lt ($len * 3 + 5GB)) { Send-Json $ctx 507 @{ error = 'Not enough free space on the desktop for this video and its clips.' }; return $true }
        $id = 'up' + [Guid]::NewGuid().ToString('N').Substring(0, 16)
        $dir = Join-Path $ClipUploads $id
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
        Log "clip: upload $id started ($stem$ext, $([Math]::Round($len / 1MB)) MB)"
        Start-Work $ClipUploadScript @($ctx, (Join-Path $dir "$stem$ext"), [long]$ClipUploadMax, $id); return $true
    }
    if ($m -eq 'POST' -and $path -eq '/gw/clip/discard') {
        $data = Read-Json $ctx
        $d = Clip-UploadDir ([string]$data['upload'])
        $busy = @($Tasks.Values | Where-Object { $_.kind -eq 'clip' -and $_.status -eq 'running' -and $_.upload -eq $d }).Count
        if ($d -and -not $busy) { try { Remove-Item -LiteralPath $d -Recurse -Force -ErrorAction Stop } catch {} }
        Send-Json $ctx 200 @{ ok = $true }; return $true
    }
    if ($m -eq 'POST' -and $path -eq '/gw/clip') {
        $data = Read-Json $ctx
        if (-not (Clip-Installed)) { Send-Json $ctx 409 @{ error = 'The clip engine is not installed. Run C:\AI\tools\setup-clip.ps1 on the desktop.' }; return $true }
        $file = $null; $upDir = $null
        if ($data['upload']) {
            $upDir = Clip-UploadDir ([string]$data['upload'])
            if ($upDir) { $file = @(Get-ChildItem -LiteralPath $upDir -File -ErrorAction SilentlyContinue | Where-Object { $_.Extension -in $ClipVideoExt } | Select-Object -First 1 | ForEach-Object { $_.FullName })[0] }
            if (-not $file) { Send-Json $ctx 404 @{ error = 'That upload is gone (uploads are kept for 6 hours). Choose the video again.' }; return $true }
        }
        $url = ([string]$data['url']).Trim()
        $share = $false
        if (-not $file -and ($url.Length -gt 400 -or $url -notmatch '^https://(www\.|m\.|music\.)?(youtube\.com/(watch\?|shorts/|live/)|youtu\.be/)[\w\-?=&%.#/]+$')) {
            # Any other https link: Dropbox / Google Drive / OneDrive share links or a direct video link. The desktop
            # downloads it (clip_run.py checks it points at the public internet, not this network).
            if ($url.Length -gt 2000 -or $url -notmatch '^https://[A-Za-z0-9.\-]+\.[A-Za-z]{2,}(:\d+)?(/\S*)?$' -or $url -match '(?i)^https://[^/]*(youtube\.com|youtu\.be)([:/]|$)') {
                Send-Json $ctx 400 @{ error = 'Paste a video link: YouTube, Dropbox, Google Drive, OneDrive, or a direct link to a video file.' }; return $true
            }
            $share = $true
        }
        if (Clip-Running) { Send-Json $ctx 409 @{ error = 'A clip job is already running. Wait for it to finish, or cancel it.' }; return $true }
        if (-not (Engine-Ready 'llm')) { Send-Json $ctx 409 @{ error = 'needs-llm' }; return $true }
        if ($share) {
            Clip-PruneUploads 6
            $upDir = Join-Path $ClipUploads ('up' + [Guid]::NewGuid().ToString('N').Substring(0, 16))
            New-Item -ItemType Directory -Force -Path $upDir | Out-Null
        }
        $count = [Math]::Max(1, [Math]::Min(8, [int]$(if ($data['count']) { $data['count'] } else { 3 })))
        $style = [string]$data['style']; if ($style -notin $ClipStyles) { $style = 'bold_pop' }
        $ratio = [string]$data['ratio']; if ($ratio -notin '9:16', '1:1', '16:9') { $ratio = '9:16' }
        # Suggested clip length (optional): seconds the Chat model must pick within. Neither = autoclip's config (20-75 s).
        $lenMin = 0; $lenMax = 0
        if ($data['min'] -and $data['max']) {
            $lenMin = [Math]::Max(5, [Math]::Min(150, [int]$data['min']))
            $lenMax = [Math]::Max($lenMin + 5, [Math]::Min(180, [int]$data['max']))
        }
        $t = Start-Clip $url $count $style $ratio $file $upDir $lenMin $lenMax
        Send-Json $ctx 202 @{ task = $t.id }; return $true
    }
    if ($m -eq 'POST' -and $path -eq '/gw/clip/cancel') {
        $data = Read-Json $ctx
        $t = $Tasks[[string]$data['task']]
        if (-not $t -or $t.kind -ne 'clip') { Send-Json $ctx 404 @{ error = 'unknown task' }; return $true }
        if ($t.status -eq 'running' -and -not $t.cancelAt) {
            [IO.File]::WriteAllText("$($t.status_file).cancel", 'cancel'); $t.cancelAt = Get-Date; $t.progress = 'Cancelling…'
            Log "clip $($t.id): cancel requested"
        }
        Send-Json $ctx 200 @{ ok = $true }; return $true
    }
    return $false
}
