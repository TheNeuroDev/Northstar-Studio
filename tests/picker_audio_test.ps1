# Music and Voice model picks (gw\picker-audio.ps1): the choosing on canned Hugging Face answers, what a pick writes
# (ACE-Step's .env, config\music.json, config\voice.json), and what counts as a model being there. No desktop, no
# network.   powershell -File tests\picker_audio_test.ps1   (PowerShell 7 works too)
$ErrorActionPreference = 'Stop'
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
$gw = Join-Path (Join-Path $PSScriptRoot '..') 'desktop' | Join-Path -ChildPath 'gw'
$Utf8 = New-Object Text.UTF8Encoding($false)
$jss = $null; try { Add-Type -AssemblyName System.Web.Extensions; $jss = New-Object Web.Script.Serialization.JavaScriptSerializer } catch {}
function FromJson($t) { if ($jss) { return $jss.DeserializeObject($t) }; return ($t | ConvertFrom-Json -AsHashtable) }
$src = [IO.File]::ReadAllText((Join-Path $gw 'picker-audio.ps1'), $Utf8)
$ast = [Management.Automation.Language.Parser]::ParseInput($src, [ref]$null, [ref]$null)
$core = $ast.Find({ param($n) $n -is [Management.Automation.Language.AssignmentStatementAst] -and "$($n.Left)" -eq '$AudioPickerCore' }, $true)
. ([scriptblock]::Create($core.Extent.Text))
foreach ($fn in 'Set-EnvKeys', 'Save-AudioCfg', 'Use-AudioPick', 'Audio-Names', 'MusicModel-Ready', 'VoiceModel-Ready', 'AudioEngine-Ok', 'Finish-AudioPick', 'Handle-AudioPicker') { . ([scriptblock]::Create($ast.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $fn }, $true).Extent.Text)) }
$rules = FromJson ([IO.File]::ReadAllText((Join-Path $gw 'picker-audio.json'), $Utf8))
$GB = [long]1073741824
$now = [DateTime]'2026-12-24'
$none = { param($rel, $bytes) $false }

