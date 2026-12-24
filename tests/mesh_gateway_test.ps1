# The gateway's side of 3D Models mesh models (gw\mesh.ps1 with gw\cad.ps1 and gw\tasks.ps1): reading
# config\mesh-models.json, refusing what can't run, freeing the GPU before the model starts, running the test adapter
# through tools\mesh_run.py, saving the result to the gallery, cancel and a failing model. No desktop, no engines, no GPU:
# the engine switch and status are stand-ins. Needs Python 3.8+ (NORTHSTAR_TEST_PY, or python on PATH).
#   powershell -File tests\mesh_gateway_test.ps1
$ErrorActionPreference = 'Stop'
if ($PSVersionTable.PSEdition -ne 'Core') { Add-Type -AssemblyName System.Web.Extensions }
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
$repo = Split-Path -Parent $PSScriptRoot
$gw = Join-Path $repo 'desktop/gw'
$onWindows = [Environment]::OSVersion.Platform -eq 'Win32NT'
$py = $env:NORTHSTAR_TEST_PY
if (-not $py) { foreach ($c in 'python', 'python3') { $cmd = Get-Command $c -ErrorAction SilentlyContinue | Where-Object { $_.Source -notlike '*WindowsApps*' } | Select-Object -First 1; if ($cmd) { $py = $cmd.Source; break } } }
if (-not $py) { '  FAIL no Python found (set NORTHSTAR_TEST_PY)'; exit 1 }

