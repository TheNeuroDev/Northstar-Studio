# Studio model picks (gw\picker.ps1): the choosing on canned Hugging Face answers (image, edit, upscale, video), and what a
# pick writes to models.json, read back the way the page gets it (Get-UiConfig). No desktop, no network.   powershell -File tests\picker_test.ps1   (PowerShell 7 works too)
$ErrorActionPreference = 'Stop'
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
$gw = Join-Path (Join-Path $PSScriptRoot '..') 'desktop' | Join-Path -ChildPath 'gw'
$Utf8 = New-Object Text.UTF8Encoding($false)
# JSON as dictionaries, like the gateway (JavaScriptSerializer on Windows PowerShell; -AsHashtable on PowerShell 7).
$jss = $null; try { Add-Type -AssemblyName System.Web.Extensions; $jss = New-Object Web.Script.Serialization.JavaScriptSerializer } catch {}
function FromJson($t) { if ($jss) { return $jss.DeserializeObject($t) }; return ($t | ConvertFrom-Json -AsHashtable) }
$src = [IO.File]::ReadAllText((Join-Path $gw 'picker.ps1'), $Utf8)
$ast = [Management.Automation.Language.Parser]::ParseInput($src, [ref]$null, [ref]$null)
$core = $ast.Find({ param($n) $n -is [Management.Automation.Language.AssignmentStatementAst] -and "$($n.Left)" -eq '$PickerCore' }, $true)
. ([scriptblock]::Create($core.Extent.Text))
$PickerPending = @{}
foreach ($fn in 'Update-ModelsJson', 'Add-ImageProfile', 'Set-Upscaler', 'Upscaler-File', 'Picker-Features', 'Profile-Key', 'Picker-Url', 'Picker-FileName') { . ([scriptblock]::Create($ast.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $fn }, $true).Extent.Text)) }
$gwAst = [Management.Automation.Language.Parser]::ParseInput([IO.File]::ReadAllText((Join-Path (Split-Path $gw) 'gateway.ps1'), $Utf8), [ref]$null, [ref]$null)
. ([scriptblock]::Create($gwAst.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Get-UiConfig' }, $true).Extent.Text))
$Brand = 'Test'
$rules = FromJson ([IO.File]::ReadAllText((Join-Path $gw 'picker-families.json'), $Utf8))
$GB = [long]1073741824

# A small fake Hugging Face: two Z-Image Turbo repos (one exact, one found by its base-model tag), the text encoder and
# VAE repos, a little-used upload, and nothing at all for every other family.
$now = [DateTime]'2026-12-24'
$fakeRepos = @{
    'leejet/Z-Image-Turbo-GGUF' = @{ info = @{ sha = 'abc123'; cardData = @{ license = 'apache-2.0' }; downloads = 50000; lastModified = '2026-11-01T00:00:00Z'; createdAt = '2026-01-01T00:00:00Z'; gated = $false }
        tree = @(@{ type = 'file'; path = 'z_image_turbo-Q8_0.gguf'; lfs = @{ oid = 'aa'; size = 7 * $GB } }, @{ type = 'file'; path = 'z_image_turbo-Q4_K_M.gguf'; lfs = @{ oid = 'bb'; size = 4 * $GB } },
                 @{ type = 'file'; path = 'big-00001-of-00002.gguf'; lfs = @{ oid = 'cc'; size = 9 * $GB } }, @{ type = 'file'; path = 'README.md'; size = 900 },
                 @{ type = 'file'; path = 'z_image_offset_example-lora_1.0.gguf'; lfs = @{ oid = 'ff'; size = 50000000 } }) }
    'someone/Z-Image-Turbo-Finetune-GGUF' = @{ info = @{ sha = 'def456'; cardData = @{ license = 'flux-1-dev-non-commercial-license' }; downloads = 500; lastModified = '2026-12-20T00:00:00Z'; createdAt = '2026-12-10T00:00:00Z'; gated = 'manual' }
        tree = @(@{ type = 'file'; path = 'ft-Q5_K_M.gguf'; lfs = @{ oid = 'dd'; size = 5 * $GB } }) }
    'nobody/rarely-used' = @{ info = @{ sha = 'x'; downloads = 3 }; tree = @(@{ type = 'file'; path = 'r-Q4_K_M.gguf'; lfs = @{ oid = 'ee'; size = 4 * $GB } }) }
    'unsloth/Qwen3-4B-Instruct-2507-GGUF' = @{ info = @{ sha = 'q1' }; tree = @(@{ type = 'file'; path = 'Qwen3-4B-Instruct-2507-Q8_0.gguf'; lfs = @{ oid = 'q8'; size = [long](4.3 * $GB) } },
        @{ type = 'file'; path = 'Qwen3-4B-Instruct-2507-Q4_K_M.gguf'; lfs = @{ oid = 'q4'; size = [long](2.5 * $GB) } }, @{ type = 'file'; path = 'Qwen3-4B-Instruct-2507-Q2_K.gguf'; lfs = @{ oid = 'q2'; size = [long](1.6 * $GB) } }) }
    'Comfy-Org/z_image_turbo' = @{ info = @{ sha = 'v1'; gated = $false }; tree = @(@{ type = 'file'; path = 'split_files/vae/ae.safetensors'; lfs = @{ oid = 'vae'; size = [long](0.33 * $GB) } }) }
    # Edit: FLUX.1 Kontext and its three other files. Upscale: one repo of ESRGAN weights, a 2x among them.
    'QuantStack/FLUX.1-Kontext-dev-GGUF' = @{ info = @{ sha = 'k1'; cardData = @{ license = 'other'; license_name = 'flux-1-dev-non-commercial-license' }; downloads = 90000; createdAt = '2025-06-27T00:00:00Z' }
        tree = @(@{ type = 'file'; path = 'flux1-kontext-dev-Q4_K_M.gguf'; lfs = @{ oid = 'k4'; size = [long](6.9 * $GB) } }, @{ type = 'file'; path = 'flux1-kontext-dev-Q8_0.gguf'; lfs = @{ oid = 'k8'; size = [long](12.7 * $GB) } }) }
    'comfyanonymous/flux_text_encoders' = @{ info = @{ sha = 'te' }; tree = @(@{ type = 'file'; path = 'clip_l.safetensors'; lfs = @{ oid = 'cl'; size = [long](0.25 * $GB) } },
        @{ type = 'file'; path = 't5xxl_fp16.safetensors'; lfs = @{ oid = 't16'; size = [long](9.8 * $GB) } }, @{ type = 'file'; path = 't5xxl_fp8_e4m3fn.safetensors'; lfs = @{ oid = 't8'; size = [long](4.9 * $GB) } }) }
    'ai-forever/Real-ESRGAN' = @{ info = @{ sha = 'e1'; downloads = 20000 }
        tree = @(@{ type = 'file'; path = 'RealESRGAN_x2.pth'; lfs = @{ oid = 'e2'; size = 67000000 } }, @{ type = 'file'; path = 'RealESRGAN_x4.pth'; lfs = @{ oid = 'e4'; size = 67000000 } }, @{ type = 'file'; path = 'README.md'; size = 300 }) }
    'lllyasviel/Annotators' = @{ info = @{ sha = 'an'; cardData = @{ license = 'other' } }; tree = @(@{ type = 'file'; path = 'RealESRGAN_x4plus.pth'; lfs = @{ oid = '4fa0d38905f75ac06eb49a7951b426670021be3018265fd191d2125df9d682f1'; size = 67040989 } }) }
    'Kim2091/UltraSharp' = @{ info = @{ sha = 'us'; cardData = @{ license = 'cc-by-nc-sa-4.0' } }; tree = @(@{ type = 'file'; path = '4x-UltraSharp.pth'; lfs = @{ oid = 'u4'; size = 66961958 } }) }
    'me/My-4x' = @{ info = @{ sha = 'mm' }; tree = @(@{ type = 'file'; path = 'mine_x4.safetensors'; lfs = @{ oid = 'm4'; size = 60000000 } }) }
}
$fakeCalls = New-Object System.Collections.ArrayList
$fake = {
    param($kind, $arg, $x)
    [void]$fakeCalls.Add("$kind $arg")
    if ($kind -eq 'search') {
        if ($arg -eq 'base_model:quantized:Tongyi-MAI/Z-Image-Turbo') { return @(@{ id = 'someone/Z-Image-Turbo-Finetune-GGUF'; downloads = 500 }, @{ id = 'nobody/rarely-used'; downloads = 3 }) }
        return @()
    }
    if (-not $fakeRepos.ContainsKey($arg)) { throw "not found: $arg" }
    if ($kind -eq 'info') { return $fakeRepos[$arg].info }
    return $fakeRepos[$arg].tree
}
$r = & $PickerCore $rules 'image' 12 (300 * $GB) $fake $null $now
$zt = @($r.picks | Where-Object { $_.family -eq 'z-image-turbo' })
Check 'every file the engine can load, from both repos, no split parts, READMEs or LoRAs' ($zt.Count -eq 3 -and -not @($zt | Where-Object { $_.file -match 'of-|README|lora' }).Count)
Check 'a little-used upload is left out unless you name it' (-not @($r.picks | Where-Object { $_.repo -eq 'nobody/rarely-used' }).Count)
$q8 = $zt | Where-Object { $_.file -eq 'z_image_turbo-Q8_0.gguf' }; $q4 = $zt | Where-Object { $_.file -eq 'z_image_turbo-Q4_K_M.gguf' }
Check 'on 12 GB the big main file gets the text encoder size that still fits' ($q8.fit -eq 'fits' -and ($q8.parts | Where-Object { $_.slot -eq 'llm' }).path -eq 'Qwen3-4B-Instruct-2507-Q4_K_M.gguf' -and $q8.need_gb -le 11.4)
Check 'the small main file keeps the best text encoder' (($q4.parts | Where-Object { $_.slot -eq 'llm' }).path -eq 'Qwen3-4B-Instruct-2507-Q8_0.gguf' -and ($q4.parts | Where-Object { $_.slot -eq 'vae' }).path -eq 'split_files/vae/ae.safetensors' -and -not $q4.gated)
Check 'quant, recipe, revision, SHA-256 and the makers own repo are carried' ($q8.quant -eq 'Q8_0' -and $q8.recipe -eq 'z-image-turbo' -and $q8.rev -eq 'abc123' -and $q8.sha -eq 'aa' -and $q8.official -and $q8.slot -eq 'diffusion_model')
$ft = $zt | Where-Object { $_.repo -eq 'someone/Z-Image-Turbo-Finetune-GGUF' }
Check 'a community upload: non-commercial, gated, new, not the makers own' ($ft.nc -and $ft.gated -and $ft.new -and -not $ft.official -and $ft.uploader -eq 'someone')
$open = $fakeRepos['Comfy-Org/z_image_turbo']; $fakeRepos.Remove('Comfy-Org/z_image_turbo')
$fakeRepos['black-forest-labs/FLUX.1-schnell'] = @{ info = @{ sha = 'v2'; gated = 'auto' }; tree = @(@{ type = 'file'; path = 'ae.safetensors'; lfs = @{ oid = '****'; size = [long](0.33 * $GB) } }) }
$rg = @((& $PickerCore $rules 'image' 12 (300 * $GB) $fake $null $now).picks | Where-Object { $_.repo -eq 'leejet/Z-Image-Turbo-GGUF' })[0]
Check 'a pick whose VAE needs a Hugging Face sign-in says so, and a hidden checksum is not used' ($rg.gated -and ($rg.parts | Where-Object { $_.slot -eq 'vae' }).sha -eq '')
$fakeRepos.Remove('black-forest-labs/FLUX.1-schnell'); $fakeRepos['Comfy-Org/z_image_turbo'] = $open
$r4 = & $PickerCore $rules 'image' 4 (300 * $GB) $fake $null $now
Check 'on 4 GB they are tight or too big, never fits' (-not @($r4.picks | Where-Object { $_.fit -eq 'fits' }).Count -and @($r4.picks | Where-Object { $_.fit -eq 'big' }).Count)
$rd = & $PickerCore $rules 'image' 12 (6 * $GB) $fake $null $now
Check 'too little free disk is flagged' (-not @($rd.picks | Where-Object { $_.file -eq 'z_image_turbo-Q8_0.gguf' }).disk_ok)
$fz = @($r.families | Where-Object { $_.id -eq 'flux2-klein-4b' })[0]
Check 'a family whose files are not found says why' (-not $fz.ok -and $fz.why)
Check 'only image families are looked at' (-not @($r.families | Where-Object { $_.id -notin @($rules['families'] | Where-Object { $_['feature'] -eq 'image' } | ForEach-Object { $_['id'] }) }).Count)
$fakeCalls.Clear()
$ro = & $PickerCore $rules 'image' 12 (300 * $GB) $fake @{ family = 'z-image-turbo'; repo = 'nobody/rarely-used' } $now
Check 'Use my own: just that repo, even little-used, checked against its family' (@($ro.picks).Count -eq 1 -and $ro.picks[0].repo -eq 'nobody/rarely-used' -and -not @($fakeCalls | Where-Object { $_ -like 'search*' }).Count)
Check 'same-named files from two repos get different local names; one repo''s file keeps one name' ((Picker-FileName 'a/x' 'split_files/vae/ae.safetensors') -ne (Picker-FileName 'b/y' 'vae/ae.safetensors') -and (Picker-FileName 'a/x' 'ae.safetensors') -eq (Picker-FileName 'a/x' 'split_files/ae.safetensors') -and (Picker-FileName 'leejet/Z-Image-Turbo-GGUF' 'z_image_turbo-Q8_0.gguf') -eq 'leejet--Z-Image-Turbo-GGUF--z_image_turbo-Q8_0.gguf')
Check 'download links are pinned to the searched revision' ((Picker-Url 'huggingface' 'leejet/Z-Image-Turbo-GGUF' 'abc123' 'z_image_turbo-Q8_0.gguf') -eq 'https://huggingface.co/leejet/Z-Image-Turbo-GGUF/resolve/abc123/z_image_turbo-Q8_0.gguf' -and (Picker-Url 'modelscope' 'a/b' '' 'x y.gguf') -eq 'https://modelscope.cn/models/a/b/resolve/master/x%20y.gguf')

# "not" in the rules: what files may not match (the engine room's patterns have no look-ahead).
$fakeRepos['stabilityai/stable-diffusion-xl-base-1.0'] = @{ info = @{ sha = 'x1'; downloads = 900000 }; tree = @(@{ type = 'file'; path = 'sd_xl_base_1.0.safetensors'; size = 7 * $GB }, @{ type = 'file'; path = 'sd_xl_refiner.safetensors'; size = 6 * $GB }, @{ type = 'file'; path = 'unet/diffusion_pytorch_model.safetensors'; size = 5 * $GB }) }
$xl = @((& $PickerCore $rules 'image' 12 (300 * $GB) $fake $null $now).picks | Where-Object { $_.family -eq 'sdxl' })
Check 'SDXL: the refiner and the loose parts are left out, and it carries its guidance' ($xl.Count -eq 1 -and $xl[0].file -eq 'sd_xl_base_1.0.safetensors' -and [double]$xl[0].cfg -eq 5)

# ---- Edit and Upscale: the same search, their own families ----
$fakeRepos['unsloth/Qwen-Image-Edit-2511-GGUF'] = @{ info = @{ sha = 'q2' }; tree = @(@{ type = 'file'; path = 'qwen-image-edit-2511-Q4_K_M.gguf'; size = 13 * $GB }, @{ type = 'file'; path = 'Qwen2.5-VL-7B-Instruct-mmproj.gguf'; size = $GB }) }
$fakeRepos['mradermacher/Qwen2.5-VL-7B-Instruct-GGUF'] = @{ info = @{ sha = 'q3' }; tree = @(@{ type = 'file'; path = 'Qwen2.5-VL-7B-Instruct.Q4_K_M.gguf'; size = 4 * $GB }, @{ type = 'file'; path = 'Qwen2.5-VL-7B-Instruct.mmproj-f16.gguf'; size = $GB }) }
$fakeRepos['Comfy-Org/Qwen-Image_ComfyUI'] = @{ info = @{ sha = 'q4' }; tree = @(@{ type = 'file'; path = 'split_files/vae/qwen_image_vae.safetensors'; size = 250000000 }) }
$qe = @((& $PickerCore $rules 'edit' 24 (300 * $GB) $fake $null $now).picks | Where-Object { $_.family -eq 'qwen-image-edit-2511' })
Check 'Qwen Image Edit is offered: it is no text encoder, though Qwen is one' ($qe.Count -eq 1 -and $qe[0].file -eq 'qwen-image-edit-2511-Q4_K_M.gguf')
$re = & $PickerCore $rules 'edit' 24 (300 * $GB) $fake $null $now
$editIds = @($rules['families'] | Where-Object { $_['feature'] -eq 'edit' } | ForEach-Object { $_['id'] })
Check 'edit looks only at edit families, and has several' ($editIds.Count -ge 3 -and -not @($re.families | Where-Object { $_.id -notin $editIds }).Count -and -not @($re.picks | Where-Object { $_.feature -ne 'edit' }).Count)
$k4 = @($re.picks | Where-Object { $_.file -eq 'flux1-kontext-dev-Q4_K_M.gguf' })[0]
Check 'a Kontext pick carries all three other files and its recipe' ($k4 -and $k4.recipe -eq 'flux1-kontext' -and (@($k4.parts | ForEach-Object { $_.slot }) -join ',') -eq 'clip_l,t5xxl,vae')
Check 'on 24 GB the small Kontext keeps the full T5, the big one gets the smaller T5' ((($k4.parts | Where-Object { $_.slot -eq 't5xxl' }).path -eq 't5xxl_fp16.safetensors') -and ((@($re.picks | Where-Object { $_.file -eq 'flux1-kontext-dev-Q8_0.gguf' })[0].parts | Where-Object { $_.slot -eq 't5xxl' }).path -eq 't5xxl_fp8_e4m3fn.safetensors'))
Check 'a license named in license_name (license: other) is shown and flagged non-commercial' ($k4.nc -and $k4.license -match 'non-commercial')
$ru = & $PickerCore $rules 'upscale' 8 (300 * $GB) $fake $null $now
$up = @{}; foreach ($x in @($ru.picks)) { $up[$x.file] = $x }; $x4 = $up['RealESRGAN_x4plus.pth']
Check 'upscale: the makers'' own files first, in the rules'' order, then the 4x files of the other sources' ((@($ru.picks | ForEach-Object { $_.file }) -join ',') -eq 'RealESRGAN_x4plus.pth,4xNomos2_hq_mosr.pth,RealESRGAN_x4plus_anime_6B.pth,RealESRGAN_x4.pth,4x-UltraSharp.pth')
Check 'each named after its file, nothing else to download' ($x4.label -eq 'RealESRGAN_x4plus' -and $x4.feature -eq 'upscale' -and @($x4.parts).Count -eq 0 -and $x4.folder -eq 'upscale_models' -and $x4.fit -eq 'fits')
Check 'a copy of the maker''s file at another uploader is listed once, from its maker' (@($ru.picks | Where-Object { $_.file -eq 'RealESRGAN_x4plus.pth' }).Count -eq 1 -and $x4.repo -eq 'xinntao/Real-ESRGAN' -and $x4.source -eq 'github')
Check 'every license is said: its name, non-commercial, or none stated' ($x4.license -eq 'bsd-3-clause' -and -not $x4.nc -and $up['4x-UltraSharp.pth'].nc -and -not $up['RealESRGAN_x4.pth'].license -and -not $up['RealESRGAN_x4.pth'].nc)
Check 'a release is fetched from its own page on GitHub, and checked' ((Picker-Url $x4.source $x4.repo $x4.rev $x4.file) -eq 'https://github.com/xinntao/Real-ESRGAN/releases/download/v0.1.0/RealESRGAN_x4plus.pth' -and $x4.sha -match '^[0-9a-f]{64}$' -and $x4.bytes -eq 67040989)
$mo = $up['4xNomos2_hq_mosr.pth']
Check 'each needs its own memory, so the fit check can choose' ($x4.need_gb -eq 1.1 -and $mo.need_gb -eq 0.7 -and (@((& $PickerCore $rules 'upscale' 1 (300 * $GB) $fake $null $now).picks | Where-Object { $_.fit -eq 'fits' } | ForEach-Object { $_.file }) -join ',') -eq '4xNomos2_hq_mosr.pth')
Check 'the light ones say what they are for' ($mo.about -match 'photos' -and $up['RealESRGAN_x4plus_anime_6B.pth'].about -match 'drawings' -and $up['RealESRGAN_x4plus_anime_6B.pth'].rev -eq 'v0.2.2.4')
$ro = & $PickerCore $rules 'upscale' 8 (300 * $GB) $fake @{ repo = 'me/My-4x'; family = 'esrgan-4x' } $now
Check 'Use my own shows only what is on that page' (@($ro.picks).Count -eq 1 -and $ro.picks[0].file -eq 'mine_x4.safetensors')
$rh = & $PickerCore $rules 'upscale' 8 (300 * $GB) { param($k, $a, $x) throw 'HTTP 503' } $null $now
Check 'the makers'' files are there also when the other sources don''t answer' (@($rh.picks).Count -eq 3 -and $rh.families[0].ok)
Check 'upscale repos that are not there are skipped, not an error' (@($ru.families).Count -eq 1 -and $ru.families[0].ok)
# ---- a repack has its original's license, also when its own page states none (FLUX.2 Klein 9B's does) ----
$big = 'black-forest-labs/FLUX.2-klein-9B'; $mkl = { param($p, $g) @{ type = 'file'; path = $p; lfs = @{ oid = "sha-$p"; size = [long]($g * $GB) } } }
$fakeRepos[$big] = @{ info = @{ sha = 'o'; gated = 'auto'; cardData = @{ license = 'other'; license_name = 'flux-non-commercial-license' } }; tree = @() }
$fakeRepos['leejet/FLUX.2-klein-9B-GGUF'] = @{ info = @{ sha = 'n9'; downloads = 9000; cardData = @{ base_model = @($big) }; tags = @('gguf', "base_model:$big", "base_model:quantized:$big") }; tree = @((& $mkl 'flux-2-klein-9b-Q4_0.gguf' 5.2)) }
$fakeRepos['unsloth/Qwen3-8B-GGUF'] = @{ info = @{ sha = 'q' }; tree = @((& $mkl 'Qwen3-8B-Q4_K_M.gguf' 4.7)) }
$fakeRepos['Comfy-Org/flux2-klein-9B'] = @{ info = @{ sha = 'v' }; tree = @((& $mkl 'split_files/vae/flux2-vae.safetensors' 0.3)) }
$k9 = { @((& $PickerCore $rules 'image' 24 (300 * $GB) $fake $null $now).picks | Where-Object { $_.repo -eq 'leejet/FLUX.2-klein-9B-GGUF' })[0] }
$fakeCalls.Clear(); $p9 = & $k9
Check 'a repack without a license shows its original''s, and is tagged non-commercial' ($p9.nc -and $p9.license -eq 'flux-non-commercial-license')
Check 'the original is asked once' (@($fakeCalls | Where-Object { $_ -eq "info $big" }).Count -eq 1)
$fakeRepos['leejet/FLUX.2-klein-9B-GGUF'].info['tags'] = @(); $p9 = & $k9
Check 'also when it does not say what it is a repack of (ModelScope never does)' ($p9.nc -and $p9.license -eq 'flux-non-commercial-license')
$fakeRepos['leejet/FLUX.2-klein-9B-GGUF'].info['tags'] = @("base_model:quantized:$big"); $fakeRepos['leejet/FLUX.2-klein-9B-GGUF'].info['cardData'] = @{ license = 'apache-2.0' }; $p9 = & $k9
Check 'a repack that states a freer license than its original does not get it' ($p9.nc -and $p9.license -eq 'flux-non-commercial-license')
$fakeRepos['leejet/FLUX.2-klein-9B-GGUF'].info['cardData'] = @{}; $fakeRepos.Remove($big); $p9 = & $k9
Check 'an original that can''t be read leaves the license open, and the pick stays' ($p9 -and -not $p9.nc -and -not $p9.license)
Check 'a license of its own stays when the original is not known' ($q8.license -eq 'apache-2.0' -and -not $q8.nc)
Check 'no rating from anyone is kept or sent' (-not @($rules['families'] | Where-Object { $_.ContainsKey('score') }).Count -and -not $r.families[0].Contains('score'))

# ---- video: Wan 2.2 TI2V 5B, Wan 2.1 T2V 1.3B and the Wan 2.2 A14B pair (low-noise file + its high-noise twin) ----
$mk = { param($p, $g) @{ type = 'file'; path = $p; lfs = @{ oid = "sha-$p"; size = [long]($g * $GB) } } }
$fakeRepos['QuantStack/Wan2.2-TI2V-5B-GGUF'] = @{ info = @{ sha = 't1'; cardData = @{ license = 'apache-2.0' }; downloads = 9000 }
    tree = @((& $mk 'Wan2.2-TI2V-5B-Q8_0.gguf' 5.4), (& $mk 'Wan2.2-TI2V-5B-Q4_K_M.gguf' 3.43), (& $mk 'VAE/Wan2.2_VAE.safetensors' 1.4)) }
$fakeRepos['city96/umt5-xxl-encoder-gguf'] = @{ info = @{ sha = 'u1' }; tree = @((& $mk 'umt5-xxl-encoder-Q8_0.gguf' 6.04), (& $mk 'umt5-xxl-encoder-Q6_K.gguf' 4.67), (& $mk 'umt5-xxl-encoder-Q4_K_M.gguf' 3.66), (& $mk 'umt5-xxl-encoder-F16.gguf' 11.4)) }
$fakeRepos['Comfy-Org/Wan_2.2_ComfyUI_Repackaged'] = @{ info = @{ sha = 'c2' }; tree = @((& $mk 'split_files/vae/wan2.2_vae.safetensors' 1.41)) }
$fakeRepos['Comfy-Org/Wan_2.1_ComfyUI_repackaged'] = @{ info = @{ sha = 'c1'; cardData = @{ license = 'apache-2.0' }; downloads = 9000 }
    tree = @((& $mk 'split_files/vae/wan_2.1_vae.safetensors' 0.25), (& $mk 'split_files/diffusion_models/wan2.1_t2v_1.3B_fp16.safetensors' 2.84), (& $mk 'split_files/diffusion_models/wan2.1_t2v_14B_fp16.safetensors' 28.6)) }
$fakeRepos['QuantStack/Wan2.2-T2V-A14B-GGUF'] = @{ info = @{ sha = 'a1'; cardData = @{ license = 'apache-2.0' }; downloads = 9000 }
    tree = @((& $mk 'LowNoise/Wan2.2-T2V-A14B-LowNoise-Q4_K_M.gguf' 9.65), (& $mk 'HighNoise/Wan2.2-T2V-A14B-HighNoise-Q4_K_M.gguf' 9.65), (& $mk 'LowNoise/Wan2.2-T2V-A14B-LowNoise-Q8_0.gguf' 15.4)) }
$rv = & $PickerCore $rules 'video' 16 (300 * $GB) $fake $null $now
Check 'video: only video families are looked at' (@($rv.families).Count -eq 4 -and -not @($rv.families | Where-Object { $_.id -like 'z-image*' -or $_.id -eq 'sdxl' }).Count -and -not @($rv.picks | Where-Object { $_.feature -ne 'video' }).Count)
$ti = @($rv.picks | Where-Object { $_.family -eq 'wan22-ti2v-5b' })
$ti4 = $ti | Where-Object { $_.quant -eq 'Q4_K_M' }
Check 'video: TI2V 5B offers each GGUF, never the VAE inside the repo' ($ti.Count -eq 2 -and -not @($ti | Where-Object { $_.file -like 'VAE/*' }).Count)
Check 'video: TI2V 5B brings UMT5 and the Wan 2.2 VAE, fits 16 GB with the best UMT5' ($ti4.recipe -eq 'wan22-ti2v-5b' -and $ti4.fit -eq 'fits' -and ($ti4.parts | Where-Object { $_.slot -eq 't5xxl' }).path -eq 'umt5-xxl-encoder-Q8_0.gguf' -and ($ti4.parts | Where-Object { $_.slot -eq 'vae' }).path -eq 'split_files/vae/wan2.2_vae.safetensors')
Check 'video: a pick carries what the Video tab sends it (24 fps, text or image)' ([int]$ti4.video['fps'] -eq 24 -and [string]$ti4.video['inputs'] -eq 'both' -and $ti4.feature -eq 'video')
$sm = @($rv.picks | Where-Object { $_.family -eq 'wan21-t2v-1-3b' })
Check 'video: Wan 2.1 1.3B is the 1.3B file only, with the Wan 2.1 VAE, prompt only at 16 fps' ($sm.Count -eq 1 -and $sm[0].file -like '*1.3B_fp16*' -and ($sm[0].parts | Where-Object { $_.slot -eq 'vae' }).path -like '*wan_2.1_vae*' -and [string]$sm[0].video['inputs'] -eq 'text' -and [int]$sm[0].video['fps'] -eq 16)
$a14 = @($rv.picks | Where-Object { $_.family -eq 'wan22-t2v-a14b' })
$hi = if ($a14.Count) { $a14[0].parts | Where-Object { $_.slot -eq 'high_noise_diffusion_model' } } else { $null }
Check 'video: A14B pairs each low-noise file with its high-noise twin; one with no twin is left out' ($a14.Count -eq 1 -and $a14[0].quant -eq 'Q4_K_M' -and $hi.path -eq 'HighNoise/Wan2.2-T2V-A14B-HighNoise-Q4_K_M.gguf' -and $hi.repo -eq 'QuantStack/Wan2.2-T2V-A14B-GGUF' -and $hi.sha)
Check 'video: the two experts take turns, so the download counts both and GPU memory only one' ($a14.Count -and $a14[0].bytes / $GB -gt 22 -and $a14[0].need_gb -lt 19.5 -and $a14[0].fit -eq 'tight')
$iv = @($rv.families | Where-Object { $_.id -eq 'wan22-i2v-a14b' })[0]
Check 'video: a family with nothing found says why' (-not $iv.ok -and $iv.why)

# ---- the profile a finished pick adds to models.json ----
$tmp = Join-Path ([IO.Path]::GetTempPath()) "ns-picker-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
New-Item -ItemType Directory $tmp | Out-Null
$LlmCfgDir = $tmp; $InstalledCache = @{ at = $now }
$LlmSer = if ($jss) { $jss } else { [pscustomobject]@{} | Add-Member -PassThru ScriptMethod DeserializeObject { param($t) $t | ConvertFrom-Json -AsHashtable } }
function Get-ModelsCfg {   # ordered, like the gateway's
    $d = FromJson ([IO.File]::ReadAllText((Join-Path $LlmCfgDir 'models.json'))); $t = [ordered]@{}; foreach ($k in $d['profiles'].Keys) { $t[$k] = $d['profiles'][$k] }; $ui = $null
    if ($d['ui']) { $ui = [ordered]@{}; foreach ($k in $d['ui'].Keys) { $ui[$k] = $d['ui'][$k] } }   # like ConvertTo-OrderedTable
    return @{ profiles = $t; ui = $ui }
}
try {
    [IO.File]::WriteAllText((Join-Path $tmp 'models.json'), '{ "profiles": { "mine": { "label": "Mine", "recipe": "sdxl-checkpoint", "models": { "model": "checkpoints/a.safetensors" } } }, "ui": { "picker": [["mine", "Mine", "my note"]], "defaultModel": "mine" } }')
    $Profiles = (Get-ModelsCfg).profiles
    $key = Profile-Key 'Z-Image Turbo Q4_K_M'
    $err = Add-ImageProfile $key 'Z-Image Turbo Q4_K_M' 'z-image-turbo' ([ordered]@{ diffusion_model = 'diffusion_models/z.gguf'; llm = 'text_encoders/q.gguf'; vae = 'vae/ae.safetensors' }) @(4, 20, 9)
    $d = FromJson ([IO.File]::ReadAllText((Join-Path $tmp 'models.json')))
    $rows = @($d['ui']['picker'])
    Check 'the pick is added as a profile with its recipe and files' (-not $err -and $key -eq 'z-image-turbo-q4-k-m' -and $d['profiles'][$key]['recipe'] -eq 'z-image-turbo' -and $d['profiles'][$key]['models']['vae'] -eq 'vae/ae.safetensors')
    Check 'your own profile, picker row and default stay; the new one joins the picker with its steps' ($d['profiles']['mine'] -and $rows.Count -eq 2 -and [string]$rows[0][0] -eq 'mine' -and [string]$rows[0][2] -eq 'my note' -and [string]$rows[1][0] -eq $key -and $d['ui']['defaultModel'] -eq 'mine' -and [int]$d['ui']['steps'][$key][2] -eq 9)
    [void](Add-ImageProfile 'xl' 'XL' 'sdxl-checkpoint' ([ordered]@{ model = 'checkpoints/x.safetensors' }) @(10, 50, 25) 'image' $null 5)
    $d2 = FromJson ([IO.File]::ReadAllText((Join-Path $tmp 'models.json')))
    Check 'a model that needs more guidance than 1 gets it where the page looks; a fast one gets none' ([double]$d2['ui']['sampler']['xl']['guidance']['txt_cfg'] -eq 5 -and @($d2['ui']['sampler'].Keys).Count -eq 1)
    $Profiles = (Get-ModelsCfg).profiles
    Check 'a second pick of the same name gets its own key' ((Profile-Key 'Z-Image Turbo Q4_K_M') -eq 'z-image-turbo-q4-k-m-2' -and (Profile-Key 'Edit') -eq 'edit-model')
    $PickerPending['pickA'] = @{ key = 'z-image-turbo-q4-k-m-2' }
    Check 'two picks of the same name downloading at once get different keys' ((Profile-Key 'Z-Image Turbo Q4_K_M') -eq 'z-image-turbo-q4-k-m-3')
    $PickerPending.Clear()
    Remove-Item (Join-Path $tmp 'models.json'); $Profiles = @{}
    $err = Add-ImageProfile 'first' 'First' 'chroma' ([ordered]@{ diffusion_model = 'diffusion_models/c.gguf' }) @(10, 50, 20)
    $d = FromJson ([IO.File]::ReadAllText((Join-Path $tmp 'models.json')))
    Check 'with no models.json yet, one is made with just that profile' (-not $err -and @($d['profiles'].Keys).Count -eq 1 -and $d['profiles']['first']['recipe'] -eq 'chroma' -and @($d['ui'].Keys) -notcontains 'picker')
    # An edit pick: its own profile, marked edit, out of the image picker, and the one Edit runs on.
    $ModelsCfg = Get-ModelsCfg; $Profiles = $ModelsCfg.profiles
    $err = Add-ImageProfile 'img2' 'Image Two' 'chroma' ([ordered]@{ diffusion_model = 'diffusion_models/i2.gguf' }) @(10, 50, 20)
    $err2 = Add-ImageProfile 'flux-1-kontext-q4-k-m' 'FLUX.1 Kontext Q4_K_M' 'flux1-kontext' ([ordered]@{ diffusion_model = 'diffusion_models/k.gguf'; clip_l = 'text_encoders/clip_l.safetensors'; t5xxl = 'text_encoders/t5.safetensors'; vae = 'vae/ae.safetensors' }) @(10, 40, 24) 'edit'
    $d = FromJson ([IO.File]::ReadAllText((Join-Path $tmp 'models.json')))
    Check 'an edit pick is a profile marked edit and becomes the Edit model' (-not $err -and -not $err2 -and $d['profiles']['flux-1-kontext-q4-k-m']['feature'] -eq 'edit' -and $d['ui']['editProfile'] -eq 'flux-1-kontext-q4-k-m' -and [int]$d['ui']['steps']['flux-1-kontext-q4-k-m'][2] -eq 24 -and @($d['profiles']['img2'].Keys) -notcontains 'feature')
    Check 'models.json is reloaded after a pick, so Installed follows the new Edit model' ($EditProfile -eq 'flux-1-kontext-q4-k-m' -and $Profiles.Contains('flux-1-kontext-q4-k-m'))
    $u = Get-UiConfig
    Check 'the page: edit models stay out of the image picker and list for Edit' (((& { foreach ($row in $u.picker) { [string]$row[0] } }) -join ',') -eq 'first,img2' -and $u.editModels.Count -eq 1 -and [string]$u.editModels[0][0] -eq 'flux-1-kontext-q4-k-m' -and $u.editProfile -eq 'flux-1-kontext-q4-k-m' -and $u.labels['edit'] -eq 'FLUX.1 Kontext Q4_K_M')
    [void](Add-ImageProfile 'klein-edit' 'FLUX.2 Klein 4B Q8_0' 'flux2-klein-4b' ([ordered]@{ diffusion_model = 'diffusion_models/kl.gguf' }) @(2, 12, 4) 'edit')
    $u = Get-UiConfig
    Check 'a second edit pick: both listed for the switch, the newest is in use' ($u.editModels.Count -eq 2 -and $u.editProfile -eq 'klein-edit' -and $u.picker.Count -eq 2)
    $err = Set-Upscaler 'RealESRGAN_x4'
    $d = FromJson ([IO.File]::ReadAllText((Join-Path $tmp 'models.json')))
    Check 'an upscale pick names the upscaler and keeps the rest' (-not $err -and $d['ui']['upscaler'] -eq 'RealESRGAN_x4' -and (Get-UiConfig).upscaler -eq 'RealESRGAN_x4' -and $d['profiles']['img2'] -and $d['ui']['editProfile'] -eq 'klein-edit')
    # Which upscaler file Upscale sends: the picked one once it has finished, else the first finished one there.
    $Root = $tmp; $ud = Join-Path $tmp 'image-models/upscale_models'; New-Item -ItemType Directory -Force $ud | Out-Null
    $none = Upscaler-File
    foreach ($n in 'RealESRGAN_x4plus.pth', 'RealESRGAN_x4.pth') { [IO.File]::WriteAllText((Join-Path $ud $n), 'w'); [IO.File]::WriteAllText((Join-Path $ud "$n.done"), '') }
    [IO.File]::WriteAllText((Join-Path $ud 'Half_x4.pth'), 'w')   # still downloading: no .done
    [void](Set-Upscaler 'RealESRGAN_x4plus'); $picked = Upscaler-File; [void](Set-Upscaler 'Half_x4'); $half = Upscaler-File
    Check 'Upscale uses the picked upscaler, or the first finished one; none gives empty' ($none -eq '' -and (Split-Path -Leaf $picked) -eq 'RealESRGAN_x4plus.pth' -and (Split-Path -Leaf $half) -eq 'RealESRGAN_x4.pth')
    $Json = if ($jss) { $jss } else { $LlmSer }; $PickerRules = Join-Path $gw 'picker-families.json'
    Check 'the features setup can search are the ones the rules file has' (((Picker-Features) -join ',') -eq 'image,edit,upscale,video')
    # A video pick: the profile named video, with what the Video tab sends it, and no image picker row.
    [IO.File]::WriteAllText((Join-Path $tmp 'models.json'), '{ "profiles": { "mine": { "label": "Mine", "recipe": "sdxl-checkpoint", "models": { "model": "checkpoints/a.safetensors" } }, "video": { "label": "Old video", "recipe": "wan22-ti2v-5b", "models": {} } }, "ui": { "picker": [["mine", "Mine", ""]] } }')
    $err = Add-ImageProfile 'video' 'Wan 2.1 T2V 1.3B' 'wan21-t2v' ([ordered]@{ diffusion_model = 'diffusion_models/w.safetensors'; t5xxl = 'text_encoders/u.gguf'; vae = 'vae/v.safetensors' }) @() 'video' ([ordered]@{ video = $sm[0].video })
    $d = FromJson ([IO.File]::ReadAllText((Join-Path $tmp 'models.json')))
    Check 'a video pick replaces the video profile, keeps its fps and inputs, adds no picker row' (-not $err -and $d['profiles']['video']['recipe'] -eq 'wan21-t2v' -and [int]$d['profiles']['video']['video']['fps'] -eq 16 -and [string]$d['profiles']['video']['video']['inputs'] -eq 'text' -and @($d['ui']['picker']).Count -ge 1 -and -not @($d['ui']['picker'] | Where-Object { $_ -is [array] -and [string]$_[0] -eq 'video' }).Count -and $d['profiles']['mine'])
    [IO.File]::WriteAllText((Join-Path $tmp 'models.json'), '{ broken')
    Check 'an unreadable models.json is left alone and says so' ((Add-ImageProfile 'x' 'X' 'chroma' @{} @()) -match "can't be read" -and [IO.File]::ReadAllText((Join-Path $tmp 'models.json')) -eq '{ broken')
} finally { Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue }
if ($fails) { "$fails failed"; exit 1 } else { 'all ok' }