# A small fake Hugging Face, laid out like ACE-Step's: the main repo (Ace-Step1.5) holds four folders; other models are
# repos of their own under the organization's new name. ACE-Step/* answers with its new name, as a renamed org does.
$f = { param($p, $size, $oid) @{ type = 'file'; path = $p; lfs = @{ oid = $oid; size = [long]($size * $GB) } } }
$small = { param($p) @{ type = 'file'; path = $p; size = 900 } }
$fakeRepos = @{
    'ACE-Music/Ace-Step1.5' = @{ info = @{ id = 'ACE-Music/Ace-Step1.5'; sha = 'm1'; cardData = @{ license = 'mit' }; downloads = 90000; lastModified = '2026-11-01T00:00:00Z'; createdAt = '2026-01-01T00:00:00Z' }
        tree = @((& $small 'README.md'), (& $small '.gitattributes'), @{ type = 'directory'; path = 'vae' },
                 (& $f 'acestep-v15-turbo/model.safetensors' 4.7 'dt'), (& $small 'acestep-v15-turbo/config.json'), (& $f 'acestep-v15-turbo/silence_latent.pt' 0.01 'sl'),
                 (& $f 'acestep-5Hz-lm-1.7B/model.safetensors' 3.5 'l17'), (& $small 'acestep-5Hz-lm-1.7B/tokenizer.json'),
                 (& $f 'vae/diffusion_pytorch_model.safetensors' 0.3 'va'), (& $small 'vae/config.json'),
                 (& $f 'Qwen3-Embedding-0.6B/model.safetensors' 1.2 'qe'), (& $small 'Qwen3-Embedding-0.6B/config.json'),
                 (& $small 'docs/notes.md')) }
    'ACE-Music/acestep-v15-xl-turbo' = @{ info = @{ id = 'ACE-Music/acestep-v15-xl-turbo'; sha = 'x1'; cardData = @{ license = 'mit' }; downloads = 5000; lastModified = '2026-12-01T00:00:00Z'; createdAt = '2026-12-10T00:00:00Z' }
        tree = @((& $f 'model.safetensors' 9 'xt'), (& $small 'config.json'), (& $small 'README.md')) }
    'ACE-Music/acestep-v15-sft' = @{ info = @{ id = 'ACE-Music/acestep-v15-sft'; sha = 's1'; cardData = @{ license = 'mit' }; downloads = 8000 }
        tree = @((& $f 'model.safetensors' 4.7 'sf'), (& $small 'config.json')) }
    'ACE-Music/acestep-5Hz-lm-0.6B' = @{ info = @{ id = 'ACE-Music/acestep-5Hz-lm-0.6B'; sha = 'l1' }; tree = @((& $f 'model.safetensors' 1.2 'l06'), (& $small 'config.json')) }
    'ACE-Music/acestep-5Hz-lm-4B' = @{ info = @{ id = 'ACE-Music/acestep-5Hz-lm-4B'; sha = 'l4' }; tree = @((& $f 'model.safetensors' 8 'l4'), (& $small 'config.json')) }
    'ACE-Music/acestep-v15-xl-turbo-diffusers' = @{ info = @{ sha = 'd' }; tree = @((& $f 'model.safetensors' 9 'dd')) }
    'ResembleAI/chatterbox-turbo' = @{ info = @{ id = 'ResembleAI/chatterbox-turbo'; sha = 't1'; cardData = @{ license = 'mit' }; downloads = 20000 }
        tree = @((& $f 've.safetensors' 0.01 'tve'), (& $f 't3_turbo_v1.safetensors' 0.9 'tt3'), (& $f 's3gen_meanflow.safetensors' 0.5 'tsg'), (& $small 'tokenizer.json'), (& $f 'conds.pt' 0.001 'tc'), (& $small 'README.md'), (& $small 'sub/x.json')) }
    'ResembleAI/chatterbox' = @{ info = @{ id = 'ResembleAI/chatterbox'; sha = 'c1'; cardData = @{ license = 'mit' }; downloads = 90000 }
        tree = @((& $f 've.pt' 0.01 'cve'), (& $f 't3_cfg.safetensors' 2 'ct3'), (& $f 's3gen.pt' 1 'csg'), (& $small 'tokenizer.json'), (& $f 'conds.pt' 0.001 'cc'),
                 (& $f 't3_mtl23ls_v2.safetensors' 2.1 'mt3'), (& $small 'grapheme_mtl_merged_expanded_v1.json'), (& $small 'Cangjie5_TC.json')) }
}
$calls = New-Object System.Collections.ArrayList
$listing = $true
$fake = {
    param($kind, $arg, $x)
    [void]$calls.Add("$kind $arg")
    if ($kind -eq 'author') {
        if (-not $listing) { throw 'no search here' }
        if ($arg -eq 'ACE-Music') { return @(@{ id = 'ACE-Music/Ace-Step1.5' }, @{ id = 'ACE-Music/acestep-v15-xl-turbo' }, @{ id = 'ACE-Music/acestep-v15-sft' }, @{ id = 'ACE-Music/acestep-5Hz-lm-0.6B' },
                                             @{ id = 'ACE-Music/acestep-5Hz-lm-4B' }, @{ id = 'ACE-Music/acestep-v15-xl-turbo-diffusers' }, @{ id = 'ACE-Music/acestep-captioner' }, @{ id = 'ACE-Music/ACE-Music-V1-Flash' }) }
        return @()
    }
    $r = $arg -replace '^ACE-Step/', 'ACE-Music/'   # the old organization name answers as the new one
    if (-not $fakeRepos.ContainsKey($r)) { throw "not found: $arg" }
    if ($kind -eq 'info') { return $fakeRepos[$r].info }
    return $fakeRepos[$r].tree
}

