# POST /gw/use never stops a running job by itself: the real route (cut out of gw\routes.ps1) and the real Gpu-Jobs
# (gw\tasks.ps1), with stand-ins for the engines. No desktop, no GPU:   powershell -File tests\gpu_busy_test.ps1
$ErrorActionPreference = 'Stop'
$fails = 0
function Check($name, $ok) { if ($ok) { Write-Host "  ok   $name" } else { Write-Host "  FAIL $name"; $script:fails++ } }
$gw = Join-Path (Split-Path -Parent $PSScriptRoot) 'desktop\gw'
$cut = { param($file, $find) $a = [System.Management.Automation.Language.Parser]::ParseFile((Resolve-Path (Join-Path $gw $file)), [ref]$null, [ref]$null); $a.Find($find, $true).Extent.Text }
. ([scriptblock]::Create((& $cut 'tasks.ps1' { param($x) $x -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $x.Name -eq 'Gpu-Jobs' })))
$route = & $cut 'routes.ps1' { param($x) $x -is [System.Management.Automation.Language.IfStatementAst] -and $x.Clauses[0].Item1.Extent.Text -match "'/gw/use'" }
. ([scriptblock]::Create("function Use-Gpu(`$ctx) { `$m = 'POST'; `$path = '/gw/use'; $route }"))
function Read-Json { $script:Body }
function Send-Json($ctx, $code, $obj) { $script:Sent = @{ code = $code; error = [string]$obj.error } }
function Status { $script:St }
function Start-Switch($e, $p) { $script:Started = $e }
function Send-InstallWait { $false } ; function Chat-Log {} ; function Caller {} ; function Log {} ; function Vc-OwnModel { $false } ; function Test-CodeApplying { $false }
function AgentJob-HoldsGpu { $false } ; function Mesh-HoldsGpu { $false } ; function Engine-Ready { $true }
function Get-LlmCfg($role) { $role } ; function Get-LlmSig($c) { if ($script:SameModel) { 'one' } else { $c } } ; function Get-LlmState { @{ sig = $script:Loaded; oc = 'one' } } ; function Set-LlmRole {}
$EngineCache = @{}; $Profiles = [ordered]@{ turbo = @{}; video = @{} }
$pic = @{ status = 'generating' }; $song = @{ status = 'running'; kind = 'music' }; $clip = @{ status = 'running'; kind = 'clip' }
# what runs now | jobs of the image engine | tasks | asked for | force | expected: '' = it switches, else the 409
$cases = @(
    @('a picture is made: Voice waits', 'image', @($pic), @(), 'voice', $false, 'media-busy'),
    @('a picture is made: Music waits', 'image', @($pic), @(), 'music', $false, 'media-busy'),
    @('a picture is made: Chat asks', 'image', @($pic), @(), 'llm', $false, 'media-busy'),
    @('Run now instead: Voice takes the GPU', 'image', @($pic), @(), 'voice', $true, ''),
    @('a song is made: Image waits', 'music', @(), @($song), 'image', $false, 'media-busy'),
    @('a clip is cut with Chat''s model: Code, another model, waits', 'llm', @(), @($clip), 'code', $false, 'media-busy'),
    @('the picture is done: Voice starts', 'image', @(@{ status = 'completed' }), @(@{ status = 'done'; kind = 'upscale' }), 'voice', $false, ''),
    @('only a download and an import run: Voice starts', 'image', @(), @(@{ status = 'running'; kind = 'model' }, @{ status = 'running'; kind = 'import' }), 'voice', $false, ''),
    @('nothing runs: Voice starts', 'image', @(), @(), 'voice', $false, ''),
    @('a picture stopped with "Run now instead" a moment ago: Music, next, does not wait for it', 'voice', @($pic), @(), 'music', $false, ''),
    @('the image engine crashed over a picture: Voice starts', 'off', @($pic), @(), 'voice', $false, '')
)
foreach ($c in $cases) {
    $Pending = @{}; $Tasks = @{}; $k = 0; foreach ($x in $c[2]) { $Pending["j$k"] = $x; $k++ }; foreach ($x in $c[3]) { $Tasks["t$k"] = $x; $k++ }
    $script:Switch = $null; $script:Started = ''; $script:Sent = $null; $script:SameModel = $false; $script:Loaded = 'chat'
    $script:St = @{ engine = $c[1]; ready = $true; llm = $c[1] -eq 'llm'; code = $true; profile = 'turbo'; busy = $k; talk_ready = $false }
    $script:Body = @{ engine = $c[4]; profile = ''; force = $c[5] }
    Use-Gpu $null
    $ok = if ($c[6]) { $Sent.code -eq 409 -and $Sent.error -eq $c[6] -and -not $Started } else { $Sent.code -eq 202 -and $Started -eq $c[4] }
    Check "$($c[0]) ($($Sent.code) $($Sent.error))" $ok
}
# Another model of the image engine while it draws: no ask, it finishes the job before it changes model (the 'load' stage).
$Pending = @{ a = $pic }; $Tasks = @{}; $script:Switch = $null; $script:Started = ''; $script:St = @{ engine = 'image'; ready = $true; llm = $false; profile = 'turbo'; busy = 1 }
$script:Body = @{ engine = 'image'; profile = 'video'; force = $false }; Use-Gpu $null
Check 'Image to Video in the same engine: no ask, nothing is stopped' ($Sent.code -eq 202 -and -not $Started -and $script:Switch.stage -eq 'load')
# Chat and Code on the same model while a clip runs: a hand-over, nothing reloads.
$Pending = @{}; $Tasks = @{ c = $clip }; $script:Switch = $null; $script:SameModel = $true; $script:Loaded = 'one'; $script:St = @{ engine = 'llm'; ready = $true; llm = $true; code = $true; busy = 1 }
$script:Body = @{ engine = 'code'; force = $false }; Use-Gpu $null
Check 'Chat to Code on the same model while a clip runs: handed over, nothing is stopped' ($Sent.code -eq 200 -and -not $Started)
if ($fails) { Write-Host "gpu_busy_test: $fails failed"; exit 1 } else { Write-Host 'gpu_busy_test: all passed'; exit 0 }
