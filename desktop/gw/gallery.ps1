# Archive (gallery.jsonl): load, add, save finished sd jobs, poll pending jobs.
# Dot-sourced by gateway.ps1 at this point (shares its variables and functions). Map: AGENTS.md "Code map".

# ---------------- gallery ----------------
# With the front door's store in use ($DataNew, gw\door.ps1) this gateway still makes the pictures, videos and songs, but it no
# longer writes the list: each new entry is a line in $Fresh, which the front door reads, and gallery.jsonl is the front door's.
$Gallery = New-Object System.Collections.Generic.List[object]
$Fresh = "$Out\gallery-new.jsonl"
$GalleryAt = @{ stamp = ''; fresh = @() }
function Gallery-Stamp { $f = Get-Item -LiteralPath $Index -ErrorAction SilentlyContinue; if ($f) { return "$($f.LastWriteTimeUtc.Ticks)-$($f.Length)" }; return '' }
function Read-Gallery {
    $GalleryAt.stamp = Gallery-Stamp; $Gallery.Clear(); $new = New-Object System.Collections.Generic.List[string]
    $have = New-Object 'System.Collections.Generic.HashSet[string]'
    foreach ($f in $Index, $Fresh) {
        if (-not (Test-Path -LiteralPath $f)) { continue }
        # What is in $Fresh may be in the list by now, or deleted since.
        if ($f -eq $Fresh -and (Test-Path -LiteralPath $DeletedIndex)) { foreach ($line in [IO.File]::ReadAllLines($DeletedIndex, $Utf8)) { try { [void]$have.Add([string]$Json.DeserializeObject($line)['entry']['id']) } catch {} } }
        foreach ($line in [IO.File]::ReadAllLines($f, $Utf8)) {
            if (-not $line.Trim()) { continue }
            try { $e = $Json.DeserializeObject($line) } catch { continue }
            $first = $have.Add([string]$e['id']); if ($first -or $f -eq $Index) { $Gallery.Add($e); if ($f -eq $Fresh) { $new.Add($line) } }
        }
    }
    $GalleryAt.fresh = $new.ToArray()
}
# One more line. A line that a power cut left half written would swallow it, so it starts on a new one.
function Append-Line($f, $line) {
    $cut = $false; if (Test-Path -LiteralPath $f) { $s = [IO.File]::Open($f, 'Open', 'Read', 'ReadWrite'); try { if ($s.Length) { [void]$s.Seek(-1, 'End'); $cut = $s.ReadByte() -ne 10 } } finally { $s.Dispose() } }
    [IO.File]::AppendAllText($f, $(if ($cut) { "`r`n" }) + $line + "`r`n", $Utf8)
}
Read-Gallery
if (-not $DataNew -and (Test-Path -LiteralPath $Fresh)) { foreach ($l in $GalleryAt.fresh) { Append-Line $Index $l }; Remove-Item -LiteralPath $Fresh -Force }   # this gateway is in charge again
# The front door changed the list (a delete, an Undo): read it again. Cheap when nothing changed.
function Sync-Gallery { if ($DataNew -and (Gallery-Stamp) -ne $GalleryAt.stamp) { try { Read-Gallery } catch { $GalleryAt.stamp = '' } } }   # just being written: next time
$Pending = @{}   # sd-server job id -> @{ submitted; request; meta; kind; preview }
$Saved = New-Object 'System.Collections.Generic.HashSet[string]'
foreach ($g in $Gallery) { if ($g['job']) { [void]$Saved.Add([string]$g['job']) } }
$Tasks = @{}     # gateway task id -> hashtable (see New-Task)

function Rewrite-Index {
    $lines = foreach ($g in $Gallery) { $Json.Serialize($g) }
    [IO.File]::WriteAllLines("$Index.tmp", [string[]]@($lines), $Utf8)
    Move-Item -Force "$Index.tmp" $Index
}
function Add-Entry($entry) {
    $Gallery.Add($entry)
    Append-Line $(if ($DataNew) { $Fresh } else { $Index }) $Json.Serialize($entry)
    return $entry
}
function Find-Entry($id) { Sync-Gallery; foreach ($g in $Gallery) { if ([string]$g['id'] -eq [string]$id) { return $g } }; return $null }

