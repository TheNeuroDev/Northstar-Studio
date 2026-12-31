# Model picks for Studio's features, searched live (web\picker.js: setup's "Your Studio" step and Manage).
# Rules per model family are in gw\picker-families.json: which feature it serves (image, video), which stable-diffusion.cpp
# recipe it is, where to search for its main file, and the other files the recipe needs. Hugging Face first; if it can't
# be reached, ModelScope (the same repo names, exact repos only); if neither answers, the page shows the families' names
# and Try again. Nothing is bundled.
# Dot-sourced by gateway.ps1 after gw\models.ps1.
#   GET  /gw/picker?feature=image|edit|upscale|video[&refresh=1][&family=<id>&repo=owner/name]   (any feature the rules file has)
#        -> {source, vram_gb, free, skipped, families:[{id, label, about, ok, why}], picks:[{id, family, label, repo, file,
#            quant, bytes, need_gb, fit, license, nc, gated, downloads, updated, new, uploader, link}], error?}
#        repo + family: check one repo you pasted against that family's rules (Use my own).
#   POST /gw/picker/install {id}   -> 202 {group, tasks}   downloads the pick and its parts (each SHA-256 checked), then
#                                     writes config\models.json so Studio can use it: image and edit add a profile (an edit
#                                     profile has feature "edit" and becomes ui.editProfile); upscale sets ui.upscaler; a
#                                     video pick becomes the profile named video, with what the Video tab sends it
#   POST /gw/picker/skip {feature, skip}   remembers that you skipped a feature in setup (northstar.json "skipped")
# Only the search words go to Hugging Face or ModelScope; the GPU and disk are checked on this PC. Results are kept 24 h.

$PickerRules = "$Root\gw\picker-families.json"
# Each feature's last search (results: feature -> @{at; out}) and every pick still offered (picks: id -> pick, with its at),
# so setup can show several features' pickers at once.
$PickerCache = [hashtable]::Synchronized(@{ results = [hashtable]::Synchronized(@{}); picks = [hashtable]::Synchronized(@{}) })
$PickerPending = @{}   # group -> @{ feature, key, label, recipe, models, steps, extra, upscaler, count }