# ---- Music ----
$r = & $AudioPickerCore $rules 'music' 12 (300 * $GB) $fake $none $now
$byDit = @{}; foreach ($p in $r.picks) { $byDit[$p.dit] = $p }
Check 'one pick per ACE-Step 1.5 model found: the main repo''s and newer ones from the organization''s list' ((@($r.picks).Count -eq 3) -and $byDit['acestep-v15-turbo'] -and $byDit['acestep-v15-sft'] -and $byDit['acestep-v15-xl-turbo'])
Check 'not a diffusers copy, a captioner or another engine''s model' (-not @($r.picks | Where-Object { $_.dit -match 'diffusers|captioner|Flash' }).Count)
$t = $byDit['acestep-v15-turbo']
Check 'on 12 GB Turbo gets the biggest song planner that still fits (0.6B, as ACE-Step''s own table says for 8 to 12 GB)' ($t.lm -eq 'acestep-5Hz-lm-0.6B' -and $t.fit -eq 'fits' -and $t.quant -eq 'with 0.6B song planner' -and $t.label -eq 'ACE-Step 1.5 Turbo')
$x = $byDit['acestep-v15-xl-turbo']
Check 'XL Turbo on 12 GB: too big alone, so no song planner and marked tight or big' ($x.lm -eq '' -and $x.fit -in 'tight', 'big' -and $x.label -eq 'ACE-Step 1.5 XL Turbo' -and $x.new)
$rels = @($t.files | ForEach-Object { $_.rel })
Check 'the main repo''s folders always come (ACE-Step checks for them at start); no README, docs or dot files' (($rels -contains 'acestep-v15-turbo/model.safetensors') -and ($rels -contains 'acestep-5Hz-lm-1.7B/model.safetensors') -and ($rels -contains 'vae/config.json') -and ($rels -contains 'Qwen3-Embedding-0.6B/model.safetensors') -and -not @($rels | Where-Object { $_ -match 'README|docs/|\.gitattributes' }).Count)
$s = $byDit['acestep-v15-sft']
$srels = @($s.files | ForEach-Object { $_.rel })
Check 'a model in a repo of its own lands in checkpoints\<its name>, from its own repo and revision' (($srels -contains 'acestep-v15-sft/model.safetensors') -and @($s.files | Where-Object { $_.rel -eq 'acestep-v15-sft/model.safetensors' -and $_.repo -eq 'ACE-Music/acestep-v15-sft' -and $_.rev -eq 's1' -and $_.sha -eq 'sf' }).Count -and ($srels -contains 'acestep-v15-turbo/model.safetensors'))
Check 'download size is what is still missing: the main set and the 0.6B planner' ([Math]::Abs($t.bytes - [long](4.7 * $GB) - [long](0.01 * $GB) - [long](3.5 * $GB) - [long](0.3 * $GB) - [long](1.2 * $GB) - [long](1.2 * $GB) - 900 * 5) -lt 10)
$haveMain = { param($rel, $bytes) $rel -notlike 'acestep-v15-sft/*' }
$rh = & $AudioPickerCore $rules 'music' 12 (300 * $GB) $fake $haveMain $now
$sh = @($rh.picks | Where-Object { $_.dit -eq 'acestep-v15-sft' })[0]; $th = @($rh.picks | Where-Object { $_.dit -eq 'acestep-v15-turbo' })[0]
Check 'files already on this PC are not counted again' ($th.bytes -eq 0 -and $sh.bytes -eq [long](4.7 * $GB) + 900)
$r24 = & $AudioPickerCore $rules 'music' 24 (300 * $GB) $fake $none $now
Check 'on 24 GB Turbo gets the 4B planner' ((@($r24.picks | Where-Object { $_.dit -eq 'acestep-v15-turbo' })[0]).lm -eq 'acestep-5Hz-lm-4B')
$r4 = & $AudioPickerCore $rules 'music' 4 (300 * $GB) $fake $none $now
Check 'on 4 GB no planner fits, and Turbo says so' ((@($r4.picks | Where-Object { $_.dit -eq 'acestep-v15-turbo' })[0]).quant -eq 'with no song planner')
$rd = & $AudioPickerCore $rules 'music' 12 (8 * $GB) $fake $none $now
Check 'too little free disk is flagged' (-not (@($rd.picks | Where-Object { $_.dit -eq 'acestep-v15-turbo' })[0]).disk_ok)
$listing = $false; $calls.Clear()
$rk = & $AudioPickerCore $rules 'music' 12 (300 * $GB) $fake $none $now
Check 'no organization list (ModelScope, or search down): the known names are tried instead' (@($rk.picks).Count -eq 3 -and @($calls | Where-Object { $_ -eq 'info ACE-Step/acestep-v15-base' }).Count)
$listing = $true
$noMain = { param($kind, $arg, $x) if ($kind -eq 'author') { return @() }; throw 'down' }
$rn = & $AudioPickerCore $rules 'music' 12 (300 * $GB) $noMain $none $now
Check 'no main repo: no picks, and the reason' (-not @($rn.picks).Count -and -not $rn.families[0].ok -and $rn.families[0].why)
Check 'every pick is the maker''s own, with license and a link target' (-not @($r.picks | Where-Object { -not $_.official -or $_.license -ne 'mit' -or -not $_.repo }).Count)

