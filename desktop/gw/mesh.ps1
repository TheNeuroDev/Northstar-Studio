# Studio > 3D Models: mesh models (text-to-3D or picture-to-3D) you set up yourself (dot-sourced by gateway.ps1,
# after cad.ps1). No mesh model comes with Northstar.
#
# List each model in C:\Northstar\Engine\config\mesh-models.json (copy desktop\config\mesh-models.example.json):
#   {"models": [{"id": "...", "name": "...", "python": "<its venv>\Scripts\python.exe", "adapter": "<its folder>\northstar_mesh.py",
#                "cwd": "<its folder>", "input": "text|image|both", "up": "y|z", "limit": 1800, "note": "..."}]}
# The adapter follows the contract in tools\mesh_run.py (tools\mesh_adapter_example.py is a template and a no-AI test).
# A mesh job is a 3D Models task (kind 'cad', mode 'mesh'): it frees the GPU first (mode.ps1 stop: the Chat, image,
# voice and music engines unload), runs tools\mesh_run.py with the model's own Python, and saves the model's mesh file
# as it came (colors kept) plus STL, 3MF, the page's preview and a thumbnail. Nothing reloads afterwards: the next
# Chat or Studio job loads what it needs. While the model runs, /gw/use answers 409 'mesh-job' (pages wait and retry),
# /gw/unload answers 409 'in-use', and either with force cancels it.
#
#   GET  /gw/cad/mesh   -> {models: [{id, name, input, note, ready, problem}], config}   (ready: its files exist)
#   POST /gw/cad        {mesh: id, prompt, image?: gallery image id, image_data?: data URL, size?: mm, limit?: s, force?}
#                       size 5-2000 mm (default 100): the longest side. 409 'gpu-busy' while a Chat answer is being
#                       written or another Studio job runs (force = go anyway).
# Cancel and progress: as for every 3D Models job (/gw/cad/cancel, /gw/task/<id>).

$MeshCfgFile = "$Root\config\mesh-models.json"
$MeshRun = "$Root\tools\mesh_run.py"
$MeshExt = [ordered]@{ glb = 'glb'; obj = 'obj'; ply = 'ply'; stl = 'stl'; '3mf' = '3mf'; mesh = 'mesh.json' }
$MeshMime = @{ glb = 'model/gltf-binary'; obj = 'model/obj'; ply = 'application/octet-stream'; stl = 'model/stl' }

foreach ($p in @(Get-CimInstance Win32_Process -Filter "Name='python.exe'" -ErrorAction SilentlyContinue | Where-Object { $_.CommandLine -like "*$Root\*mesh_run.py*" })) {
    End-Tree $p.ProcessId; Log "mesh: ended a job left over from before the restart (pid $($p.ProcessId))"
}

# The models in mesh-models.json, each with ready (its Python and adapter exist) and problem (why not, in plain words).
function Mesh-Models {
    $list = New-Object System.Collections.ArrayList
    if (-not (Test-Path -LiteralPath $MeshCfgFile)) { return @() }
    $cfg = $null
    try { $cfg = $Json.DeserializeObject(([IO.File]::ReadAllText($MeshCfgFile, $Utf8)).TrimStart([char]0xFEFF)) } catch { Log "mesh: $MeshCfgFile is not valid JSON: $($_.Exception.Message)" }
    if (-not $cfg -or -not $cfg['models']) { return @() }
    foreach ($m in @($cfg['models'])) {
        if (-not ($m -is [Collections.IDictionary])) { continue }
        $id = [string]$m['id']; if ($id -notmatch '^[A-Za-z0-9_.-]{1,40}$') { continue }
        $py = [string]$m['python']; $ad = [string]$m['adapter']; $cwd = [string]$m['cwd']
        if (-not $cwd -and $ad) { $cwd = Split-Path -Parent $ad }
        $problem = $null
        if (-not $py -or -not (Test-Path -LiteralPath $py -PathType Leaf)) { $problem = "its Python was not found ($py)" }
        elseif (-not $ad -or -not (Test-Path -LiteralPath $ad -PathType Leaf)) { $problem = "its adapter script was not found ($ad)" }
        elseif (-not (Test-Path -LiteralPath $cwd -PathType Container)) { $problem = "its folder was not found ($cwd)" }
        $inp = [string]$m['input']; if ($inp -notin 'text', 'image', 'both') { $inp = 'text' }
        $up = [string]$m['up']; if ($up -notin 'y', 'z') { $up = 'y' }
        $limit = 1800; if ($m['limit']) { $limit = [Math]::Max(30, [Math]::Min(7200, [int]$m['limit'])) }
        $name = [string]$m['name']; if (-not $name) { $name = $id }
        [void]$list.Add([ordered]@{ id = $id; name = $name; python = $py; adapter = $ad; cwd = $cwd; input = $inp; up = $up; limit = $limit
                                    note = [string]$m['note']; ready = -not $problem; problem = $problem })
    }
    return $list.ToArray()   # callers wrap it in @(): one model stays a list
}
function Mesh-Installed { return [bool](@(Mesh-Models | Where-Object { $_.ready }).Count) }
function Mesh-Running { foreach ($t in @($Tasks.Values)) { if ($t.kind -eq 'cad' -and $t.mode -eq 'mesh' -and $t.status -eq 'running') { return $t } }; return $null }
function Mesh-HoldsGpu { $t = Mesh-Running; return [bool]($t -and $t.stage -in 'gpu', 'run', 'convert') }

