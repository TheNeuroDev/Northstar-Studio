# A model picked in setup really runs on a fresh install: setup's own profile writer (gw\picker.ps1) -> mode.ps1's 'image'
# start -> the gateway's load call (gw\engines.ps1), cut out of the real files, with stand-ins for the programs.
# No desktop, no GPU, no network:   powershell -File tests\image_start_test.ps1
$ErrorActionPreference = 'Stop'
$fails = 0
function Check($name, $ok) { if ($ok) { Write-Host "  ok   $name" } else { Write-Host "  FAIL $name"; $script:fails++ } }
$desk = Join-Path (Split-Path -Parent $PSScriptRoot) 'desktop'
$tree = { param($file) [Management.Automation.Language.Parser]::ParseFile((Resolve-Path (Join-Path $desk $file)), [ref]$null, [ref]$null) }
$fn = { param($file, [string[]]$names) $a = & $tree $file; ($names | ForEach-Object { $n = $_; $a.Find({ param($x) $x -is [Management.Automation.Language.FunctionDefinitionAst] -and $x.Name -eq $n }, $true).Extent.Text }) -join "`n" }
$root = Join-Path ([IO.Path]::GetTempPath()) "northstar-image-start-$PID"; $LlmCfgDir = Join-Path $root 'config'
foreach ($d in 'config', 'sd', 'image-models\upscale_models') { New-Item -ItemType Directory -Force -Path (Join-Path $root $d) | Out-Null }
Set-Content -LiteralPath (Join-Path $root 'sd\sd-server.exe') 'x'
try {
    . ([scriptblock]::Create((& $fn 'llm-config.ps1' 'ConvertTo-OrderedTable', 'Get-ModelsCfg')))
    . ([scriptblock]::Create((& $fn 'gw\picker.ps1' 'Update-ModelsJson', 'Add-ImageProfile')))
    . ([scriptblock]::Create((& $fn 'gateway.ps1' 'Get-UiConfig')))
    . ([scriptblock]::Create((& $fn 'gw\engines.ps1' 'Start-ProfileLoad', 'Tick-Switch')))
    Add-Type -AssemblyName System.Web.Extensions, System.Net.Http
    $LlmSer = New-Object System.Web.Script.Serialization.JavaScriptSerializer; $Json = $LlmSer
    $Root = $root; $InstalledCache = @{}; $Brand = @{}; $ModelsCfg = Get-ModelsCfg; $Profiles = $ModelsCfg.profiles

    # mode.ps1: its lines from the image settings to $ImgArgs, and what 'mode.ps1 image' does.
    $mode = [IO.File]::ReadAllText((Join-Path $desk 'mode.ps1')); $a = $mode.IndexOf('$ImgExe   ='); $b = $mode.IndexOf('$VoiceDir  =')
    $image = ((& $tree 'mode.ps1').Find({ param($x) $x -is [Management.Automation.Language.SwitchStatementAst] -and @($x.Clauses | Where-Object { $_.Item1.Extent.Text -eq "'image'" }).Count -and $x.Extent.Text -match 'ImgExe' }, $true).Clauses | Where-Object { $_.Item1.Extent.Text -eq "'image'" }).Item2.Extent.Text
    $startImage = [scriptblock]::Create($mode.Substring($a, $b - $a) + "`n" + $image.Trim().Substring(1, $image.Trim().Length - 2))
    function Fail($m) { throw $m }
    function Ensure($name, $port, $check, $start) { & $check; & $start }
    function Start-Detached($cmd) { $script:Ran = $cmd }
    $run = { $script:Ran = ''; $script:Said = ''; try { & $startImage } catch { $script:Said = $_.Exception.Message } }

    & $run
    Check "a fresh install with no model at all: says so, starts nothing ($Said)" (-not $Ran -and $Said -match 'no image model yet')

    # Setup's pick, as Finish-PickerInstall writes it.
    $models = [ordered]@{ diffusion_model = 'diffusion_models/z.gguf'; llm = 'text_encoders/q.gguf'; vae = 'vae/ae.safetensors' }
    $err = Add-ImageProfile 'z-image-turbo-q4' 'Z-Image Turbo' 'z-image-turbo' $models @(4, 20, 9)
    & $run
    Check "one pick, nothing else in models.json: the image engine starts ($Said)" (-not $err -and $Ran -match 'sd-server\.exe' -and $Ran -match '--model-dir' -and $Ran -notmatch '--diffusion-model')

    # The gateway then loads the picked profile into it.
    $EngineCache = @{}; $script:Sd = 'http://sd'; function JsonBody($o) { $script:Asked = $o; $null }; function Log {}; function Engine-Ready { $true }; function Image-Profile { 'none' }
    $Http = New-Object psobject; $Http | Add-Member ScriptMethod PostAsync { param($u, $c) $script:Url = $u; $script:Answer }
    $reply = { param($code, $text) $r = New-Object Net.Http.HttpResponseMessage ([Net.HttpStatusCode]$code); $r.Content = New-Object Net.Http.StringContent $text; $t = New-Object 'Threading.Tasks.TaskCompletionSource[Net.Http.HttpResponseMessage]'; $t.SetResult($r); $t.Task }
    $Pending = @{}; $script:Answer = & $reply 200 '{"state":"ready"}'
    $new = { @{ engine = 'image'; profile = 'z-image-turbo-q4'; stage = 'wait'; started = Get-Date; task = $null; error = $null; retryAt = [DateTime]::MinValue } }
    $script:Switch = & $new; Tick-Switch; Tick-Switch
    Check 'the gateway loads the pick into the empty engine' ($Switch.stage -eq 'done' -and $Url -eq 'http://sd/sdcpp/v1/models/load' -and $Asked.recipe -eq 'z-image-turbo' -and $Asked.models.vae -eq 'vae/ae.safetensors')
    $script:Urls = @(); $Http | Add-Member -Force ScriptMethod PostAsync { param($u, $c) $script:Urls += ($u -replace '.*/'); if ($u -like '*/refresh') { $script:Answer = & $reply 200 '{}' }; $script:Answer }
    $script:Answer = & $reply 400 '{"code":"invalid_model_config","error":"unknown model or incorrect category: diffusion_model"}'; $script:Switch = & $new; Tick-Switch; Tick-Switch; $script:Switch.retryAt = [DateTime]::MinValue; Tick-Switch; Tick-Switch
    Check "a model that arrived while the image engine ran: the engine looks again, then loads it ($Urls)" ($Switch.stage -eq 'done' -and "$Urls" -eq 'load refresh load')
    $script:Answer = & $reply 404 ''; $script:Switch = & $new; Tick-Switch; Tick-Switch
    Check "an image engine without that call: says what to do ($($Switch.error))" ($Switch.stage -eq 'error' -and $Switch.error -match 'too new' -and $Switch.error -match 'install line')

    # Only an edit or a video model, only an upscaler, and an older setup's own preload line.
    Remove-Item -LiteralPath (Join-Path $LlmCfgDir 'models.json'); [void](Add-ImageProfile 'video' 'Wan' 'wan21-t2v' ([ordered]@{ diffusion_model = 'diffusion_models/w.gguf' }) @() 'video'); & $run
    Check 'only a video model: the image engine starts' ($Ran -match 'sd-server\.exe')
    Remove-Item -LiteralPath (Join-Path $LlmCfgDir 'models.json'); Set-Content -LiteralPath (Join-Path $root 'image-models\upscale_models\up.pth.done') 'x'; & $run
    Check 'only an upscaler: the image engine starts' ($Ran -match 'sd-server\.exe')
    [IO.File]::WriteAllText((Join-Path $LlmCfgDir 'models.json'), '{"preload":{"diffusion_model":"diffusion_models/mine.gguf","vae":"vae/mine.safetensors"},"profiles":{}}'); & $run
    Check 'a preload line still loads that model at start' ($Ran -match '--diffusion-model "[^"]*diffusion_models\\mine\.gguf"' -and $Ran -match '--vae "[^"]*vae\\mine\.safetensors"')
} finally { Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction SilentlyContinue }