# Writes bytes into outputs/<yyyy-MM>/<stamp>-<tag>.<ext>; returns the relative path. The date is the usual one, whatever calendar
# Windows shows (Thai Windows says 2569), and two that finish in the same second get a name each.
function Save-Bytes([byte[]]$bytes, $tag, $ext) {
    $ci = [Globalization.CultureInfo]::InvariantCulture; $now = Get-Date; $month = $now.ToString('yyyy-MM', $ci)
    New-Item -ItemType Directory -Force -Path "$Out\$month", "$Thumbs\$month" | Out-Null
    $stem = "$($now.ToString('yyyyMMdd-HHmmss', $ci))-$($tag -replace '[^A-Za-z0-9_-]', '')"; $name = "$stem.$ext"
    for ($i = 2; Test-Path -LiteralPath "$Out\$month\$name"; $i++) { $name = "$stem-$i.$ext" }
    [IO.File]::WriteAllBytes("$Out\$month\$name", $bytes)
    return "$month/$name"
}

# JPEG thumbnail (long edge 640) from image bytes; returns the relative path or $null.
function Make-Thumb([byte[]]$bytes, $rel) {
    try {
        $ms = New-Object IO.MemoryStream(, $bytes)
        $img = [Drawing.Image]::FromStream($ms)
        try {
            $scale = [Math]::Min(1.0, 640.0 / [Math]::Max($img.Width, $img.Height))
            $w = [int][Math]::Max(1, $img.Width * $scale); $h = [int][Math]::Max(1, $img.Height * $scale)
            $bmp = New-Object Drawing.Bitmap($w, $h)
            $gfx = [Drawing.Graphics]::FromImage($bmp)
            $gfx.InterpolationMode = 'HighQualityBicubic'; $gfx.SmoothingMode = 'HighQuality'; $gfx.PixelOffsetMode = 'HighQuality'
            $gfx.DrawImage($img, 0, 0, $w, $h)
            $enc = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq 'image/jpeg' }
            $p = New-Object Drawing.Imaging.EncoderParameters(1)
            $p.Param[0] = New-Object Drawing.Imaging.EncoderParameter([Drawing.Imaging.Encoder]::Quality, [long]84)
            $thumbRel = ".thumbs/$rel.jpg"
            New-Item -ItemType Directory -Force -Path (Split-Path "$Out\$($thumbRel -replace '/', '\')") | Out-Null
            $bmp.Save("$Out\$($thumbRel -replace '/', '\')", $enc, $p)
            $gfx.Dispose(); $bmp.Dispose()
            return $thumbRel
        } finally { $img.Dispose(); $ms.Dispose() }
    } catch { Log "thumb failed: $_"; return $null }
}

function Meta-Value($meta, $key, $fallback) {
    if ($meta -and $meta[$key]) { return $meta[$key] }
    return $fallback
}