$tmp = Join-Path ([IO.Path]::GetTempPath()) "ns-meshgw-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
$Root = $tmp; $LogDir = "$tmp/logs"; $Out = "$tmp/studio"; $Thumbs = "$Out/.thumbs"
New-Item -ItemType Directory -Force "$Root/config", "$Root/tools", $LogDir, $Out | Out-Null
Copy-Item (Join-Path $repo 'desktop/tools/mesh_run.py'), (Join-Path $repo 'desktop/tools/mesh_adapter_example.py') "$Root/tools"
# What gateway.ps1 gives the modules, and stand-ins for the engines.
$Utf8 = New-Object Text.UTF8Encoding($false)
if ($PSVersionTable.PSEdition -eq 'Core') {
    $Json = [pscustomobject]@{} | Add-Member -PassThru ScriptMethod DeserializeObject { param($s) ConvertFrom-Json $s -AsHashtable } |
        Add-Member -PassThru ScriptMethod Serialize { param($o) ConvertTo-Json $o -Depth 20 -Compress }
} else { $Json = New-Object Web.Script.Serialization.JavaScriptSerializer }
$Tasks = @{}; $Pending = @{}; $Gallery = New-Object System.Collections.ArrayList; $Switch = $null
$script:Run = @{ llm = $true; image = $false; voice = $false; music = $false }
$script:St = @{ engine = 'llm'; llm = $true; answering = 0; clip = $null }
$script:Switches = @(); $script:Sent = $null
function Log($m) { Add-Content -LiteralPath "$LogDir/test.log" -Value $m }
function Energy-Close {} ; function Notify { $true }
function Get-CimInstance {}   # no left-over jobs to end
function NowMs { [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() }
function NewId($prefix) { "$prefix" + '_' + [Guid]::NewGuid().ToString('N').Substring(0, 12) }
function Status { [pscustomobject]$script:St }
function Engine-Running { $script:Run }
function Start-Switch($engine, $profile) { $script:Switches += $engine; $script:Switch = @{ engine = $engine; stage = 'engine'; error = $null } }
function AgentJob-HoldsGpu { $false }
function Find-Entry($id) { foreach ($g in $Gallery) { if ([string]$g['id'] -eq [string]$id) { return $g } }; return $null }
function Add-Entry($e) { [void]$Gallery.Insert(0, $e); return $e }
function Send-Json($ctx, $code, $obj) { $script:Sent = @{ code = $code; obj = $obj } }
function Read-Json($ctx) { $script:Body }
function Inside($base, $rel) {
    $root = [IO.Path]::GetFullPath($base).TrimEnd('\', '/')
    $full = [IO.Path]::GetFullPath((Join-Path $root ($rel -replace '[\\/]', [IO.Path]::DirectorySeparatorChar)))
    if (-not $full.StartsWith($root + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) { return $null }
    return $full
}
. "$gw/tasks.ps1"
. "$gw/cad.ps1"
. "$gw/mesh.ps1"
if (-not $onWindows) {
    $CadDir = "$Root/cad"; $CadJobs = "$CadDir/jobs"; $MeshCfgFile = "$Root/config/mesh-models.json"; $MeshRun = "$Root/tools/mesh_run.py"
    # The real launcher goes through cmd.exe. Elsewhere, start the same command with the same environment by hand.
    function Start-MeshProc($t) {
        $m = $t.model
        $psi = New-Object Diagnostics.ProcessStartInfo
        $psi.FileName = '/bin/sh'
        $psi.ArgumentList.Add('-c'); $psi.ArgumentList.Add("exec `"$($m.python)`" -I -u -X utf8 `"$MeshRun`" --status `"$($t.status_file)`" --job `"$($t.dir)`" --limit $($t.limit) --size $([int]$t.size) --up $($m.up) >`"$($t.log)`" 2>&1")
        $psi.UseShellExecute = $false; $psi.WorkingDirectory = $t.dir
        $psi.Environment['NORTHSTAR_MESH_ADAPTER'] = $m.adapter; $psi.Environment['NORTHSTAR_MESH_CWD'] = $m.cwd
        $psi.Environment['NORTHSTAR_MESH_PROMPT'] = $(if ($t.prompt -eq 'From a picture' -and $t.image) { '' } else { [string]$t.prompt })
        $psi.Environment['NORTHSTAR_MESH_IMAGE'] = [string]$t.image; $psi.Environment['NORTHSTAR_MESH_SEED'] = '1'
        $t.proc = [Diagnostics.Process]::Start($psi)
        $t.stage = 'run'; $t.progress = "Starting $($m.name)"; $t.pct = 0.02
    }
    "  (not Windows: the model is started with /bin/sh instead of cmd.exe; everything else is the gateway's own code)"
}
function Post($body) { $script:Body = $body; $script:Sent = $null; [void](Handle-Cad $null 'POST' '/gw/cad'); return $script:Sent }
function Wait-Task($t, [int]$secs = 60) {
    $end = (Get-Date).AddSeconds($secs)
    while ($t.status -eq 'running' -and (Get-Date) -lt $end) { $t.nextPoll = [DateTime]::MinValue; Tick-Cad $t; Start-Sleep -Milliseconds 200 }
}
try {
    # ---- the list
    $script:Body = @{}; [void](Handle-Cad $null 'GET' '/gw/cad/mesh')
    if ($env:MESH_DEBUG) { "DEBUG sent: $($script:Sent | ConvertTo-Json -Depth 5)" }
    Check 'no config file: an empty list' ($script:Sent.code -eq 200 -and @($script:Sent.obj.models).Count -eq 0)
    $cfg = @{ models = @(
        @{ id = 'test-box'; name = 'Test box'; python = $py; adapter = "$Root/tools/mesh_adapter_example.py"; cwd = "$Root/tools"; input = 'both'; limit = 60 },
        @{ id = 'pics'; name = 'Pictures only'; python = $py; adapter = "$Root/tools/mesh_adapter_example.py"; input = 'image' },
        @{ id = 'broken'; name = 'Broken'; python = "$Root/nope/python.exe"; adapter = "$Root/tools/mesh_adapter_example.py" },
        @{ id = 'bad id!'; name = 'Skipped'; python = $py; adapter = 'x' }) }
    [IO.File]::WriteAllText($MeshCfgFile, ([char]0xFEFF) + (ConvertTo-Json $cfg -Depth 5), $Utf8)
    $script:Body = @{}; [void](Handle-Cad $null 'GET' '/gw/cad/mesh')
    $list = @($script:Sent.obj.models)
    Check "the config is read (BOM and all): $(@($list | ForEach-Object { $_.id }) -join ', ')" ($list.Count -eq 3)
    Check 'a model whose Python is missing is listed as not ready, with why' (-not $list[2].ready -and $list[2].problem -like '*Python was not found*' -and $list[0].ready -and $list[1].input -eq 'image')
    Check 'Mesh-Installed is true with one ready model' (Mesh-Installed)

    # ---- refusals
    Check 'an unknown model: 404' ((Post @{ mesh = 'nope'; prompt = 'x' }).code -eq 404)
    Check 'a broken model: 409 with why' ((Post @{ mesh = 'broken'; prompt = 'x' }).code -eq 409 -and $script:Sent.obj.error -like '*Python was not found*')
    Check 'a picture-only model with no picture: 400' ((Post @{ mesh = 'pics'; prompt = 'x' }).code -eq 400 -and $script:Sent.obj.error -like '*picture*')
    Check 'no prompt and no picture: 400' ((Post @{ mesh = 'test-box'; prompt = ' ' }).code -eq 400)
    Check 'a gallery picture that is gone: 404' ((Post @{ mesh = 'test-box'; prompt = 'x'; image = 'gone' }).code -eq 404)
    Check 'a picture that is not an image: 400' ((Post @{ mesh = 'test-box'; prompt = 'x'; image_data = 'data:text/plain;base64,aGk=' }).code -eq 400)
    $script:St.answering = 1
    $r = Post @{ mesh = 'test-box'; prompt = 'x' }
    Check "a Chat answer being written: 409 gpu-busy (`"$($r.obj.message)`")" ($r.code -eq 409 -and $r.obj.error -eq 'gpu-busy' -and $r.obj.message -like '*Chat answer*')
    Check 'nothing was started by the refusals' ($Tasks.Count -eq 0 -and $script:Switches.Count -eq 0)

    # ---- force, GPU freed first, then the model
    $r = Post @{ mesh = 'test-box'; prompt = 'a box'; size = 100; force = $true }
    $t = $Tasks[[string]$r.obj.task]
    Check 'force starts it anyway: 202 with a task' ($r.code -eq 202 -and $t -and $t.kind -eq 'cad' -and $t.mode -eq 'mesh')
    $script:St.answering = 0
    Check 'the GPU is freed first (mode.ps1 stop), and the model waits' ($script:Switches -contains 'stop' -and $t.stage -eq 'gpu' -and -not $t.proc)
    Check 'while it waits for the GPU, it holds it (pages wait)' (Mesh-HoldsGpu)
    Check 'a second job is refused while one runs' ((Post @{ mesh = 'test-box'; prompt = 'y'; force = $true }).code -eq 409)
    $t.nextPoll = [DateTime]::MinValue; Tick-Cad $t
    Check 'still waiting while the Chat model is loaded' ($t.stage -eq 'gpu')
    $script:Switch.stage = 'done'; $script:Run.llm = $false; $script:St.engine = 'off'; $script:St.llm = $false
    $t.nextPoll = [DateTime]::MinValue; Tick-Cad $t
    Check 'once the GPU is free, the model starts' ($t.stage -eq 'run' -and $t.proc)
    Wait-Task $t 60
    $e = $t.entry
    Check "it finishes and is saved ($($t.status) $($t.error))" ($t.status -eq 'done' -and $e -and $Gallery[0] -eq $e)
    Check "the item: mode mesh, model name, size $($e['bbox'] -join ' x ') mm, 12 triangles" ($e['mode'] -eq 'mesh' -and $e['model'] -eq 'Test box' -and (($e['bbox'] -join ',') -eq '100,50,25') -and $e['triangles'] -eq 12)
    $f = $e['files']
    $at = { param($rel) "$Out\$($rel -replace '/', '\')" }   # where Mesh-Save put it (the same expression it uses)
    $have = @('glb', 'stl', '3mf') | Where-Object { $f[$_] -and (Test-Path -LiteralPath (& $at $f[$_])) }
    Check "its files are in the Studio folder: $($have -join ', '), preview and thumbnail" ($have.Count -eq 3 -and $e['file'] -eq $f['glb'] -and (Test-Path -LiteralPath (& $at $e['mesh'])) -and (Test-Path -LiteralPath (& $at $e['thumb'])))
    Check 'no CadQuery fields that do not apply (no script, no Change)' (-not $f['py'] -and -not $f['step'] -and $e['mime'] -eq 'model/gltf-binary')
    Check 'its work folder is removed' (-not (Test-Path -LiteralPath $t.dir))
    Check 'it no longer holds the GPU' (-not (Mesh-HoldsGpu))

    # ---- a picture sent from the device
    $png = 'data:image/png;base64,' + [Convert]::ToBase64String([byte[]](0x89, 0x50, 0x4E, 0x47, 13, 10, 26, 10, 1, 2, 3))
    $r = Post @{ mesh = 'pics'; prompt = 'ignored'; image_data = $png }
    $t = $Tasks[[string]$r.obj.task]
    Check 'an uploaded picture is written into the job and passed on' ($r.code -eq 202 -and [string]$t.image -like '*picture.png' -and (Test-Path -LiteralPath $t.image))
    Check 'with the GPU already free, the model starts at once' ($t.stage -eq 'run')
    Wait-Task $t 60
    Check "it finishes ($($t.status))" ($t.status -eq 'done' -and $t.entry['from_image'])

    # ---- cancel while waiting for the GPU, and a model that fails
    $script:Run.llm = $true; $script:St.engine = 'llm'; $script:St.llm = $true
    $r = Post @{ mesh = 'test-box'; prompt = 'a box' }
    $t = $Tasks[[string]$r.obj.task]
    $script:Body = @{ task = $t.id }; [void](Handle-Cad $null 'POST' '/gw/cad/cancel')
    $t.nextPoll = [DateTime]::MinValue; Tick-Cad $t
    Check "cancel while it waits for the GPU ($($t.status): $($t.error))" ($t.status -eq 'failed' -and $t.error -eq 'Cancelled.' -and -not (Test-Path -LiteralPath $t.dir))
    $script:Switch.stage = 'done'; $script:Run.llm = $false; $script:St.engine = 'off'; $script:St.llm = $false
    $r = Post @{ mesh = 'test-box'; prompt = 'test: fail' }
    $t = $Tasks[[string]$r.obj.task]; Wait-Task $t 60
    Check "a model's own reason reaches the page (`"$($t.error)`")" ($t.status -eq 'failed' -and $t.error -like '*asked to fail*')
    $r = Post @{ mesh = 'test-box'; prompt = 'test: slow' }
    $t = $Tasks[[string]$r.obj.task]; Start-Sleep -Seconds 1
    $script:Body = @{ task = $t.id }; [void](Handle-Cad $null 'POST' '/gw/cad/cancel')
    Wait-Task $t 20
    Check "cancel while the model runs ($($t.status): $($t.error))" ($t.status -eq 'failed' -and $t.error -eq 'Cancelled.')
} finally {
    foreach ($t in @($Tasks.Values)) { if ($t.proc -and -not $t.proc.HasExited) { try { $t.proc.Kill() } catch {} } }
    Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
}
if ($fails) { "$fails mesh gateway checks failed"; exit 1 } else { 'all mesh gateway checks ok' }