# The choosing, given a way to read Hugging Face or ModelScope ($get: kind 'info' | 'tree' | 'search', arg). Pure:
# tests\picker_test.ps1 runs it on canned answers.
$PickerCore = {
    param($rules, $feature, $vramGb, $freeBytes, $get, $only, $now)
    $gb = 1073741824.0
    $fams = New-Object System.Collections.ArrayList; $picks = New-Object System.Collections.ArrayList
    $repoCache = @{}
    $readRepo = {
        param($r)
        if ($repoCache.ContainsKey($r)) { return $repoCache[$r] }
        $info = & $get 'info' $r
        $tree = & $get 'tree' $r ([string]$info['sha'])
        $files = @(foreach ($f in @($tree)) {
            if ([string]$f['type'] -ne 'file') { continue }
            $l = $f['lfs']; $size = if ($l) { [long]$l['size'] } else { [long]$f['size'] }
            @{ path = [string]$f['path']; bytes = $size; sha = $(if ($l -and "$($l['oid'])" -notmatch '\*') { [string]$l['oid'] } else { '' }) }   # a gated repo shows its SHA-256 as ****
        })
        $repoCache[$r] = @{ info = $info; files = $files }
        return $repoCache[$r]
    }
    # The license a repo states. Hugging Face: license: other + its name. '' = none stated.
    $licOf = {
        param($i)
        $l = [string]$(if ($i['cardData'] -and $i['cardData']['license']) { $i['cardData']['license'] } else { (@($i['tags']) | Where-Object { "$_" -like 'license:*' } | Select-Object -First 1) -replace '^license:', '' })
        if ($l -eq 'other' -and $i['cardData'] -and $i['cardData']['license_name']) { $l = [string]$i['cardData']['license_name'] }
        $l
    }
    $origLic = @{}   # original model -> its license, '' when it can't be read or names none
    $licOfOrig = { param($r) if (-not $r) { return '' }; if (-not $origLic.ContainsKey($r)) { $origLic[$r] = ''; try { $l = & $licOf (& $get 'info' $r); if ($l -ne 'other') { $origLic[$r] = $l } } catch {} }; $origLic[$r] }
    $isNc = { param($l) [bool]($l -match '(?i)\bnc\b|non-?commercial|flux-1-dev|research') }
    # Files that sit beside a model but aren't one: add-ons (LoRA, ControlNet) and text encoders, by file or repo name. Qwen is one, Qwen-Image isn't.
    $notMain = '(?i)(?<![a-z])lora(?![a-z])|control-?net|text[-_ ]?encoder|qwen(?![-_ ]*image)|t5xxl|(^|/)(vae|ae)\b'
    $quantOf = { param($p) if ($p -match '(?i)(I?Q\d(_[0-9KMSLXO]+)*|BF16|F16|F32|FP16|FP8[_A-Z0-9]*)(?=\.\w+$)') { $Matches[1].ToUpperInvariant() } else { '' } }
    foreach ($fam in @($rules['families'])) {
        if ([string]$fam['feature'] -ne $feature) { continue }
        if ($only -and $only['family'] -and [string]$fam['id'] -ne $only['family']) { continue }
        $famOut = [ordered]@{ id = [string]$fam['id']; label = [string]$fam['label']; about = [string]$fam['about']; doc = [string]$fam['doc']; ok = $true; why = '' }
        [void]$fams.Add($famOut)
        # The other files the recipe needs, from the first repo that has them; sorted biggest first.
        $parts = New-Object System.Collections.ArrayList
        foreach ($p in @($fam['parts'])) {
            $found = $null
            foreach ($r in @($p['repos'])) {
                try { $rr = & $readRepo ([string]$r) } catch { continue }
                $m = @($rr.files | Where-Object { $_.path -match [string]$p['files'] } | Sort-Object { $_.bytes } -Descending)
                if ($m.Count) { $found = @{ slot = [string]$p['slot']; folder = [string]$p['folder']; repo = [string]$r; rev = [string]$rr.info['sha']; files = $m; gated = [bool]($rr.info['gated'] -and "$($rr.info['gated'])" -ne 'False') }; break }
            }
            if (-not $found) { $famOut.ok = $false; $famOut.why = "Couldn't find its $([string]$p['slot']) file."; break }
            [void]$parts.Add($found)
        }
        if (-not $famOut.ok) { continue }
        # The main file: exact repos as written, filter tags searched (most downloaded, then trending).
        $repos = New-Object System.Collections.Generic.List[string]
        $exact = @{}
        $searches = if ($only -and $only['repo']) { @() } else { @($fam['main']['search']) }   # Use my own: just that repo
        foreach ($s in $searches) {
            $s = [string]$s
            if ($s -notmatch ':') { if (-not $repos.Contains($s)) { $repos.Add($s) }; $exact[$s] = $true; continue }
            foreach ($sort in 'downloads', 'trendingScore') {
                try { $hits = @(& $get 'search' $s $sort) } catch { $hits = @() }
                foreach ($h in $hits) {
                    $id = [string]$h['id']
                    if (-not $id -or $repos.Contains($id)) { continue }
                    if ([long]$h['downloads'] -lt 100 -and -not ($only -and $only['repo'] -eq $id)) { continue }   # little-used uploads only when you name them
                    $repos.Add($id)
                }
            }
        }
        if ($only -and $only['repo']) { $repos = New-Object System.Collections.Generic.List[string]; $repos.Add([string]$only['repo']); $exact[[string]$only['repo']] = $true }
        # What this family's files are repacks of, for a repack that doesn't say it itself.
        $famOrig = [string](@($fam['main']['search']) -match '^base_model:quantized:' | Select-Object -First 1) -replace '^base_model:quantized:', ''
        # Files their makers release on GitHub, written down in the rules (size, SHA-256, license, and gb where one needs
        # less working memory than its family): nothing to search. They come first, and a copy of the same file elsewhere (same SHA-256) is left out.
        $relSha = @{}; $at = 0
        if (-not ($only -and $only['repo'])) {
            foreach ($x in @($fam['main']['releases'] | Where-Object { $_ })) {
                $relSha[[string]$x['sha256']] = $true; $key = "github:$($x['repo'])/$($x['file'])"
                $repoCache[$key] = @{ info = @{ cardData = @{ license = [string]$x['license'] } }; repo = [string]$x['repo']
                    files = @(@{ path = [string]$x['file']; bytes = [long]$x['bytes']; sha = [string]$x['sha256']; rev = [string]$x['tag']; about = [string]$x['about']; gb = $x['gb'] }) }
                $repos.Insert($at, $key); $at++
            }
        }
        $n = 0
        foreach ($r in $repos) {
            if (++$n -gt 8) { break }
            try { $rr = & $readRepo $r } catch { continue }
            $info = $rr.info
            $mains = @($rr.files | Where-Object { $_.path -match [string]$fam['main']['files'] -and -not ($fam['main']['not'] -and $_.path -match [string]$fam['main']['not']) -and $_.path -notmatch '-\d{5}-of-\d{5}' -and "$r/$($_.path)" -notmatch $notMain -and ($_.rev -or -not $_.sha -or -not $relSha[$_.sha]) })
            # A repack can't change the license of what is in it: the original's counts where it is known, and a repack that
            # states none has it too. Anything built on a non-commercial model is non-commercial, whatever its page says.
            $lic = & $licOf $info
            $from = [string](@($info['tags']) -like 'base_model:quantized:*' | Select-Object -First 1) -replace '^base_model:quantized:', ''
            $orig = & $licOfOrig $(if ($from) { $from } else { $famOrig })
            if ($orig -and ($from -or -not $lic)) { $lic = $orig }
            $created = [DateTime]::MinValue; [void][DateTime]::TryParse([string]$info['createdAt'], [ref]$created)
            $gh = [bool]$rr.repo; if ($gh) { $r = $rr.repo }
            foreach ($f in $mains) {
                # Wan 2.2 A14B: its second expert, the same file name with the words in swap changed. The two take turns
                # on the GPU (sd-server runs with --offload-to-cpu), so only the bigger counts toward GPU memory.
                $chosen = @(); $total = [long]$f.bytes; $onGpu = [long]$f.bytes
                $pr = $fam['main']['pair']
                if ($pr) {
                    $twin = $null
                    foreach ($sw in @($pr['swap'])) {
                        $tp = $f.path -creplace [regex]::Escape([string]$sw[0]), [string]$sw[1]
                        if ($tp -ne $f.path) { $twin = @($rr.files | Where-Object { $_.path -ceq $tp })[0]; if ($twin) { break } }
                    }
                    if (-not $twin) { continue }
                    $chosen += @{ slot = [string]$pr['slot']; folder = [string]$fam['main']['folder']; repo = $r; rev = [string]$info['sha']; path = $twin.path; bytes = $twin.bytes; sha = $twin.sha }
                    $total += $twin.bytes; $onGpu = [Math]::Max($onGpu, [long]$twin.bytes)
                }
                # Each part: the biggest file that still leaves the whole thing on the GPU, else the smallest.
                foreach ($pt in $parts) {
                    $pick = $pt.files[-1]
                    foreach ($pf in $pt.files) { if ($vramGb -le 0 -or ($onGpu + $pf.bytes) / $gb + [double]$fam['gb'] -le $vramGb * 0.95) { $pick = $pf; break } }
                    $chosen += @{ slot = $pt.slot; folder = $pt.folder; repo = $pt.repo; rev = $pt.rev; path = $pick.path; bytes = $pick.bytes; sha = $pick.sha }
                    $total += $pick.bytes; $onGpu += $pick.bytes
                }
                $need = [Math]::Round($onGpu / $gb + [double]$(if ($f.gb) { $f.gb } else { $fam['gb'] }), 1)
                $fit = if ($vramGb -le 0) { 'unknown' } elseif ($need -le $vramGb * 0.95) { 'fits' } elseif ($need -le $vramGb * 1.25) { 'tight' } else { 'big' }
                $id = "$($fam['id'])|$r|$($f.path)"
                $label = if ($fam['label_file']) { [IO.Path]::GetFileNameWithoutExtension(($f.path -replace '^.*/', '')) } else { [string]$fam['label'] }   # upscalers: one file each, no quant
                [void]$picks.Add([ordered]@{ id = $id; feature = $feature; family = [string]$fam['id']; label = $label; recipe = [string]$fam['recipe']; video = $fam['video']
                    repo = $r; rev = $(if ($gh) { $f.rev } else { [string]$info['sha'] }); file = $f.path; sha = $f.sha; slot = [string]$fam['main']['slot']; folder = [string]$fam['main']['folder']
                    quant = (& $quantOf $f.path); bytes = [long]$total; need_gb = $need; fit = $fit; disk_ok = [bool]($freeBytes -le 0 -or $total + 5GB -le $freeBytes)
                    license = $lic; nc = [bool]((& $isNc $lic) -or (& $isNc $orig)); gated = [bool](($info['gated'] -and "$($info['gated'])" -ne 'False') -or @($parts | Where-Object { $_.gated }).Count)
                    downloads = [long]$info['downloads']; updated = [string]$info['lastModified']; new = [bool]($created -gt $now.AddDays(-30))
                    uploader = ($r -split '/')[0]; official = [bool]($gh -or $exact[$r]); parts = $chosen; steps = @($fam['steps']); cfg = $fam['cfg'] })
                if ($gh) { $picks[$picks.Count - 1]['source'] = 'github'; $picks[$picks.Count - 1]['about'] = $f.about }
            }
        }
        if (-not @($picks | Where-Object { $_.family -eq $famOut.id }).Count) { $famOut.ok = $false; $famOut.why = 'No file found that this engine can load.' }
    }
    return @{ families = $fams.ToArray(); picks = $picks.ToArray() }
}

