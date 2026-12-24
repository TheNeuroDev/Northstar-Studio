# Studio model picks (gw\picker.ps1): the choosing on canned Hugging Face answers, and the models.json profile a pick
# adds. No desktop, no network.   powershell -File tests\picker_test.ps1   (PowerShell 7 works too)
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
foreach ($fn in 'Add-ImageProfile', 'Profile-Key', 'Picker-Url', 'Picker-FileName') { . ([scriptblock]::Create($ast.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $fn }, $true).Extent.Text)) }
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
Check 'only image families are looked at' (-not @($r.families | Where-Object { $_.id -notin @($rules['families'] | ForEach-Object { $_['id'] }) }).Count)
$fakeCalls.Clear()
$ro = & $PickerCore $rules 'image' 12 (300 * $GB) $fake @{ family = 'z-image-turbo'; repo = 'nobody/rarely-used' } $now
Check 'Use my own: just that repo, even little-used, checked against its family' (@($ro.picks).Count -eq 1 -and $ro.picks[0].repo -eq 'nobody/rarely-used' -and -not @($fakeCalls | Where-Object { $_ -like 'search*' }).Count)
Check 'same-named files from two repos get different local names; one repo''s file keeps one name' ((Picker-FileName 'a/x' 'split_files/vae/ae.safetensors') -ne (Picker-FileName 'b/y' 'vae/ae.safetensors') -and (Picker-FileName 'a/x' 'ae.safetensors') -eq (Picker-FileName 'a/x' 'split_files/ae.safetensors') -and (Picker-FileName 'leejet/Z-Image-Turbo-GGUF' 'z_image_turbo-Q8_0.gguf') -eq 'leejet--Z-Image-Turbo-GGUF--z_image_turbo-Q8_0.gguf')
Check 'download links are pinned to the searched revision' ((Picker-Url 'huggingface' 'leejet/Z-Image-Turbo-GGUF' 'abc123' 'z_image_turbo-Q8_0.gguf') -eq 'https://huggingface.co/leejet/Z-Image-Turbo-GGUF/resolve/abc123/z_image_turbo-Q8_0.gguf' -and (Picker-Url 'modelscope' 'a/b' '' 'x y.gguf') -eq 'https://modelscope.cn/models/a/b/resolve/master/x%20y.gguf')

# ---- the profile a finished pick adds to models.json ----
$tmp = Join-Path ([IO.Path]::GetTempPath()) "ns-picker-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
New-Item -ItemType Directory $tmp | Out-Null
$LlmCfgDir = $tmp; $InstalledCache = @{ at = $now }
$LlmSer = if ($jss) { $jss } else { [pscustomobject]@{} | Add-Member -PassThru ScriptMethod DeserializeObject { param($t) $t | ConvertFrom-Json -AsHashtable } }
function Get-ModelsCfg { $d = FromJson ([IO.File]::ReadAllText((Join-Path $LlmCfgDir 'models.json'))); $t = [ordered]@{}; foreach ($k in $d['profiles'].Keys) { $t[$k] = $d['profiles'][$k] }; return @{ profiles = $t } }   # ordered, like the gateway's
try {
    [IO.File]::WriteAllText((Join-Path $tmp 'models.json'), '{ "profiles": { "mine": { "label": "Mine", "recipe": "sdxl-checkpoint", "models": { "model": "checkpoints/a.safetensors" } } }, "ui": { "picker": [["mine", "Mine", "my note"]], "defaultModel": "mine" } }')
    $Profiles = (Get-ModelsCfg).profiles
    $key = Profile-Key 'Z-Image Turbo Q4_K_M'
    $err = Add-ImageProfile $key 'Z-Image Turbo Q4_K_M' 'z-image-turbo' ([ordered]@{ diffusion_model = 'diffusion_models/z.gguf'; llm = 'text_encoders/q.gguf'; vae = 'vae/ae.safetensors' }) @(4, 20, 9)
    $d = FromJson ([IO.File]::ReadAllText((Join-Path $tmp 'models.json')))
    $rows = @($d['ui']['picker'])
    Check 'the pick is added as a profile with its recipe and files' (-not $err -and $key -eq 'z-image-turbo-q4-k-m' -and $d['profiles'][$key]['recipe'] -eq 'z-image-turbo' -and $d['profiles'][$key]['models']['vae'] -eq 'vae/ae.safetensors')
    Check 'your own profile, picker row and default stay; the new one joins the picker with its steps' ($d['profiles']['mine'] -and $rows.Count -eq 2 -and [string]$rows[0][0] -eq 'mine' -and [string]$rows[0][2] -eq 'my note' -and [string]$rows[1][0] -eq $key -and $d['ui']['defaultModel'] -eq 'mine' -and [int]$d['ui']['steps'][$key][2] -eq 9)
    $Profiles = (Get-ModelsCfg).profiles
    Check 'a second pick of the same name gets its own key' ((Profile-Key 'Z-Image Turbo Q4_K_M') -eq 'z-image-turbo-q4-k-m-2' -and (Profile-Key 'Edit') -eq 'edit-model')
    $PickerPending['pickA'] = @{ key = 'z-image-turbo-q4-k-m-2' }
    Check 'two picks of the same name downloading at once get different keys' ((Profile-Key 'Z-Image Turbo Q4_K_M') -eq 'z-image-turbo-q4-k-m-3')
    $PickerPending.Clear()
    Remove-Item (Join-Path $tmp 'models.json'); $Profiles = @{}
    $err = Add-ImageProfile 'first' 'First' 'chroma' ([ordered]@{ diffusion_model = 'diffusion_models/c.gguf' }) @(10, 50, 20)
    $d = FromJson ([IO.File]::ReadAllText((Join-Path $tmp 'models.json')))
    Check 'with no models.json yet, one is made with just that profile' (-not $err -and @($d['profiles'].Keys).Count -eq 1 -and $d['profiles']['first']['recipe'] -eq 'chroma' -and @($d['ui'].Keys) -notcontains 'picker')
    [IO.File]::WriteAllText((Join-Path $tmp 'models.json'), '{ broken')
    Check 'an unreadable models.json is left alone and says so' ((Add-ImageProfile 'x' 'X' 'chroma' @{} @()) -match "can't be read" -and [IO.File]::ReadAllText((Join-Path $tmp 'models.json')) -eq '{ broken')
} finally { Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue }
if ($fails) { "$fails failed"; exit 1 } else { 'all ok' }