# Start a job: free the GPU (Tick-Mesh starts the model once it is free).
function Start-Mesh($model, [string]$prompt, $imagePath, [double]$size, [int]$limit, [bool]$force = $false) {
    $title = if ($prompt) { $prompt } else { 'From a picture' }
    $t = New-Task 'cad' @{ prompt = $title; mode = 'mesh'; model = $model; size = $size; limit = $limit; image = $imagePath
                           status_file = ''; dir = ''; pct = 0.0; proc = $null; cancelAt = $null; from = $null; gpuAt = Get-Date }
    $t.dir = Join-Path $CadJobs $t.id
    New-Item -ItemType Directory -Force -Path $t.dir | Out-Null
    $t.status_file = Join-Path $t.dir 'status.json'
    $t.log = "$LogDir\mesh-$($t.id).log"
    if ($imagePath -is [byte[]]) { $f = Join-Path $t.dir 'picture.png'; [IO.File]::WriteAllBytes($f, $imagePath); $t.image = $f }
    $st = if ($EngineRoom) { @{ engine = 'off'; llm = $false } } else { Status }
    if ($EngineRoom) { $t.stage = 'gpu'; $t.progress = 'Freeing the GPU'; $t.pct = 0.01; $t.force = $force }
    elseif ($st.engine -ne 'off' -or $st.llm) { Start-Switch 'stop' $null; $t.stage = 'gpu'; $t.progress = 'Freeing the GPU'; $t.pct = 0.01 }
    else { Start-MeshProc $t }
    Log "mesh $($t.id) started with $($model.name) ($([int]$size) mm, $limit s$(if ($t.image) { ', from a picture' }))"
    return $t
}
function Start-MeshProc($t) {
    $m = $t.model
    $psi = New-Object Diagnostics.ProcessStartInfo
    $psi.FileName = "$env:SystemRoot\System32\cmd.exe"
    # The prompt and paths travel in environment variables, not on the command line: no quoting or cmd.exe expansion.
    $psi.Arguments = "/d /c `"`"$($m.python)`" -I -u -X utf8 `"$MeshRun`" --status `"$($t.status_file)`" --job `"$($t.dir)`" --limit $($t.limit) --size $([int]$t.size) --up $($m.up) >`"$($t.log)`" 2>&1`""
    $psi.UseShellExecute = $false; $psi.CreateNoWindow = $true; $psi.WorkingDirectory = $t.dir
    $psi.EnvironmentVariables['NORTHSTAR_MESH_ADAPTER'] = $m.adapter
    $psi.EnvironmentVariables['NORTHSTAR_MESH_CWD'] = $m.cwd
    $psi.EnvironmentVariables['NORTHSTAR_MESH_PROMPT'] = $(if ($t.prompt -eq 'From a picture' -and $t.image) { '' } else { [string]$t.prompt })
    $psi.EnvironmentVariables['NORTHSTAR_MESH_IMAGE'] = [string]$t.image
    $psi.EnvironmentVariables['NORTHSTAR_MESH_SEED'] = [string](Get-Random -Minimum 0 -Maximum 2147483647)
    $psi.EnvironmentVariables['PYTHONIOENCODING'] = 'utf-8'
    $t.proc = [Diagnostics.Process]::Start($psi)
    $t.stage = 'run'; $t.progress = "Starting $($m.name)"; $t.pct = 0.02
}