# POST /gw/use for the image engine without a profile (Upscale asks like that): setup's profiles are never called 'turbo'.
$route = (& $tree 'gw\routes.ps1').Find({ param($x) $x -is [Management.Automation.Language.IfStatementAst] -and $x.Clauses[0].Item1.Extent.Text -match "'/gw/use'" }, $true).Extent.Text
. ([scriptblock]::Create("function Use-Gpu(`$ctx) { `$m = 'POST'; `$path = '/gw/use'; $route }"))
function Read-Json { @{ engine = 'image'; profile = ''; force = $false } }; function Send-Json($ctx, $code, $obj) { $script:Sent = @{ code = $code; error = [string]$obj.error } }
function Status { @{ engine = 'off'; ready = $false; llm = $false } }; function Start-Switch($e, $p) { $script:Started = "$e/$p" }
function Send-InstallWait { $false }; function Chat-Log {}; function Caller {}; function AgentJob-HoldsGpu { $false }; function Mesh-HoldsGpu { $false }; function Gpu-Jobs { 0 }
$script:Switch = $null; $Profiles = [ordered]@{ 'z-image-turbo-q4' = @{} }; Use-Gpu $null
Check "Upscale starts the image engine when the models came from setup ($($Sent.code) $($Sent.error))" ($Sent.code -eq 202 -and $Started -eq 'image/')
$script:Switch = $null; $Profiles = [ordered]@{ turbo = @{} }; Use-Gpu $null
Check 'an older setup with a turbo profile: as before' ($Sent.code -eq 202 -and $Started -eq 'image/turbo')
if ($fails) { Write-Host "image_start_test: $fails failed"; exit 1 } else { Write-Host 'image_start_test: all passed'; exit 0 }