# Save the result of a finished sd-server job (img_gen or vid_gen), once.
function Save-Job($job) {
    $id = [string]$job['id']
    $p = if ($Pending.ContainsKey($id)) { $Pending[$id] } else { @{ request = @{}; meta = @{} } }
    $Pending.Remove($id)
    if ($Saved.Contains($id)) { return }
    [void]$Saved.Add($id)
    $result = $job['result']
    if (-not $result) { return }
    $req = $p['request']; $meta = $p['meta']
    $dur = 0; try { $dur = [long]$job['completed'] - [long]$job['started'] } catch {}
    $short = ($id -replace '^job_', '') -replace '[^A-Za-z0-9_]', ''
    $sp = $req['sample_params']; if (-not $sp) { $sp = @{} }

    if ([string]$job['kind'] -eq 'vid_gen') {
        try {
            $fmt = [string]$result['output_format']; if (-not $fmt) { $fmt = 'webm' }
            $bytes = [Convert]::FromBase64String([string]$result['b64_json'])
            $rel = Save-Bytes $bytes $short $fmt
            $poster = $null
            if ($p['preview']) { $poster = Make-Thumb ([Convert]::FromBase64String($p['preview'])) $rel }
            $fps = [double]$result['fps']; $frames = [int]$result['frame_count']
            $entry = [ordered]@{
                id = "$id-0"; job = $id; kind = 'video'; file = $rel; thumb = $poster
                mime = [string]$result['mime_type']; prompt = [string]$req['prompt']
                width = [int]$req['width']; height = [int]$req['height']; seed = [string]$req['seed']
                steps = [int]$sp['sample_steps']; fps = $fps; frames = $frames
                duration = $(if ($fps -gt 0) { [Math]::Round($frames / $fps, 2) } else { 0 })
                model = (Meta-Value $meta 'model' 'Wan 2.2 5B'); parent = (Meta-Value $meta 'parent' $null)
                format = $fmt; bytes = $bytes.Length; ms = $dur; created = NowMs
            }
            [void](Add-Entry $entry)
        } catch { Log "video save failed for ${id}: $_" }
        Energy-Close "job:$id" 'done' @("$id-0")
        [void](Notify 'studio' 'Video finished' ([string]$req['prompt']) 'archive')
        Log "saved video $id"; return
    }

    if (-not $result['images']) { return }
    $fmt = [string]$result['output_format']; if (-not $fmt) { $fmt = 'png' }
    $ext = @{ png = 'png'; jpeg = 'jpg'; webp = 'webp' }[$fmt]; if (-not $ext) { $ext = 'png' }
    foreach ($im in $result['images']) {
        try {
            $idx = [int]$im['index']
            $bytes = [Convert]::FromBase64String([string]$im['b64_json'])
            $rel = Save-Bytes $bytes "$short-$idx" $ext
            $thumb = if ($ext -ne 'webp') { Make-Thumb $bytes $rel } else { $null }
            $info = $im['generation_info']; if (-not $info) { $info = @{} }
            $isp = $info['sample_params']; if (-not $isp) { $isp = @{} }
            $entry = [ordered]@{
                id = "$id-$idx"; job = $id; kind = 'image'; file = $rel; thumb = $(if ($thumb) { $thumb } else { $rel })
                prompt = $(if ($info['prompt']) { [string]$info['prompt'] } else { [string]$req['prompt'] })
                width = $(if ($info['width']) { [int]$info['width'] } else { [int]$req['width'] })
                height = $(if ($info['height']) { [int]$info['height'] } else { [int]$req['height'] })
                seed = [string]$info['seed']
                steps = $(if ($isp['sample_steps']) { [int]$isp['sample_steps'] } else { [int]$sp['sample_steps'] })
                sampler = [string]$isp['sample_method']
                model = (Meta-Value $meta 'model' $(if ($info['models']) { [string]$info['models']['diffusion_model'] } else { '' }))
                mode = (Meta-Value $meta 'mode' 'create'); parent = (Meta-Value $meta 'parent' $null)
                format = $fmt; bytes = $bytes.Length; ms = $dur; created = NowMs
            }
            [void](Add-Entry $entry)
        } catch { Log "save failed for ${id}: $_" }
    }
    $made = New-Object System.Collections.Generic.List[string]
    foreach ($im in $result['images']) { $eid = "$id-$([int]$im['index'])"; if (Find-Entry $eid) { $made.Add($eid) } }
    Energy-Close "job:$id" 'done' $made.ToArray()
    # The Code agent's own job (gw\agentjob.ps1): no ping here, Code pings once the agent has carried on.
    if (-not ($meta -and $meta['agent'])) { [void](Notify 'studio' $(if ($made.Count -gt 1) { "$($made.Count) images finished" } else { 'Image finished' }) ([string]$req['prompt']) 'archive') }
    Log "saved $id ($($result['images'].Count) image(s))"
}

# Check jobs submitted through us, so results are saved even if the page was closed mid-run.
# Each check is a .NET task picked up on a later pass, so a busy image engine never holds up the main loop.
$PendingPolls = @{}
function Poll-Pending {
    foreach ($id in @($PendingPolls.Keys)) { if (-not $Pending.ContainsKey($id)) { $PendingPolls.Remove($id) } }
    foreach ($id in @($Pending.Keys)) {
        $t = $PendingPolls[$id]
        if (-not $t) { try { $PendingPolls[$id] = $Quick.GetAsync("$Sd/sdcpp/v1/jobs/$id") } catch {}; continue }
        if (-not $t.IsCompleted) { continue }
        $PendingPolls.Remove($id)
        try {
            if ($t.Status -ne 'RanToCompletion' -or -not $t.Result) { throw 'the image engine did not answer' }
            $r = $t.Result
            if ([int]$r.StatusCode -eq 404) { $Pending.Remove($id); continue }
            $job = $Json.DeserializeObject($r.Content.ReadAsStringAsync().Result)
            Note-Preview $id $job
            $Pending[$id]['status'] = [string]$job['status']; $Pending[$id]['seen'] = NowMs
            switch ([string]$job['status']) {
                'completed' { Save-Job $job }
                { $_ -in 'failed', 'cancelled' } {
                    $pm = $Pending[$id]['meta']; $Pending.Remove($id); Energy-Close "job:$id" ([string]$job['status']) $null
                    if ([string]$job['status'] -eq 'failed' -and -not ($pm -and $pm['agent'])) { [void](Notify 'studio' 'A Studio job failed' ([string]$job['error']) 'studio') }
                }
            }
        } catch {
            if ((NowMs) - $Pending[$id]['submitted'] -gt 3600000) { $Pending.Remove($id); Energy-Close "job:$id" 'lost' $null }
        }
    }
}
# Keep the latest preview frame of a video job: it becomes the archive poster.
function Note-Preview($id, $job) {
    if ($Pending.ContainsKey($id) -and $job['preview'] -and $job['preview']['b64_json']) {
        $Pending[$id]['preview'] = [string]$job['preview']['b64_json']
    }
}