# ---- Voice ----
$rv = & $AudioPickerCore $rules 'voice' 12 (300 * $GB) $fake $none $now
$vt = @($rv.picks | Where-Object { $_.variant -eq 'chatterbox-turbo' })[0]; $vo = @($rv.picks | Where-Object { $_.variant -eq 'chatterbox' })[0]; $vm = @($rv.picks | Where-Object { $_.variant -eq 'chatterbox-multilingual' })[0]
Check 'three Chatterbox models: Turbo, the original, Multilingual' (@($rv.picks).Count -eq 3 -and $vt.class -eq 'turbo' -and $vo.class -eq 'original' -and $vm.class -eq 'multilingual')
Check 'each gets only the files its class reads, in its own folder' ((@($vo.files | ForEach-Object { $_.path }) -join ',') -eq 've.pt,t3_cfg.safetensors,s3gen.pt,tokenizer.json,conds.pt' -and -not @($vm.files | Where-Object { $_.path -eq 't3_cfg.safetensors' }).Count -and @($vm.files | Where-Object { $_.rel -eq 'chatterbox-multilingual/t3_mtl23ls_v2.safetensors' }).Count -and -not @($vt.files | Where-Object { $_.path -match 'README|sub/' }).Count)
Check 'Multilingual carries its languages; the others none' (@($vm.languages).Count -eq 23 -and @($vm.languages) -contains 'fr' -and -not @($vt.languages).Count)
$rvx = & $AudioPickerCore $rules 'voice' 12 (300 * $GB) { param($kind, $arg, $x) if ($arg -eq 'ResembleAI/chatterbox') { throw 'down' }; & $fake $kind $arg $x } $none $now
Check 'a repo that can''t be read: its models say why, the rest still show' (@($rvx.picks).Count -eq 1 -and @($rvx.families | Where-Object { -not $_.ok -and $_.why }).Count -eq 2)

# The page gets the picks through Windows PowerShell's JSON writer, which fails on values that came through a pipeline.
function Sends($x) { if (-not $jss) { return $true }; try { [void]$jss.Serialize($x); return $true } catch { return $false } }
$page = { param($res) @{ families = $res.families; picks = @(foreach ($p in $res.picks) { $o = [ordered]@{}; foreach ($k in $p.Keys) { if ($k -ne 'files') { $o[$k] = $p[$k] } }; $o }) } }
Check 'the Music and Voice answers can be sent to the page' ((Sends (& $page $r)) -and (Sends (& $page $r4)) -and (Sends (& $page $rv)) -and (Sends (& $page $rvx)))

