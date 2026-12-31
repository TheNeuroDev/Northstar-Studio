# Music and Voice model picks (web\picker.js: setup's "Your Studio" step). Each of the two runs one engine, so only that
# engine's own models are offered: ACE-Step 1.5's checkpoints for Music, Chatterbox's models for Voice. Rules are in
# gw\picker-audio.json. Hugging Face first; ModelScope if it can't be reached (exact repos only); else the page shows
# the names and Try again. Nothing is bundled and nothing is preselected. Dot-sourced by gateway.ps1 after gw\picker.ps1.
#   GET  /gw/picker?feature=music|voice[&refresh=1]   -> the same shape as gw\picker.ps1's answer, plus
#        engine (installed on this PC?), note, own = $false (no "Use my own": these engines can't load other models)
#        and install = '/gw/picker/install-audio'
#   POST /gw/picker/install-audio {id, language?}   -> 202 {group, tasks, label}: downloads the pick's files (each SHA-256
#        checked) into the engine's model folder, then makes it the one the engine loads: Music writes ACESTEP_CONFIG_PATH
#        and ACESTEP_LM_MODEL_PATH in audio\ace-step\.env and config\music.json; Voice writes config\voice.json, which
#        audio\voice_server.py reads. It takes effect the next time that engine starts.
# Never name a variable $voice or $music here: PowerShell names ignore case, so it would hide the engines' addresses.

$AudioRules = "$Root\gw\picker-audio.json"
$ModelDirs['music'] = "$Root\audio\ace-step\checkpoints"   # ACE-Step looks for checkpoints\<name>\ (acestep\model_downloader.py)
$ModelDirs['voice'] = "$Root\audio\voice\models"           # voice_server.py loads models\<variant>\ (config\voice.json)
$AceEnvFile = "$Root\audio\ace-step\.env"
$MusicCfgFile = "$LlmCfgDir\music.json"
$VoiceCfgFile = "$LlmCfgDir\voice.json"
$AudioPickCache = [hashtable]::Synchronized(@{ music = $null; voice = $null; picks = [hashtable]::Synchronized(@{}) })   # feature -> @{ at; result }
$AudioPending = @{}   # group -> @{ feature; count; pick; language }