function Mesh-Save($t, $s) {
    $r = $s['result']
    $src = Inside $t.dir 'out'
    if (-not $src -or -not (Test-Path -LiteralPath $src -PathType Container)) { throw 'the finished files were not found' }
    $month = Get-Date -Format 'yyyy-MM'
    New-Item -ItemType Directory -Force -Path "$Out\$month", "$Thumbs\$month" | Out-Null
    $stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
    $files = [ordered]@{}; $bytes = 0L
    foreach ($k in $MeshExt.Keys) {
        $name = [string]$r['files'][$k]
        if (-not $name -or $name -notmatch '^model\.[a-z0-9.]+$') { continue }
        $f = Join-Path $src $name
        if (-not (Test-Path -LiteralPath $f -PathType Leaf)) { continue }
        $rel = "$month/$stamp-mesh.$($MeshExt[$k])"
        Copy-Item -LiteralPath $f -Destination "$Out\$($rel -replace '/', '\')" -Force
        $files[$k] = $rel
        if ($k -ne 'mesh') { $bytes += (Get-Item -LiteralPath $f).Length }
    }
    $source = [string]$r['source']
    if (-not $files[$source]) { throw 'the mesh file was not saved' }
    $thumbRel = $null
    $svg = Join-Path $src 'model.svg'
    if (Test-Path -LiteralPath $svg -PathType Leaf) {
        $thumbRel = ".thumbs/$($files[$source]).svg"
        $tf = "$Out\$($thumbRel -replace '/', '\')"
        New-Item -ItemType Directory -Force -Path (Split-Path $tf) | Out-Null
        Copy-Item -LiteralPath $svg -Destination $tf -Force
    }
    $mesh = $files['mesh']; $files.Remove('mesh')
    $entry = [ordered]@{
        id = (NewId 'cad'); job = $t.id; kind = 'cad'; mode = 'mesh'; file = $files[$source]; thumb = $thumbRel; mesh = $mesh; files = $files
        prompt = [string]$t.prompt; params = [ordered]@{}; bbox = @(foreach ($v in @($r['bbox'])) { [double]$v }); size = [double]$t.size
        triangles = [int]$r['triangles']; model = [string]$t.model.name; model_id = [string]$t.model.id; from_image = [bool]$t.image
        format = $source; mime = $(if ($MeshMime[$source]) { $MeshMime[$source] } else { 'application/octet-stream' }); bytes = $bytes
        ms = [int](((Get-Date) - $t.started).TotalMilliseconds); created = NowMs
    }
    return (Add-Entry $entry)
}

function Tick-Mesh($t) {
    if ($t.stage -eq 'gpu') {
        if ($t.cancelAt) { Cad-DropDir $t; Fail-Task $t 'Cancelled.'; return }
        if ($EngineRoom) {   # the front door frees it, and keeps it free until Tick-Holds no longer names this job
            if ((Inside-Hold 'mesh' $null) -and (Inside-Free 'mesh' $false)) { Start-MeshProc $t; return }
            if ($t.force) { $t.force = $false; [void](Inside-Free 'mesh' $true) }
            if (((Get-Date) - $t.gpuAt).TotalSeconds -gt 120) { Cad-DropDir $t; Fail-Task $t 'The GPU was not freed in 2 minutes. Use the power button at the top to unload, then try again.' }
            return
        }
        $sw = $script:Switch
        if ($sw -and $sw.engine -eq 'stop' -and $sw.stage -eq 'error') { Cad-DropDir $t; Fail-Task $t "The GPU could not be freed: $($sw.error)" "the GPU could not be freed: $(Error-Kind $sw.error)"; return }
        $run = Engine-Running
        if (($sw -and $sw.stage -notin 'done', 'error') -or $run['llm'] -or $run['image'] -or $run['voice'] -or $run['music']) {
            if (((Get-Date) - $t.gpuAt).TotalSeconds -gt 120) { Cad-DropDir $t; Fail-Task $t 'The GPU was not freed in 2 minutes. Use the power button at the top to unload, then try again.' }
            return
        }
        Start-MeshProc $t; return
    }
    Tick-CadStatus $t 'Mesh-Save' 'The mesh model stopped unexpectedly.'
}