$PickerScript = {
    param($ctx, $coreText, $rulesTxt, $feature, $smi, $freeBytes, $token, $cache, $only)
    Add-Type -AssemblyName System.Web.Extensions, System.Net.Http
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $ser = New-Object System.Web.Script.Serialization.JavaScriptSerializer; $ser.MaxJsonLength = [int]::MaxValue
    $code = 200; $out = $null
    try {
        $rules = $ser.DeserializeObject($rulesTxt)
        $vram = 0
        try { if ($smi) { $l = @(& $smi '--query-gpu=memory.total' '--format=csv,noheader,nounits' 2>$null)[0]; if ($l -match '^\s*(\d+)\s*$') { $vram = [Math]::Round([int]$Matches[1] / 1024.0, 1) } } } catch {}
        $c = New-Object System.Net.Http.HttpClient; $c.Timeout = [TimeSpan]::FromSeconds(30)
        $c.DefaultRequestHeaders.UserAgent.ParseAdd('Northstar-Studio/1.0')
        $fetch = {
            param($url, $auth)
            $m = New-Object System.Net.Http.HttpRequestMessage 'GET', $url
            if ($auth) { $m.Headers.Authorization = New-Object System.Net.Http.Headers.AuthenticationHeaderValue 'Bearer', $auth }
            $r = $c.SendAsync($m).Result
            if ([int]$r.StatusCode -eq 404) { throw "not found: $url" }
            if (-not $r.IsSuccessStatusCode) { $e = New-Object Exception "HTTP $([int]$r.StatusCode) from $(([Uri]$url).Host)"; $e.Data['down'] = $true; throw $e }
            return $ser.DeserializeObject($r.Content.ReadAsStringAsync().Result)
        }
        $esc = { param($r) ($r -split '/' | ForEach-Object { [Uri]::EscapeDataString($_) }) -join '/' }
        $hf = {
            param($kind, $arg, $x)
            switch ($kind) {
                'info' { & $fetch "https://huggingface.co/api/models/$(& $esc $arg)" $token }
                'tree' { & $fetch "https://huggingface.co/api/models/$(& $esc $arg)/tree/$(if ($x) { $x } else { 'main' })?recursive=true" $token }
                'search' { & $fetch "https://huggingface.co/api/models?filter=$([Uri]::EscapeDataString($arg))&sort=$x&direction=-1&limit=6" $token }
            }
        }
        # ModelScope: the same repo names, exact repos only (its search wants an account). Unverified against the live
        # service from here; its documented file list carries each file's SHA-256.
        $ms = {
            param($kind, $arg, $x)
            switch ($kind) {
                'info' { $d = (& $fetch "https://modelscope.cn/api/v1/models/$(& $esc $arg)" $null)['Data']; @{ sha = 'master'; cardData = @{ license = [string]$d['License'] }; downloads = [long]$d['Downloads']; lastModified = [string]$d['LastUpdatedTime']; createdAt = [string]$d['CreatedTime']; tags = @(); gated = $false } }
                'tree' { @(foreach ($f in @((& $fetch "https://modelscope.cn/api/v1/models/$(& $esc $arg)/repo/files?Revision=master&Recursive=true" $null)['Data']['Files'])) {
                            @{ type = $(if ([string]$f['Type'] -eq 'tree') { 'directory' } else { 'file' }); path = [string]$f['Path']; size = [long]$f['Size']; lfs = @{ oid = [string]$f['Sha256']; size = [long]$f['Size'] } } }) }
                'search' { @() }
            }
        }
        $core = [scriptblock]::Create($coreText)
        $source = 'huggingface'; $res = $null
        try {
            [void](& $hf 'info' 'stabilityai/stable-diffusion-xl-base-1.0')   # can Hugging Face be reached at all?
            $res = & $core $rules $feature $vram $freeBytes $hf $only (Get-Date)
        } catch {
            $source = 'modelscope'
            try { [void](& $ms 'info' 'stabilityai/stable-diffusion-xl-base-1.0'); $res = & $core $rules $feature $vram $freeBytes $ms $only (Get-Date) } catch { $source = 'none' }
        }
        if ($source -eq 'none') {
            $out = [ordered]@{ source = 'none'; vram_gb = $vram; free = $freeBytes; picks = @()
                families = @(foreach ($f in @($rules['families'])) { if ([string]$f['feature'] -eq $feature) { [ordered]@{ id = [string]$f['id']; label = [string]$f['label']; about = [string]$f['about']; doc = [string]$f['doc']; ok = $false; why = '' } } })
                error = "Couldn't reach Hugging Face or ModelScope. Check the computer's internet connection and try again." }
        } else {
            $at = Get-Date
            foreach ($p in $res.picks) { if (-not $p['source']) { $p['source'] = $source }; $p['link'] = $(if ($p.source -eq 'github') { "https://github.com/$($p.repo)" } elseif ($source -eq 'huggingface') { "https://huggingface.co/$($p.repo)" } else { "https://modelscope.cn/models/$($p.repo)" }); $p['at'] = $at }
            # A new search replaces this feature's picks only: another feature's (searched earlier) can still be installed.
            $pk = $cache['picks']; [Threading.Monitor]::Enter($pk.SyncRoot)   # another feature's search may run at the same time
            try {
                if (-not $only) { foreach ($k in @($pk.Keys)) { if ($pk[$k]['feature'] -eq $feature) { $pk.Remove($k) } } }
                foreach ($p in $res.picks) { $pk[$p.id] = $p }
            } finally { [Threading.Monitor]::Exit($pk.SyncRoot) }
            $out = [ordered]@{ source = $source; vram_gb = $vram; free = $freeBytes; families = $res.families
                picks = @(foreach ($p in $res.picks) { $o = [ordered]@{}; foreach ($k in $p.Keys) { if ($k -notin 'parts', 'sha', 'rev', 'at') { $o[$k] = $p[$k] } }; $o['parts'] = @(foreach ($x in $p.parts) { [ordered]@{ slot = $x.slot; repo = $x.repo; file = $x.path; bytes = $x.bytes } }); $o }) }
            if (-not $only) { $cache['results'][$feature] = @{ at = $at; out = $out } }
        }
    } catch {
        $e = $_.Exception; while ($e.InnerException) { $e = $e.InnerException }
        $code = 500; $out = @{ error = [string]$e.Message }
    }
    $res2 = $ctx.Response
    try { $txt = $ser.Serialize($out) } catch { $code = 500; $txt = $ser.Serialize(@{ error = "Could not send the picks: $($_.Exception.Message)" }) }
    try {
        $buf = [Text.Encoding]::UTF8.GetBytes($txt)
        $res2.StatusCode = $code; $res2.ContentType = 'application/json; charset=utf-8'; $res2.ContentLength64 = $buf.Length
        $res2.OutputStream.Write($buf, 0, $buf.Length)
    } catch {} finally { try { $res2.Close() } catch {} }
}