# The choosing, given a way to read Hugging Face or ModelScope ($get: 'info' repo | 'tree' repo rev | 'author' org) and
# a way to tell whether a file is already on this PC ($have: rel, bytes). Pure: tests\picker_audio_test.ps1 runs it on
# canned answers.
$AudioPickerCore = {
    param($rules, $feature, $vramGb, $freeBytes, $get, $have, $now)
    $gb = 1073741824.0
    $fams = New-Object System.Collections.ArrayList; $picks = New-Object System.Collections.ArrayList
    $repoCache = @{}
    $readRepo = {
        param($r)
        if ($repoCache.ContainsKey($r)) { return $repoCache[$r] }
        $info = & $get 'info' $r
        $id = if ($info['id']) { [string]$info['id'] } else { $r }   # a renamed organization answers with its new name
        $tree = & $get 'tree' $id ([string]$info['sha'])
        $files = @(foreach ($f in @($tree)) {
            if ([string]$f['type'] -ne 'file') { continue }
            $l = $f['lfs']; $size = if ($l) { [long]$l['size'] } else { [long]$f['size'] }
            @{ path = [string]$f['path']; bytes = $size; sha = $(if ($l -and "$($l['oid'])" -notmatch '\*') { [string]$l['oid'] } else { '' }) }   # a gated repo shows its SHA-256 as ****
        })
        $repoCache[$r] = @{ repo = $id; info = $info; files = $files }
        return $repoCache[$r]
    }
    $meta = {
        param($info)
        $lic = [string]$(if ($info['cardData'] -and $info['cardData']['license']) { $info['cardData']['license'] } else { (@($info['tags']) | Where-Object { "$_" -like 'license:*' } | Select-Object -First 1) -replace '^license:', '' })
        $created = [DateTime]::MinValue; [void][DateTime]::TryParse([string]$info['createdAt'], [ref]$created)
        return @{ license = $lic; nc = [bool]($lic -match '(?i)\bnc\b|non-?commercial|research'); gated = [bool]($info['gated'] -and "$($info['gated'])" -ne 'False')
                  downloads = [long]$info['downloads']; updated = [string]$info['lastModified']; new = [bool]($created -gt $now.AddDays(-30)) }
    }
    $fit = { param($need) if ($vramGb -le 0) { 'unknown' } elseif ($need -le $vramGb * 0.95) { 'fits' } elseif ($need -le $vramGb * 1.25) { 'tight' } else { 'big' } }
    $sum = { param($xs) $n = [long]0; foreach ($x in @($xs)) { if ($x) { $n += [long]$x.bytes } }; $n }   # adds up hashtables' bytes
    $missingBytes = { param($files) & $sum @($files | Where-Object { -not (& $have $_.rel $_.bytes) }) }

    if ($feature -eq 'music') {
        $m = $rules['music']
        $fam = [ordered]@{ id = 'ace-step'; label = [string]$m['engine']; about = 'Music runs ACE-Step 1.5. These are its own models.'; doc = [string]$m['doc']; ok = $true; why = '' }
        [void]$fams.Add($fam)
        # One component = one folder ACE-Step loads (checkpoints\<name>): a folder of the main repo, or a repo of its own.
        $comp = [ordered]@{}
        $addComp = {
            param($name, $rr, $prefix)
            $fs = @(foreach ($f in $rr.files) {
                if ($prefix -and -not $f.path.StartsWith($prefix)) { continue }
                $sub = $f.path.Substring($prefix.Length)
                if (-not $sub -or $sub -match '(^|/)\.' -or $sub -notmatch [string]$m['files']) { continue }
                @{ repo = $rr.repo; rev = [string]$rr.info['sha']; path = $f.path; rel = "$name/$sub"; bytes = $f.bytes; sha = $f.sha }
            })
            if (-not @($fs | Where-Object { $_.path -match '(?i)\.(safetensors|bin)$' }).Count) { return }   # no weights: not a model
            $comp[$name] = @{ name = [string]$name; repo = $rr.repo; info = $rr.info; files = $fs; bytes = (& $sum $fs); main = [bool]$prefix }
        }
        $main = $null
        foreach ($o in @($m['orgs'])) { try { $main = & $readRepo "$o/$($m['main'])"; break } catch {} }
        if (-not $main) { $fam.ok = $false; $fam.why = "Couldn't find ACE-Step's main model."; return @{ families = $fams.ToArray(); picks = @() } }
        $folders = @($main.files | ForEach-Object { if ($_.path -match '^([^/]+)/') { $Matches[1] } } | Select-Object -Unique)
        foreach ($d in $folders) { & $addComp $d $main "$d/" }
        # Repos of their own: the organization's list, names matched by the rules; the known names if no list came back.
        $names = [ordered]@{}; $listed = $false
        foreach ($o in @($m['orgs'])) {
            try { $hits = @(& $get 'author' $o) } catch { $hits = @() }
            foreach ($h in $hits) {
                $id = [string]$h['id']; $n = ($id -split '/')[-1]; $listed = $true
                if ($comp.Contains($n) -or $names.Contains($n) -or $n -match [string]$m['skip']) { continue }
                if ($n -match [string]$m['dit'] -or $n -match [string]$m['lm']) { $names[$n] = @($id) }
            }
        }
        if (-not $listed) { foreach ($n in @($m['known'])) { if (-not $comp.Contains($n)) { $names[$n] = @(foreach ($o in @($m['orgs'])) { "$o/$n" }) } } }
        foreach ($n in $names.Keys) {
            foreach ($r in $names[$n]) { try { & $addComp $n (& $readRepo $r) ''; break } catch {} }
        }
        $base = @($comp.Values | Where-Object { $_.main })   # ACE-Step checks for all of these at start, so they always come
        $shared = @(foreach ($s in @($m['shared'])) { if ($comp.Contains([string]$s)) { $comp[[string]$s] } })
        if ($shared.Count -lt @($m['shared']).Count) { $fam.ok = $false; $fam.why = "Couldn't find its VAE or text encoder."; return @{ families = $fams.ToArray(); picks = @() } }
        $lms = @($comp.Values | Where-Object { $_.name -match [string]$m['lm'] } | Sort-Object { $_.bytes } -Descending)
        $mainLm = @($base | Where-Object { $_.name -match [string]$m['lm'] } | Select-Object -First 1)
        $sharedBytes = & $sum $shared
        foreach ($dit in @($comp.Values | Where-Object { $_.name -match [string]$m['dit'] })) {
            # The song planner (ACE-Step's language model): the biggest that still fits beside the model, else none.
            $fixed = $dit.bytes + $sharedBytes; $lm = $null
            if ($vramGb -le 0) { $lm = $mainLm | Select-Object -First 1 }
            else { foreach ($x in $lms) { if (($fixed + $x.bytes) / $gb + [double]$m['gb'] -le $vramGb * 0.95) { $lm = $x; break } } }
            $need = [Math]::Round(($fixed + $(if ($lm) { $lm.bytes } else { 0 })) / $gb + [double]$m['gb'], 1)
            $all = [ordered]@{}; foreach ($c in @($base) + @($dit) + @($lm | Where-Object { $_ })) { foreach ($f in $c.files) { $all[$f.rel] = $f } }
            $files = @($all.Values); $dl = & $missingBytes $files
            $short = ($dit.name -replace '(?i)^acestep-v15-', ''); $lab = $short; $about = ''
            foreach ($a in @($m['about'])) { if ($short -like "*$($a[0])*") { $lab = [string]$a[1]; $about = [string]$a[2]; break } }
            $mt = & $meta $dit.info
            $plan = if ($lm) { "$(($lm.name -replace '(?i)^acestep-5Hz-lm-', '')) song planner" } else { 'no song planner' }
            [void]$picks.Add([ordered]@{ id = "music|$($dit.name)|$(if ($lm) { $lm.name })"; family = 'ace-step'; label = "ACE-Step 1.5 $lab"; quant = "with $plan"
                about = $about; dit = $dit.name; lm = $(if ($lm) { $lm.name } else { '' }); repo = $dit.repo; files = $files
                bytes = $dl; need_gb = $need; fit = (& $fit $need); disk_ok = [bool]($freeBytes -le 0 -or $dl + 5GB -le $freeBytes)
                license = $mt.license; nc = $mt.nc; gated = $mt.gated; downloads = $mt.downloads; updated = $mt.updated; new = $mt.new
                uploader = ($dit.repo -split '/')[0]; official = $true; parts = @() })
        }
        if (-not $picks.Count) { $fam.ok = $false; $fam.why = 'No ACE-Step 1.5 model found.' }
    }
    if ($feature -eq 'voice') {
        $v = $rules['voice']
        foreach ($var in @($v['variants'])) {
            $fam = [ordered]@{ id = [string]$var['id']; label = [string]$var['label']; about = [string]$var['about']; doc = [string]$v['doc']; ok = $true; why = '' }
            [void]$fams.Add($fam)
            try { $rr = & $readRepo ([string]$var['repo']) } catch { $fam.ok = $false; $fam.why = 'Its model page could not be read.'; continue }
            $files = @(foreach ($f in $rr.files) { if ($f.path -match [string]$var['files']) { @{ repo = $rr.repo; rev = [string]$rr.info['sha']; path = $f.path; rel = "$($var['id'])/$($f.path)"; bytes = $f.bytes; sha = $f.sha } } })
            if (-not @($files | Where-Object { $_.path -match '(?i)\.(safetensors|pt)$' }).Count) { $fam.ok = $false; $fam.why = 'No model files found there.'; continue }
            $total = & $sum $files; $dl = & $missingBytes $files
            $need = [Math]::Round($total / $gb + [double]$v['gb'], 1); $mt = & $meta $rr.info
            [void]$picks.Add([ordered]@{ id = "voice|$($var['id'])"; family = [string]$var['id']; label = [string]$var['label']; quant = ''; about = [string]$var['about']
                variant = [string]$var['id']; class = [string]$var['class']; languages = [string[]]@($var['languages'] | Where-Object { $_ }); repo = $rr.repo; files = $files
                bytes = $dl; need_gb = $need; fit = (& $fit $need); disk_ok = [bool]($freeBytes -le 0 -or $dl + 2GB -le $freeBytes)
                license = $mt.license; nc = $mt.nc; gated = $mt.gated; downloads = $mt.downloads; updated = $mt.updated; new = $mt.new
                uploader = ($rr.repo -split '/')[0]; official = $true; parts = @() })
        }
    }
    return @{ families = $fams.ToArray(); picks = $picks.ToArray() }
}