function Handle-Mesh($ctx, $data) {
    $id = [string]$data['mesh']
    $model = @(Mesh-Models | Where-Object { $_.id -eq $id })[0]
    if (-not $model) { Send-Json $ctx 404 @{ error = "No mesh model called '$id' is set up in $MeshCfgFile." }; return }
    if (-not $model.ready) { Send-Json $ctx 409 @{ error = "$($model.name) can't run: $($model.problem). Fix it in $MeshCfgFile." }; return }
    if (-not (Test-Path -LiteralPath $MeshRun -PathType Leaf)) { Send-Json $ctx 409 @{ error = "tools\mesh_run.py is missing from $Root. Deploy Northstar again." }; return }
    $prompt = ([string]$data['prompt']).Trim()
    if ($prompt.Length -gt 2000) { Send-Json $ctx 400 @{ error = 'Keep the description under 2000 characters.' }; return }
    $image = $null
    if ($data['image']) {
        $it = Find-Entry ([string]$data['image'])
        if (-not $it -or $it['kind'] -in 'video', 'voice', 'music', 'cad') { Send-Json $ctx 404 @{ error = 'That picture is gone from the gallery.' }; return }
        $image = Inside $Out ([string]$it['file'])
        if (-not $image -or -not (Test-Path -LiteralPath $image -PathType Leaf)) { Send-Json $ctx 404 @{ error = 'That picture''s file is missing.' }; return }
    } elseif ($data['image_data']) {
        $s = [string]$data['image_data']
        if ($s -notmatch '^data:image/(png|jpeg|webp);base64,') { Send-Json $ctx 400 @{ error = 'The picture must be a PNG, JPEG or WebP image.' }; return }
        try { $image = [Convert]::FromBase64String($s.Substring($s.IndexOf(',') + 1)) } catch { Send-Json $ctx 400 @{ error = 'The picture arrived cut off. Pick it again.' }; return }
    }
    if ($model.input -eq 'image' -and -not $image) { Send-Json $ctx 400 @{ error = "$($model.name) makes 3D models from a picture. Pick one under Picture." }; return }
    if ($model.input -eq 'text' -and -not $prompt) { Send-Json $ctx 400 @{ error = 'Describe what to make.' }; return }
    if (-not $prompt -and -not $image) { Send-Json $ctx 400 @{ error = 'Describe what to make, or pick a picture.' }; return }
    if (Cad-Running) { Send-Json $ctx 409 @{ error = 'A 3D model is already being made. Wait for it to finish, or cancel it.' }; return }
    if ($script:Switch -and $script:Switch.stage -notin 'done', 'error') { Send-Json $ctx 409 @{ error = "Still switching to $($script:Switch.engine). Try again in a moment." }; return }
    $st = Status
    $others = @($Tasks.Values | Where-Object { $_.status -eq 'running' -and $_.kind -notin 'import', 'model', 'cad' }).Count + $Pending.Count
    if ($EngineRoom) { $in = Inside-State; $others += @($in['line']).Count; $st.answering = [int]$in['answering'] }
    if (-not $data['force'] -and ($st.answering -gt 0 -or $others -gt 0 -or $st.clip -or (AgentJob-HoldsGpu))) {
        $what = if ($st.answering -gt 0) { 'a Chat answer is being written' } elseif ($st.clip) { 'a clip job is running' } elseif (AgentJob-HoldsGpu) { 'the Code agent is making something in Studio' } else { 'another Studio job is running' }
        Send-Json $ctx 409 @{ error = 'gpu-busy'; message = "The mesh model needs the whole GPU, and $what. Wait for it to finish, then try again." }; return
    }
    $size = 100.0; if ($data['size']) { $size = [Math]::Max(5.0, [Math]::Min(2000.0, [double]$data['size'])) }
    $limit = $model.limit; if ($data['limit']) { $limit = [Math]::Max(30, [Math]::Min(7200, [int]$data['limit'])) }
    $t = Start-Mesh $model $prompt $image $size $limit ([bool]$data['force'])
    Send-Json $ctx 202 @{ task = $t.id }
}