# A download URL for one file of a pick, pinned to the revision that was searched.
function Picker-Url($source, $repo, $rev, $path) {
    $p = ($path -split '/' | ForEach-Object { [Uri]::EscapeDataString($_) }) -join '/'
    if ($source -eq 'github') { return "https://github.com/$repo/releases/download/$rev/$p" }
    if ($source -eq 'modelscope') { return "https://modelscope.cn/models/$repo/resolve/master/$p" }
    return "https://huggingface.co/$repo/resolve/$(if ($rev) { $rev } else { 'main' })/$p"
}

# Changes config\models.json ($change gets the whole file as an ordered dictionary) and reloads it, keeping everything
# else in the file. Returns '' or why it couldn't.
function Update-ModelsJson($change) {
    $f = Join-Path $LlmCfgDir 'models.json'; $cfg = [ordered]@{}
    if (Test-Path -LiteralPath $f) {
        $d = $null; try { $d = $LlmSer.DeserializeObject([IO.File]::ReadAllText($f)) } catch {}
        if ($d -isnot [System.Collections.IDictionary]) { return "config\models.json can't be read, so the new model wasn't added to it. Fix that file, then add the model again." }
        foreach ($k in $d.Keys) { $cfg[$k] = $d[$k] }
    }
    & $change $cfg
    New-Item -ItemType Directory -Force -Path $LlmCfgDir | Out-Null
    [IO.File]::WriteAllText("$f.tmp", ($cfg | ConvertTo-Json -Depth 20), (New-Object Text.UTF8Encoding $false))
    Move-Item -LiteralPath "$f.tmp" -Destination $f -Force
    $script:ModelsCfg = Get-ModelsCfg; $script:Profiles = $ModelsCfg.profiles; $InstalledCache.at = [DateTime]::MinValue
    $script:EditProfile = (Get-UiConfig).editProfile   # Installed's edit check follows a new edit model
    return ''
}
# Adds (or replaces) a profile. An image profile joins the picker rows (if models.json lists them); an edit profile is
# marked feature "edit", stays out of the image picker and becomes the one Edit runs on (ui.editProfile).
# extra: more keys for the profile (a video pick's "video" settings, which /gw/ui.js passes to the page).
# scale: its guidance. The page sends what ui.sampler says; without it every model ran with 1.0, washed out. Yours is kept.
function Add-ImageProfile($key, $label, $recipe, $models, $steps, $feature = 'image', $extra = $null, $scale = $null) {
    return Update-ModelsJson {
        param($cfg)
        if ($cfg['profiles'] -isnot [System.Collections.IDictionary]) { $cfg['profiles'] = [ordered]@{} }
        $prof = [ordered]@{ label = $label; recipe = $recipe; models = $models }
        if ($feature -and $feature -ne 'image') { $prof['feature'] = $feature }
        if ($extra) { foreach ($x in $extra.Keys) { $prof[$x] = $extra[$x] } }
        $cfg['profiles'][$key] = $prof
        if ($steps.Count -eq 3 -or $feature -eq 'edit') {
            if ($cfg['ui'] -isnot [System.Collections.IDictionary]) { $cfg['ui'] = [ordered]@{} }
        }
        if ($steps.Count -eq 3) {
            if ($cfg['ui']['steps'] -isnot [System.Collections.IDictionary]) { $cfg['ui']['steps'] = [ordered]@{} }
            $cfg['ui']['steps'][$key] = @([int]$steps[0], [int]$steps[1], [int]$steps[2], '')
        }
        if ($scale -and [double]$scale -ne 1) {
            if ($cfg['ui'] -isnot [System.Collections.IDictionary]) { $cfg['ui'] = [ordered]@{} }
            if ($cfg['ui']['sampler'] -isnot [System.Collections.IDictionary]) { $cfg['ui']['sampler'] = [ordered]@{} }
            if ($feature -eq 'video' -or -not $cfg['ui']['sampler'][$key]) { $cfg['ui']['sampler'][$key] = [ordered]@{ guidance = [ordered]@{ txt_cfg = $scale } } }
        }
        if ($feature -eq 'edit') { $cfg['ui']['editProfile'] = $key }
        elseif ($steps.Count -eq 3 -and $cfg['ui']['picker'] -is [array] -and -not @($cfg['ui']['picker'] | Where-Object { $_ -is [array] -and [string]$_[0] -eq $key }).Count) {
            $rows = @($cfg['ui']['picker']); if ($rows.Count -and $rows[0] -isnot [array]) { $rows = , $rows }   # one row: see Get-UiConfig
            $cfg['ui']['picker'] = @($rows + , @($key, $label, ''))
        }
    }
}
# Upscale: the upscaler sd-server uses is a file in image-models\upscale_models; ui.upscaler names it (without extension).
function Set-Upscaler($name) {
    return Update-ModelsJson { param($cfg) if ($cfg['ui'] -isnot [System.Collections.IDictionary]) { $cfg['ui'] = [ordered]@{} }; $cfg['ui']['upscaler'] = $name }
}
# The upscaler file Upscale uses: ui.upscaler if that file has finished downloading, else the first finished file in
# upscale_models (an older setup's Real-ESRGAN). '' when there is none.
function Upscaler-File {
    $dir = "$Root\image-models\upscale_models"
    $done = @(Get-ChildItem -LiteralPath $dir -File -ErrorAction SilentlyContinue | Where-Object { $_.Extension -in '.pth', '.safetensors' -and (Test-Path -LiteralPath "$($_.FullName).done") } | Sort-Object Name)
    if (-not $done.Count) { return '' }
    $want = [string](Get-UiConfig).upscaler
    $hit = @($done | Where-Object { $_.BaseName -eq $want })
    return $(if ($hit.Count) { $hit[0].FullName } else { $done[0].FullName })
}
# When the last file of a pick has ended: add its profile (or upscaler) if every file arrived.
function Finish-PickerInstall($group) {
    $p = $PickerPending[$group]; if (-not $p) { return }
    $g = @($Tasks.Values | Where-Object { $_.kind -eq 'model' -and $_.picker -eq $group })
    if (@($g | Where-Object { $_.status -eq 'running' }).Count -or $g.Count -lt $p.count) { return }
    $PickerPending.Remove($group)
    $bad = @($g | Where-Object { $_.status -ne 'done' })
    if ($bad.Count) { Log "picker: $($p.label) not added, $($bad.Count) file(s) didn't arrive"; return }
    $err = if ($p.feature -eq 'upscale') { Set-Upscaler $p.upscaler } else { Add-ImageProfile $p.key $p.label $p.recipe $p.models $p.steps $p.feature $p.extra $p.scale }
    if ($err) { Log "picker: $err"; return }
    Log "picker: added $($p.label) ($($p.feature)) to models.json"
    $what = @{ image = 'Image model'; edit = 'Edit model'; video = 'Video model'; upscale = 'Upscaler' }[[string]$p.feature]; if (-not $what) { $what = 'Model' }
    [void](Notify 'studio' "$what ready" "$($p.label) is ready in Studio. Reload the page to use it." 'studio')
}
# A new profile's key: free in models.json and among the picks still downloading, so two picks with the same label
# (the same family and quant from two repos) don't end up writing one profile.
function Profile-Key($label) {
    $k = (($label.ToLowerInvariant() -replace '[^a-z0-9]+', '-').Trim('-')); if (-not $k) { $k = 'image' }
    if ($k -in 'edit', 'video') { $k = "$k-model" }
    $taken = @(@($Profiles.Keys) + @($PickerPending.Values | ForEach-Object { $_.key }))
    $base = $k; $i = 2; while ($taken -contains $k) { $k = "$base-$i"; $i++ }
    return $k
}
# The local file name of a pick's file: its repo, then its own name ("owner--repo--file.gguf"). Two repos can ship files
# with the same name (ae.safetensors, model-Q8_0.gguf); with the plain name the second pick would reuse the first's file,
# unchecked. Parts from the same repo still share one file.
function Picker-FileName($repo, $path) { return ((([string]$repo) -replace '/', '--') + '--' + (([string]$path) -replace '^.*/', '')) }