$AudioPickerScript = {
    param($ctx, $coreText, $rulesTxt, $feature, $smi, $freeBytes, $token, $cache, $haveDir, $engineOk)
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
            if (-not $r.IsSuccessStatusCode) { throw "HTTP $([int]$r.StatusCode) from $(([Uri]$url).Host)" }
            return $ser.DeserializeObject($r.Content.ReadAsStringAsync().Result)
        }
        $esc = { param($r) ($r -split '/' | ForEach-Object { [Uri]::EscapeDataString($_) }) -join '/' }
        $hf = {
            param($kind, $arg, $x)
            switch ($kind) {
                'info' { & $fetch "https://huggingface.co/api/models/$(& $esc $arg)" $token }
                'tree' { & $fetch "https://huggingface.co/api/models/$(& $esc $arg)/tree/$(if ($x) { $x } else { 'main' })?recursive=true" $token }
                'author' { & $fetch "https://huggingface.co/api/models?author=$([Uri]::EscapeDataString($arg))&sort=downloads&direction=-1&limit=100" $token }
            }
        }
        # ModelScope: the same repo names, exact repos only (its search wants an account). Unverified against the live
        # service from here, as in gw\picker.ps1.
        $ms = {
            param($kind, $arg, $x)
            switch ($kind) {
                'info' { $d = (& $fetch "https://modelscope.cn/api/v1/models/$(& $esc $arg)" $null)['Data']; @{ sha = 'master'; cardData = @{ license = [string]$d['License'] }; downloads = [long]$d['Downloads']; lastModified = [string]$d['LastUpdatedTime']; createdAt = [string]$d['CreatedTime']; tags = @(); gated = $false } }
                'tree' { @(foreach ($f in @((& $fetch "https://modelscope.cn/api/v1/models/$(& $esc $arg)/repo/files?Revision=master&Recursive=true" $null)['Data']['Files'])) {
                            @{ type = $(if ([string]$f['Type'] -eq 'tree') { 'directory' } else { 'file' }); path = [string]$f['Path']; size = [long]$f['Size']; lfs = @{ oid = [string]$f['Sha256']; size = [long]$f['Size'] } } }) }
                'author' { @() }
            }
        }
        # A file counts as here when it has its .done marker, or is the same size (ACE-Step's own downloads leave none).
        $have = { param($rel, $bytes) $p = Join-Path $haveDir ($rel -replace '/', '\'); (Test-Path -LiteralPath "$p.done") -or ((Test-Path -LiteralPath $p) -and (Get-Item -LiteralPath $p).Length -eq $bytes) }
        $core = [scriptblock]::Create($coreText)
        $probe = if ($feature -eq 'voice') { 'ResembleAI/chatterbox-turbo' } else { 'ACE-Step/Ace-Step1.5' }
        $source = 'huggingface'; $res = $null
        try { [void](& $hf 'info' $probe); $res = & $core $rules $feature $vram $freeBytes $hf $have (Get-Date) }
        catch {
            $source = 'modelscope'
            try { [void](& $ms 'info' $probe); $res = & $core $rules $feature $vram $freeBytes $ms $have (Get-Date) } catch { $source = 'none' }
        }
        $engine = $(if ($feature -eq 'voice') { 'Chatterbox' } else { 'ACE-Step 1.5' })
        $note = $(if ($feature -eq 'voice') { "Voice runs $engine, so these are its own models. Sizes are the files to download." }
                  else { "Music runs $engine, so these are its own models. Each comes with the biggest song planner that fits (the part that writes the song's structure from your description), plus the VAE and text encoder. Sizes are what's left to download." })
        $out = [ordered]@{ source = $source; vram_gb = $vram; free = $freeBytes; engine = [bool]$engineOk; note = $note; own = $false; install = '/gw/picker/install-audio' }
        if ($source -eq 'none') {
            $out.picks = @(); $out.error = "Couldn't reach Hugging Face or ModelScope. Check the computer's internet connection and try again."
            $out.families = @(if ($feature -eq 'voice') { foreach ($x in @($rules['voice']['variants'])) { [ordered]@{ id = [string]$x['id']; label = [string]$x['label']; ok = $false; why = '' } } }
                              else { [ordered]@{ id = 'ace-step'; label = 'ACE-Step 1.5'; ok = $false; why = '' } })
        } else {
            foreach ($p in $res.picks) { $p['source'] = $source; $p['link'] = $(if ($source -eq 'huggingface') { "https://huggingface.co/$($p.repo)" } else { "https://modelscope.cn/models/$($p.repo)" }); $cache['picks'][$p.id] = $p }
            $out.families = $res.families
            $out.picks = @(foreach ($p in $res.picks) { $o = [ordered]@{}; foreach ($k in $p.Keys) { if ($k -ne 'files') { $o[$k] = $p[$k] } }; $o })
            $cache[$feature] = @{ at = (Get-Date); result = $out }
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

# Is the engine there? (Install.cmd or tools\setup-audio.ps1 puts it in; the picker only chooses its model.)
function AudioEngine-Ok($feature) {
    if (Install-Pending $feature) { return $false }   # still being installed (gw\install.ps1)
    if ($feature -eq 'voice') { return [bool](Test-Path -LiteralPath "$Root\audio\voice\.venv\Scripts\python.exe") }
    return [bool](Test-Path -LiteralPath "$Root\audio\ace-step\.venv")
}
# Changes keys in a KEY=value file and keeps every other line (ACE-Step's .env survives its own updates).
function Set-EnvKeys($file, $keys) {
    $lines = New-Object System.Collections.Generic.List[string]; $done = @{}
    if (Test-Path -LiteralPath $file) {
        foreach ($l in [IO.File]::ReadAllText($file, $Utf8) -split "`r?`n") {
            if ($l -match '^\s*([A-Za-z_][A-Za-z0-9_]*)\s*=' -and $keys.Contains($Matches[1])) { if (-not $done[$Matches[1]]) { $lines.Add("$($Matches[1])=$($keys[$Matches[1]])"); $done[$Matches[1]] = $true }; continue }
            $lines.Add($l)
        }
        while ($lines.Count -and -not $lines[$lines.Count - 1]) { $lines.RemoveAt($lines.Count - 1) }
    }
    foreach ($k in $keys.Keys) { if (-not $done[$k]) { $lines.Add("$k=$($keys[$k])") } }
    [IO.File]::WriteAllText("$file.tmp", (($lines -join "`r`n") + "`r`n"), $Utf8)
    Move-Item -LiteralPath "$file.tmp" -Destination $file -Force
}
function Save-AudioCfg($file, $obj) {
    New-Item -ItemType Directory -Force -Path (Split-Path $file) | Out-Null
    [IO.File]::WriteAllText("$file.tmp", ($obj | ConvertTo-Json -Depth 5), $Utf8)
    Move-Item -LiteralPath "$file.tmp" -Destination $file -Force
}
# Makes a pick the one its engine loads. Music: ACE-Step's .env (and config\music.json, so tools\setup-audio.ps1 can
# write it again after a reinstall). Voice: config\voice.json for voice_server.py.
function Use-AudioPick($p, $language) {
    # The engine loads a pick when it starts. One that runs now keeps its model until then (Audio-Names).
    $f = if ($p.family -eq 'ace-step') { 'music' } else { 'voice' }
    if ((Engine-Running)[$f] -and -not $AudioWas.Contains($f)) { $AudioWas[$f] = (Audio-Names)[$f] }
    if ($p.family -eq 'ace-step') {
        $keys = [ordered]@{ ACESTEP_CONFIG_PATH = $p.dit; ACESTEP_LM_MODEL_PATH = $(if ($p.lm) { $p.lm } else { '' }); ACESTEP_INIT_LLM = $(if ($p.lm) { 'true' } else { 'false' }) }
        Set-EnvKeys $AceEnvFile $keys
        Save-AudioCfg $MusicCfgFile ([ordered]@{ label = $p.label; dit = $p.dit; lm = [string]$p.lm })
    } else {
        Save-AudioCfg $VoiceCfgFile ([ordered]@{ label = $p.label; variant = $p.variant; class = $p.class; dir = $p.variant; language = [string]$language })
    }
    $InstalledCache.at = [DateTime]::MinValue
    $AudioCfgNames.at = [DateTime]::MinValue
}
# The voice and music models' names for /gw/status: the one an engine runs with, or else the picked one ('' = no pick
# made here: the page then uses the engine's own name).
$AudioWas = @{}   # voice / music -> the name it still runs with, after another one was picked
$AudioCfgNames = @{ at = [DateTime]::MinValue; value = $null }
function Audio-Names {
    if (((Get-Date) - $AudioCfgNames.at).TotalSeconds -gt 10) {
        $v = @{}
        foreach ($x in @('voice', $VoiceCfgFile), @('music', $MusicCfgFile)) {
            $d = $null; if (Test-Path -LiteralPath $x[1]) { try { $d = $LlmSer.DeserializeObject([IO.File]::ReadAllText($x[1], $Utf8)) } catch {} }
            $v[$x[0]] = [string]$(if ($d -is [System.Collections.IDictionary]) { $d['label'] })
        }
        $AudioCfgNames.value = $v; $AudioCfgNames.at = Get-Date
    }
    $run = Engine-Running; $out = [ordered]@{}
    foreach ($f in 'voice', 'music') {
        if (-not $run[$f]) { $AudioWas.Remove($f) }
        $out[$f] = [string]$(if ($AudioWas.Contains($f)) { $AudioWas[$f] } else { $AudioCfgNames.value[$f] })
    }
    return $out
}
function Finish-AudioPick($group) {
    $a = $AudioPending[$group]; if (-not $a) { return }
    $g = @($Tasks.Values | Where-Object { $_.kind -eq 'model' -and $_.apicker -eq $group })
    if (@($g | Where-Object { $_.status -eq 'running' }).Count -or $g.Count -lt $a.count) { return }
    $AudioPending.Remove($group)
    $bad = @($g | Where-Object { $_.status -ne 'done' })
    if ($bad.Count) { Log "picker: $($a.pick.label) not set up, $($bad.Count) file(s) didn't arrive"; return }
    Use-AudioPick $a.pick $a.language
    Log "picker: $($a.feature) now uses $($a.pick.label)"
    [void](Notify 'studio' "$(if ($a.feature -eq 'voice') { 'Voice' } else { 'Music' }) model ready" "$($a.pick.label) is ready. Studio uses it the next time $(if ($a.feature -eq 'voice') { 'Voice' } else { 'Music' }) starts." 'studio')
}
# For /gw/status installed: is a picked model there for the engine to load?
function MusicModel-Ready {
    if (-not (Test-Path -LiteralPath $AceEnvFile)) { return $false }
    $dit = ''; foreach ($l in [IO.File]::ReadAllText($AceEnvFile, $Utf8) -split "`r?`n") { if ($l -match '^\s*ACESTEP_CONFIG_PATH\s*=\s*([^\s#]+)') { $dit = $Matches[1] } }
    if ($dit -notmatch '^[\w.-]{1,80}$') { return $false }
    return [bool](Get-ChildItem -LiteralPath (Join-Path $ModelDirs.music $dit) -File -Filter *.safetensors -ErrorAction SilentlyContinue | Select-Object -First 1)
}
function VoiceModel-Ready {
    if (Test-Path -LiteralPath $VoiceCfgFile) {
        $d = $null; try { $d = $LlmSer.DeserializeObject([IO.File]::ReadAllText($VoiceCfgFile, $Utf8)) } catch {}
        $dir = [string]$(if ($d -is [System.Collections.IDictionary]) { $d['dir'] })
        return [bool]($dir -match '^[\w.-]{1,80}$' -and (Get-ChildItem -LiteralPath (Join-Path $ModelDirs.voice $dir) -File -ErrorAction SilentlyContinue | Where-Object { $_.Extension -in '.safetensors', '.pt' } | Select-Object -First 1))
    }
    # Installs from before the picker: tools\setup-audio.ps1 fetched Chatterbox Turbo into the Hugging Face cache.
    $hub = if ($env:HF_HOME) { "$env:HF_HOME\hub" } else { Join-Path $env:USERPROFILE '.cache\huggingface\hub' }
    return [bool](Test-Path -LiteralPath "$hub\models--ResembleAI--chatterbox-turbo\snapshots")
}

function Handle-AudioPicker($ctx, $m, $path) {
    if ($path -eq '/gw/picker') {
        $q = [Web.HttpUtility]::ParseQueryString($ctx.Request.Url.Query); $feature = [string]$q['feature']
        if ($feature -notin 'music', 'voice') { return $false }   # gw\picker.ps1 has the rest
        if ($m -ne 'GET') { Send-Json $ctx 405 @{ error = 'method' }; return $true }
        $ok = AudioEngine-Ok $feature; $c = $AudioPickCache[$feature]
        if (-not $q['refresh'] -and $c -and ((Get-Date) - $c.at).TotalHours -lt 24) {
            $r = [ordered]@{}; foreach ($k in $c.result.Keys) { $r[$k] = $c.result[$k] }
            $r['engine'] = $ok; $r['skipped'] = [string[]]@($NorthstarCfg['skipped'] | Where-Object { $_ }); $r['cached'] = $true
            Send-Json $ctx 200 $r; return $true
        }
        $token = $null; if (Test-Path -LiteralPath $HfTokenFile) { $token = ([IO.File]::ReadAllText($HfTokenFile)).Trim() }
        $dir = $ModelDirs[$feature]
        Start-Work $AudioPickerScript @($ctx, $AudioPickerCore.ToString(), [IO.File]::ReadAllText($AudioRules, $Utf8), $feature, $Smi, [long](Get-FreeBytes $Root), $token, $AudioPickCache, $dir, $ok) | Out-Null
        return $true
    }
    if ($path -ne '/gw/picker/install-audio') { return $false }
    if ($m -ne 'POST') { Send-Json $ctx 405 @{ error = 'method' }; return $true }
    $data = Read-Json $ctx
    # Only a pick from a search in the last 24 hours, so the page can't name any other file.
    $p = $AudioPickCache.picks[[string]$data['id']]; $feature = ([string]$data['id'] -split '\|')[0]
    $c = $AudioPickCache[$feature]
    if (-not $p -or -not $c -or ((Get-Date) - $c.at).TotalHours -ge 24) { Send-Json $ctx 404 @{ error = 'That pick is out of date. Search again.' }; return $true }
    if (-not (AudioEngine-Ok $feature)) {
        Send-Json $ctx 409 @{ error = "$(if ($feature -eq 'voice') { 'Voice runs Chatterbox' } else { 'Music runs ACE-Step 1.5' }), which isn't installed on this computer yet. Add it in setup's Your computer step (or run tools\setup-audio.ps1 in the Northstar folder), then pick again." }; return $true
    }
    $lang = [string]$data['language']; $langs = @($p.languages | Where-Object { $_ })
    if ($langs.Count) { if (-not $lang) { $lang = 'en' }; if ($lang -notin $langs) { Send-Json $ctx 400 @{ error = 'Choose one of the languages listed.' }; return $true } } else { $lang = '' }
    $group = 'apick' + [guid]::NewGuid().ToString('N').Substring(0, 10); $jobs = @()
    foreach ($x in @($p.files)) {
        $full = Model-Full $feature $x.rel
        if (-not $full -or ([string]$x.path -replace '^.*/', '') -ne (Model-SafeName ([string]$x.path -replace '^.*/', ''))) { Send-Json $ctx 400 @{ error = "Bad file name: $($x.path)" }; return $true }
        if ((Test-Path -LiteralPath "$full.done") -or ((Test-Path -LiteralPath $full) -and (Get-Item -LiteralPath $full).Length -eq $x.bytes)) { continue }   # already here
        if (@($Tasks.Values | Where-Object { $_.kind -eq 'model' -and $_.status -eq 'running' -and $_.full -eq $full }).Count) { Send-Json $ctx 409 @{ error = "$($x.path) is already downloading." }; return $true }
        $jobs += @{ url = (Picker-Url $p.source $x.repo $x.rev $x.path); rel = $x.rel; name = "$($p.label): $($x.path -replace '^.*/', '')"; sha = $x.sha }
    }
    $AudioPending[$group] = @{ feature = $feature; count = $jobs.Count; pick = $p; language = $lang }
    $ids = @(foreach ($j in $jobs) { (Start-ModelDownload $feature $j.url $j.rel $j.name $j.sha @{ apicker = $group; quiet = $true }).id })
    Log "picker: $($p.label) from $($p.source) $($p.repo), $($jobs.Count) file(s) to download"
    if (-not $jobs.Count) { Finish-AudioPick $group }
    if (@($NorthstarCfg['skipped']) -contains $feature) { [void](Set-NorthstarCfg ([ordered]@{ skipped = @(@($NorthstarCfg['skipped']) | Where-Object { $_ -and [string]$_ -ne $feature }) })) }
    Send-Json $ctx 202 ([ordered]@{ group = $group; tasks = $ids; label = $p.label }); return $true
}