# ---- what a pick writes, and what counts as there ----
$tmp = Join-Path ([IO.Path]::GetTempPath()) "ns-apick-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
New-Item -ItemType Directory "$tmp/config", "$tmp/ace/checkpoints", "$tmp/voice/models", "$tmp/hub" | Out-Null
$AceEnvFile = "$tmp/ace/.env"; $MusicCfgFile = "$tmp/config/music.json"; $VoiceCfgFile = "$tmp/config/voice.json"
$ModelDirs = @{ music = "$tmp/ace/checkpoints"; voice = "$tmp/voice/models" }
$InstalledCache = @{ at = $now }
$LlmSer = if ($jss) { $jss } else { [pscustomobject]@{} | Add-Member -PassThru ScriptMethod DeserializeObject { param($t) $t | ConvertFrom-Json -AsHashtable } }
$env:HF_HOME = $tmp
$AudioWas = @{}; $AudioCfgNames = @{ at = [DateTime]::MinValue; value = $null }
$running = @{ voice = $false; music = $false }
function Engine-Running { return $running }
try {
    $n = Audio-Names
    Check 'no pick made: no name, the page uses the engine''s own' ($n['voice'] -eq '' -and $n['music'] -eq '')
    Check 'no .env: no music model' (-not (MusicModel-Ready))
    [IO.File]::WriteAllText($AceEnvFile, "# mine`r`nACESTEP_LM_BACKEND=vllm`r`nACESTEP_CONFIG_PATH=old-one`r`nPORT=8001`r`n")
    Use-AudioPick $t ''
    $envTxt = [IO.File]::ReadAllText($AceEnvFile)
    Check 'a music pick changes only its keys in ACE-Step''s .env' ($envTxt -match '(?m)^ACESTEP_CONFIG_PATH=acestep-v15-turbo\r?$' -and $envTxt -match '(?m)^ACESTEP_LM_MODEL_PATH=acestep-5Hz-lm-0.6B\r?$' -and $envTxt -match '(?m)^ACESTEP_INIT_LLM=true\r?$' -and $envTxt -match '(?m)^ACESTEP_LM_BACKEND=vllm\r?$' -and $envTxt -match '# mine' -and $envTxt -match 'PORT=8001' -and $envTxt -notmatch 'old-one' -and ([regex]::Matches($envTxt, 'ACESTEP_CONFIG_PATH')).Count -eq 1)
    $mj = FromJson ([IO.File]::ReadAllText($MusicCfgFile))
    Check 'and saves it in config\music.json, for setup-audio.ps1 after a reinstall' ($mj['dit'] -eq 'acestep-v15-turbo' -and $mj['lm'] -eq 'acestep-5Hz-lm-0.6B' -and $InstalledCache.at -eq [DateTime]::MinValue)
    Check 'picked but its files are not there: no music model' (-not (MusicModel-Ready))
    New-Item -ItemType Directory "$tmp/ace/checkpoints/acestep-v15-turbo" | Out-Null; [IO.File]::WriteAllText("$tmp/ace/checkpoints/acestep-v15-turbo/model.safetensors", 'x')
    Check 'picked and there: a music model' (MusicModel-Ready)
    Check 'the status names the picked music model' ((Audio-Names)['music'] -eq $t.label)
    $running['music'] = $true
    Use-AudioPick $x ''
    Check 'picked while Music runs: the status names the one that still runs' ($t.label -ne $x.label -and (Audio-Names)['music'] -eq $t.label)
    $running['music'] = $false; [void](Audio-Names); $running['music'] = $true
    Check 'and the new one once Music started again' ((Audio-Names)['music'] -eq $x.label)
    $envTxt = [IO.File]::ReadAllText($AceEnvFile)
    Check 'a pick with no song planner turns it off' ($envTxt -match '(?m)^ACESTEP_INIT_LLM=false\r?$' -and $envTxt -match '(?m)^ACESTEP_LM_MODEL_PATH=\r?$')
    Check 'no voice.json and no older Chatterbox Turbo download: no voice model' (-not (VoiceModel-Ready))
    New-Item -ItemType Directory "$tmp/hub/models--ResembleAI--chatterbox-turbo/snapshots" -Force | Out-Null
    Check 'an install from before the picker (Turbo in the Hugging Face cache) still counts' (VoiceModel-Ready)
    Use-AudioPick $vm 'fr'
    $vj = FromJson ([IO.File]::ReadAllText($VoiceCfgFile))
    Check 'a voice pick writes config\voice.json for voice_server.py' ($vj['class'] -eq 'multilingual' -and $vj['dir'] -eq 'chatterbox-multilingual' -and $vj['language'] -eq 'fr' -and $vj['label'] -eq 'Chatterbox Multilingual')
    Check 'picked but its files are not there: no voice model' (-not (VoiceModel-Ready))
    New-Item -ItemType Directory "$tmp/voice/models/chatterbox-multilingual" | Out-Null; [IO.File]::WriteAllText("$tmp/voice/models/chatterbox-multilingual/s3gen.pt", 'x')
    Check 'picked and there: a voice model' (VoiceModel-Ready)
    [IO.File]::WriteAllText($VoiceCfgFile, '{ "dir": "..\\..\\x" }')
    Check 'a voice.json pointing outside its folder never counts' (-not (VoiceModel-Ready))

    # ---- the install route, with the gateway's helpers stood in ----
    $Root = "$tmp/root"; $NorthstarCfg = @{ skipped = @('music', 'image') }; $AudioPending = @{}; $Tasks = @{}
    $AudioPickCache = @{ music = @{ at = (Get-Date) }; voice = @{ at = (Get-Date) }; picks = @{} }
    foreach ($p in @($r.picks) + @($rv.picks)) { $p['source'] = 'huggingface'; $AudioPickCache.picks[$p.id] = $p }
    $sent = New-Object System.Collections.ArrayList; $dls = New-Object System.Collections.ArrayList; $script:body = $null
    function Read-Json($ctx) { return $script:body }
    function Install-Pending($k) { '' }   # gw\install.ps1: nothing is being installed
    function Send-Json($ctx, $code, $obj) { [void]$sent.Add(@{ code = $code; obj = $obj }) }
    function Log($m) {}
    function Notify { }
    function Set-NorthstarCfg($c) { foreach ($k in $c.Keys) { $NorthstarCfg[$k] = $c[$k] }; '' }
    function Model-SafeName($n) { return ((([string]$n) -replace '^.*[\\/]', '') -replace '[<>:"|?*\x00-\x1f]', '').Trim(' ', '.') }
    function Model-Full($kind, $rel) { if ($rel -match '(^|/)\.\.?(/|$)') { return $null }; return (Join-Path $ModelDirs[$kind] $rel) }
    function Picker-Url($source, $repo, $rev, $path) { "https://huggingface.co/$repo/resolve/$rev/$path" }
    function Start-ModelDownload($kind, $url, $rel, $name, $sha, $extra) { $id = "t$($dls.Count)"; [void]$dls.Add(@{ kind = $kind; url = $url; rel = $rel; sha = $sha; extra = $extra }); $Tasks[$id] = @{ kind = 'model'; status = 'running'; apicker = $extra.apicker }; return @{ id = $id } }
    $post = { param($b) $script:body = $b; $sent.Clear(); $dls.Clear(); [void](Handle-AudioPicker $null 'POST' '/gw/picker/install-audio'); $sent[0] }
    if ($jss) {
        Add-Type -AssemblyName System.Web; $keep = $NorthstarCfg; $NorthstarCfg = @{ skipped = @('image', 'edit') }; $had = $AudioPickCache['music']; $sent.Clear()
        $AudioPickCache['music'] = @{ at = (Get-Date); result = (& $page $r) }
        [void](Handle-AudioPicker @{ Request = @{ Url = [Uri]'http://x/gw/picker?feature=music' } } 'GET' '/gw/picker')
        Check 'opened again with a feature skipped: the kept answer and the skipped list still send' ($sent[0].code -eq 200 -and (@($sent[0].obj['skipped']) -join ',') -eq 'image,edit' -and (Sends $sent[0].obj))
        $NorthstarCfg = $keep; $AudioPickCache['music'] = $had; $sent.Clear()
    }
    $tid = @($r.picks | Where-Object { $_.dit -eq 'acestep-v15-turbo' })[0].id
    $a = & $post @{ id = $tid }
    Check 'no music engine on this PC: nothing downloads, and it says how to install it' ($a.code -eq 409 -and $a.obj.error -match 'setup-audio' -and -not $dls.Count)
    New-Item -ItemType Directory "$Root/audio/ace-step/.venv", "$Root/audio/voice/.venv/Scripts" -Force | Out-Null; [IO.File]::WriteAllText("$Root/audio/voice/.venv/Scripts/python.exe", '')
    $a = & $post @{ id = 'music|made-up|' }
    Check 'a pick the search did not return is refused' ($a.code -eq 404 -and -not $dls.Count)
    [IO.File]::WriteAllText("$tmp/ace/checkpoints/acestep-v15-turbo/model.safetensors", 'x')   # the wrong size: fetched again
    New-Item -ItemType Directory "$tmp/ace/checkpoints/vae" -Force | Out-Null; [IO.File]::WriteAllText("$tmp/ace/checkpoints/vae/config.json", ('x' * 900))   # same size: kept
    $a = & $post @{ id = $tid }
    $rels = @($dls | ForEach-Object { $_.rel })
    Check 'a music pick downloads what is missing into checkpoints, pinned and SHA-checked, quietly' ($a.code -eq 202 -and $dls.Count -eq 10 -and ($rels -contains 'acestep-v15-turbo/model.safetensors') -and -not ($rels -contains 'vae/config.json') -and @($dls | Where-Object { $_.kind -eq 'music' -and $_.extra.quiet -and $_.extra.apicker -eq $a.obj.group }).Count -eq 10 -and @($dls | Where-Object { $_.rel -eq 'acestep-5Hz-lm-0.6B/model.safetensors' -and $_.url -eq 'https://huggingface.co/ACE-Music/acestep-5Hz-lm-0.6B/resolve/l1/model.safetensors' -and $_.sha -eq 'l06' }).Count)
    Check 'picking a skipped feature brings its tab back' (@($NorthstarCfg.skipped) -join ',' -eq 'image')
    Remove-Item -LiteralPath $AceEnvFile -Force -ErrorAction SilentlyContinue
    foreach ($k in @($Tasks.Keys)) { if ($k -ne 't9') { $Tasks[$k].status = 'done' } }
    Finish-AudioPick $a.obj.group
    Check 'not made the model in use while a file is still downloading' (-not (Test-Path -LiteralPath $AceEnvFile))
    $Tasks['t9'].status = 'done'; Finish-AudioPick $a.obj.group
    Check 'made the model in use once every file is there' ([IO.File]::ReadAllText($AceEnvFile) -match '(?m)^ACESTEP_CONFIG_PATH=acestep-v15-turbo' -and -not $AudioPending.Count)
    $Tasks.Clear()
    $a = & $post @{ id = 'voice|chatterbox-multilingual'; language = 'xx' }
    Check 'a language the model does not speak is refused' ($a.code -eq 400 -and -not $dls.Count)
    $a = & $post @{ id = 'voice|chatterbox-multilingual' }
    Check 'Multilingual with no language given speaks English; files go to voice\models\<model>' ($a.code -eq 202 -and $AudioPending[$a.obj.group].language -eq 'en' -and -not @($dls | Where-Object { $_.kind -ne 'voice' -or $_.rel -notlike 'chatterbox-multilingual/*' }).Count)
    $Tasks.Clear(); $AudioPending.Clear()
    New-Item -ItemType Directory "$tmp/voice/models/chatterbox-turbo" -Force | Out-Null
    foreach ($x in @($vt.files)) { [IO.File]::WriteAllText("$tmp/voice/models/$($x.rel)", ''); [IO.File]::WriteAllText("$tmp/voice/models/$($x.rel).done", '') }
    $a = & $post @{ id = 'voice|chatterbox-turbo'; language = 'fr' }
    $vj = FromJson ([IO.File]::ReadAllText($VoiceCfgFile))
    Check 'everything already here: no download, it is in use at once, and a language is ignored for an English-only model' ($a.code -eq 202 -and -not $dls.Count -and $vj['class'] -eq 'turbo' -and $vj['language'] -eq '')
} finally { Remove-Item Env:\HF_HOME -ErrorAction SilentlyContinue; Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue }
if ($fails) { "$fails failed"; exit 1 } else { 'all ok' }