# The features the rules file has families for (image, edit, upscale...).
function Picker-Features {
    try { return @(@($Json.DeserializeObject([IO.File]::ReadAllText($PickerRules, $Utf8))['families']) | ForEach-Object { [string]$_['feature'] } | Select-Object -Unique) } catch { return @() }
}
function Handle-Picker($ctx, $m, $path) {
    if ($path -notin '/gw/picker', '/gw/picker/install', '/gw/picker/skip') { return $false }
    if ($path -eq '/gw/picker') {
        if ($m -ne 'GET') { Send-Json $ctx 405 @{ error = 'method' }; return $true }
        $q = [Web.HttpUtility]::ParseQueryString($ctx.Request.Url.Query)
        $rulesTxt = [IO.File]::ReadAllText($PickerRules, $Utf8)
        $feature = [string]$q['feature']
        if ($feature -notmatch '^[a-z]{2,12}$' -or $feature -notin (Picker-Features)) { Send-Json $ctx 400 @{ error = "feature: no model families for '$feature' in gw\picker-families.json." }; return $true }
        $only = $null
        if ($q['repo']) {
            $repo = ([string]$q['repo']).Trim() -replace '^https?://(huggingface\.co|(www\.)?modelscope\.cn/models)/', '' -replace '/(tree|blob|resolve)/.*$', '' -replace '/+$', ''
            if ($repo -notmatch '^[\w.-]{1,96}/[\w.-]{1,96}$') { Send-Json $ctx 400 @{ error = 'Paste a model page link, like https://huggingface.co/owner/name.' }; return $true }
            $only = @{ repo = $repo; family = [string]$q['family'] }
            if (-not $only.family) { Send-Json $ctx 400 @{ error = 'Choose which kind of model it is.' }; return $true }
        }
        $skipped = [string[]]@($NorthstarCfg['skipped'] | Where-Object { $_ })   # [string[]]: Windows PowerShell's JSON writer fails on strings that came through a pipeline
        $hit = $PickerCache.results[$feature]
        if (-not $only -and -not $q['refresh'] -and $hit -and ((Get-Date) - $hit.at).TotalHours -lt 24) {
            $r = [ordered]@{}; foreach ($k in $hit.out.Keys) { $r[$k] = $hit.out[$k] }; $r['skipped'] = $skipped; $r['cached'] = $true
            Send-Json $ctx 200 $r; return $true
        }
        $token = $null; if (Test-Path -LiteralPath $HfTokenFile) { $token = ([IO.File]::ReadAllText($HfTokenFile)).Trim() }
        Start-Work $PickerScript @($ctx, $PickerCore.ToString(), $rulesTxt, $feature, $Smi, [long](Get-FreeBytes $ModelDirs.image), $token, $PickerCache, $only) | Out-Null
        return $true
    }
    if ($m -ne 'POST') { Send-Json $ctx 405 @{ error = 'method' }; return $true }
    $data = Read-Json $ctx
    if ($path -eq '/gw/picker/skip') {
        $f = [string]$data['feature']; if ($f -notmatch '^[a-z]{2,12}$') { Send-Json $ctx 400 @{ error = 'feature' }; return $true }
        $list = New-Object System.Collections.Generic.List[string]; foreach ($x in @($NorthstarCfg['skipped'])) { if ($x -and [string]$x -ne $f) { $list.Add([string]$x) } }
        if ([bool]$data['skip']) { $list.Add($f) }
        $bad = Set-NorthstarCfg ([ordered]@{ skipped = $list.ToArray() }); if ($bad) { Send-Json $ctx 409 @{ error = $bad }; return $true }
        Send-Json $ctx 200 @{ ok = $true; skipped = $list.ToArray() }; return $true
    }
    # Install: only a pick from a search in the last 24 hours, so the page can't name any other file.
    $p = $PickerCache.picks[[string]$data['id']]
    if (-not $p -or ((Get-Date) - $p['at']).TotalHours -ge 24) { Send-Json $ctx 404 @{ error = 'That pick is out of date. Search again.' }; return $true }
    $files = @(@{ slot = $p.slot; folder = $p.folder; repo = $p.repo; rev = $p.rev; path = $p.file; sha = $p.sha }) + @($p.parts)
    $group = 'pick' + [guid]::NewGuid().ToString('N').Substring(0, 10)
    $models = [ordered]@{}; $jobs = @()
    foreach ($x in $files) {
        $name = Model-SafeName (Picker-FileName $x.repo $x.path)
        $rel = "$($x.folder)/$name"; $full = Model-Full 'image' $rel
        if (-not $full) { Send-Json $ctx 400 @{ error = "Bad file name: $name" }; return $true }
        $models[$x.slot] = $rel
        if ((Test-Path -LiteralPath $full) -and (Test-Path -LiteralPath "$full.done")) { continue }   # already here (a shared text encoder or VAE)
        if (@($Tasks.Values | Where-Object { $_.kind -eq 'model' -and $_.status -eq 'running' -and $_.full -eq $full }).Count) { Send-Json $ctx 409 @{ error = "$name is already downloading." }; return $true }
        $jobs += @{ url = (Picker-Url $p.source $x.repo $x.rev $x.path); rel = $rel; name = $name; sha = $x.sha }
    }
    $label = "$($p.label)$(if ($p.quant) { " $($p.quant)" })"
    # A video pick becomes the one profile named video (it replaces the one before; its files stay on disk).
    $feat = [string]$p.feature; if (-not $feat) { $feat = 'image' }; $vid = $feat -eq 'video'
    $PickerPending[$group] = @{ feature = $feat; key = $(if ($vid) { 'video' } else { Profile-Key $label }); label = $label; recipe = $p.recipe; models = $models
        steps = $(if ($vid) { @() } else { @($p.steps) }); extra = $(if ($vid -and $p.video) { [ordered]@{ video = $p.video } } else { $null }); count = $jobs.Count; scale = $p.cfg
        upscaler = $(if ($feat -eq 'upscale') { [IO.Path]::GetFileNameWithoutExtension([string]$models[$p.slot]) } else { '' }) }
    $ids = @(foreach ($j in $jobs) { (Start-ModelDownload 'image' $j.url $j.rel $j.name $j.sha @{ picker = $group }).id })
    Log "picker: $label from $($p.source) $($p.repo), $($jobs.Count) file(s) to download"
    if (-not $jobs.Count) { Finish-PickerInstall $group }
    # A pick brings a skipped feature back (its Studio tab shows again).
    if (@($NorthstarCfg['skipped']) -contains $feat) { [void](Set-NorthstarCfg ([ordered]@{ skipped = @(@($NorthstarCfg['skipped']) | Where-Object { $_ -and [string]$_ -ne $feat }) })) }
    Send-Json $ctx 202 ([ordered]@{ group = $group; tasks = $ids; label = $label }); return $true
}
