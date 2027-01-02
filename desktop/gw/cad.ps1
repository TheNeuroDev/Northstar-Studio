# Studio > 3D Models: CAD parts from a prompt (dot-sourced by gateway.ps1).
#
# The Chat model (llama-server, northstar-chat) writes a CadQuery script; tools\cad_run.py builds it with
# tools\cad_worker.py on the CPU (no GPU memory) and fixes it with the model when it fails. CadQuery lives in its own
# Python environment, <Northstar>\cad\.venv, made by tools\setup-cad.ps1. Finished parts go into the Studio folder as
# archive items (kind 'cad'): STEP, STL, 3MF, GLB, the script, a preview mesh for the page and a line-drawing thumbnail.
#
#   POST /gw/cad         {prompt, from?, params?, tries?, limit?, write?, think?, check?} -> {task}
#                        prompt: what to make, or (with from) what to change. No prompt + from: rebuild that item's
#                        script with params (no Chat model needed). from: the id of an earlier Model item.
#                        tries 1-5 (default 3), limit 10-600 s per build (default 60), write 60-3600 s for the Chat
#                        model to write each script (default 600), think false = ask the model to skip its thinking
#                        phase (faster; default true), check false = skip the script check (the script still runs
#                        with only CadQuery and math).
#                        import: {name, data} opens a STEP file from the user's device instead (data: the file in
#                        base64, within the gateway's request body limit, bodyMaxMb): no Chat model, saved like a part.
#   POST /gw/cad/cancel  {task}
# One Model job at a time. Logs: C:\Northstar\Engine\logs\cad-<task>.log. Work folders: <Northstar>\cad\jobs\<task> (removed when
# the job ends; all of them when the gateway starts).

$CadDir = "$Root\cad"
$CadPy = "$CadDir\.venv\Scripts\python.exe"
$CadRun = "$Root\tools\cad_run.py"
$CadJobs = "$CadDir\jobs"
# archive file kinds -> file name endings; mesh is the page's 3D preview
$CadExt = [ordered]@{ step = 'step'; stl = 'stl'; '3mf' = '3mf'; glb = 'glb'; py = 'py'; mesh = 'mesh.json' }

# A job left running by the last gateway (restart or crash) has no task to report to: end it, then clear old work.
foreach ($p in @(Get-CimInstance Win32_Process -Filter "Name='python.exe'" -ErrorAction SilentlyContinue | Where-Object { $_.CommandLine -like '*cad_run.py*' -or $_.CommandLine -like '*cad_worker.py*' })) {
    & taskkill.exe /PID $p.ProcessId /T /F 2>$null | Out-Null; Log "cad: ended a job left over from before the restart (pid $($p.ProcessId))"
}
foreach ($d in @(Get-ChildItem -LiteralPath $CadJobs -Directory -ErrorAction SilentlyContinue)) {
    try { Remove-Item -LiteralPath $d.FullName -Recurse -Force -ErrorAction Stop } catch {}
}

function Cad-Installed { return [bool]((Test-Path $CadPy) -and (Test-Path $CadRun) -and (Test-Path "$Root\tools\cad_worker.py")) }
function Cad-Running { foreach ($t in @($Tasks.Values)) { if ($t.kind -eq 'cad' -and $t.status -eq 'running') { return $t } }; return $null }

# $scriptPath: full path of an earlier model.py (a change or a rebuild) or $null. $params: a dictionary of new values or $null.
# $import: @{ name; bytes } for a STEP file the user opened, or $null.
# $write: seconds for the Chat model to write one script. $think: $false asks it to skip its thinking phase.
function Start-Cad([string]$prompt, $from, $scriptPath, $params, [int]$tries, [int]$limit, [bool]$check, $import = $null, [int]$write = 600, [bool]$think = $true) {
    $title = if ($import) { [IO.Path]::GetFileNameWithoutExtension($import.name) } elseif ($prompt) { $prompt } elseif ($from) { [string]$from['prompt'] } else { '3D model' }
    $t = New-Task 'cad' @{ prompt = $title; status_file = ''; dir = ''; pct = 0.0; proc = $null; cancelAt = $null; from = $(if ($from) { [string]$from['id'] } else { $null }); mode = $(if ($import) { 'import' } else { 'cad' }) }
    $t.dir = Join-Path $CadJobs $t.id
    New-Item -ItemType Directory -Force -Path $t.dir | Out-Null
    $stepFile = ''
    if ($import) { $stepFile = Join-Path $t.dir $import.name; [IO.File]::WriteAllBytes($stepFile, [byte[]]$import.bytes) }
    $t.status_file = Join-Path $t.dir 'status.json'
    $t.log = "$LogDir\cad-$($t.id).log"
    $t.stage = if ($prompt) { 'write' } else { 'build' }; $t.progress = if ($prompt) { 'Writing the script' } else { 'Building' }
    $pf = ''
    if ($params) { $pf = Join-Path $t.dir 'params.json'; [IO.File]::WriteAllText($pf, $Json.Serialize($params), $Utf8) }
    $psi = New-Object Diagnostics.ProcessStartInfo
    $psi.FileName = "$env:SystemRoot\System32\cmd.exe"
    # The prompt and paths travel in environment variables, not on the command line: no quoting or cmd.exe expansion.
    $psi.Arguments = "/d /c `"`"$CadPy`" -I -u -X utf8 `"$CadRun`" --status `"$($t.status_file)`" --job `"$($t.dir)`" --tries $tries --limit $limit --llm-timeout $write$(if (-not $think) { ' --no-think' })$(if (-not $check) { ' --no-check' }) >`"$($t.log)`" 2>&1`""
    $psi.UseShellExecute = $false; $psi.CreateNoWindow = $true; $psi.WorkingDirectory = $t.dir
    $psi.EnvironmentVariables['NORTHSTAR_CAD_PROMPT'] = $prompt
    $psi.EnvironmentVariables['NORTHSTAR_CAD_SCRIPT'] = [string]$scriptPath
    $psi.EnvironmentVariables['NORTHSTAR_CAD_PARAMS'] = $pf
    $psi.EnvironmentVariables['NORTHSTAR_CAD_IMPORT'] = $stepFile
    $psi.EnvironmentVariables['NORTHSTAR_CAD_LLM'] = $(if ($env:NORTHSTAR_MODEL_URL) { $env:NORTHSTAR_MODEL_URL } else { "$Llm/v1" })
    $psi.EnvironmentVariables['NORTHSTAR_CAD_KEY'] = [string]$env:NORTHSTAR_MODEL_KEY
    $psi.EnvironmentVariables['NORTHSTAR_CAD_MODEL'] = 'northstar-chat'
    $psi.EnvironmentVariables['PYTHONIOENCODING'] = 'utf-8'
    $t.proc = [Diagnostics.Process]::Start($psi)
    Log "cad $($t.id) started: $(if ($import) { 'open a STEP file' } elseif ($prompt) { 'prompt' } else { 'rebuild' })$(if ($from) { " from $($from['id'])" }) ($tries tries, $limit s to build, $write s to write$(if (-not $think) { ', no thinking' })$(if (-not $check) { ', no check' }))"
    return $t
}

# Copy the finished files into the Studio folder and add one archive item.
function Cad-Save($t, $s) {
    $r = $s['result']
    # The folder the runner reports must be one of this job's own try folders.
    $src = $null
    if ([string]$r['dir'] -match '[\\/](try-\d{1,2})$') { $src = Inside $t.dir $Matches[1] }
    if (-not $src -or -not (Test-Path -LiteralPath $src -PathType Container)) { throw 'the finished files were not found' }
    $month = Get-Date -Format 'yyyy-MM'
    New-Item -ItemType Directory -Force -Path "$Out\$month", "$Thumbs\$month" | Out-Null
    $stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
    $files = [ordered]@{}; $bytes = 0L
    foreach ($k in $CadExt.Keys) {
        $name = [string]$r['files'][$k]
        if (-not $name -or $name -notmatch '^model\.[a-z0-9.]+$') { continue }
        $f = Join-Path $src $name
        if (-not (Test-Path -LiteralPath $f -PathType Leaf)) { continue }
        $rel = "$month/$stamp-cad.$($CadExt[$k])"
        Copy-Item -LiteralPath $f -Destination "$Out\$($rel -replace '/', '\')" -Force
        $files[$k] = $rel
        if ($k -ne 'mesh') { $bytes += (Get-Item -LiteralPath $f).Length }
    }
    if (-not $files['step']) { throw 'the builder made no STEP file' }
    $thumbRel = $null
    $svg = Join-Path $src 'model.svg'
    if (Test-Path -LiteralPath $svg -PathType Leaf) {
        $thumbRel = ".thumbs/$($files['step']).svg"
        $tf = "$Out\$($thumbRel -replace '/', '\')"
        New-Item -ItemType Directory -Force -Path (Split-Path $tf) | Out-Null
        Copy-Item -LiteralPath $svg -Destination $tf -Force
    }
    $mesh = $files['mesh']; $files.Remove('mesh')
    $bbox = @(foreach ($v in @($r['bbox'])) { [double]$v })
    $params = [ordered]@{}
    if ($r['params']) { foreach ($k in $r['params'].Keys) { $v = $r['params'][$k]; $params[[string]$k] = $(if ($v -is [bool] -or $v -is [string]) { $v } else { [double]$v }) } }
    $entry = [ordered]@{
        id = (NewId 'cad'); job = $t.id; kind = 'cad'; mode = [string]$t.mode; file = $files['step']; thumb = $thumbRel; mesh = $mesh; files = $files
        prompt = [string]$t.prompt; parent = $t.from; params = $params; bbox = $bbox
        volume = [double]$r['volume']; area = [double]$r['area']; faces = [int]$r['faces']; triangles = [int]$r['triangles']
        tries = [int]$s['try']; model = 'CadQuery'; format = 'step'; mime = 'model/step'; bytes = $bytes
        ms = [int](((Get-Date) - $t.started).TotalMilliseconds); created = NowMs
    }
    return (Add-Entry $entry)
}
function Cad-DropDir($t) {
    if (-not $t.dir -or ($t.proc -and -not $t.proc.HasExited)) { return }
    try { Remove-Item -LiteralPath $t.dir -Recurse -Force -ErrorAction Stop } catch { Log "cad $($t.id): could not remove its work folder: $($_.Exception.Message)" }
}

function Tick-Cad($t) {
    if ($t.mode -eq 'mesh') { Tick-Mesh $t; return }   # gw\mesh.ps1
    Tick-CadStatus $t 'Cad-Save' 'The Model builder stopped unexpectedly.'
}
# Follow a job's status file (cad_run.py and mesh_run.py write the same shape); $save copies the files into the gallery.
function Tick-CadStatus($t, [string]$save, [string]$stopped) {
    if ((Get-Date) -lt $t.nextPoll) { return }
    $t.nextPoll = (Get-Date).AddMilliseconds(600)
    $s = $null
    if (Test-Path -LiteralPath $t.status_file) {
        try { $s = $Json.DeserializeObject([IO.File]::ReadAllText($t.status_file, $Utf8)) } catch {}   # mid-write: next tick
    }
    if ($s) { $t.stage = [string]$s['stage']; $t.progress = [string]$s['message']; $t.pct = [double]$s['progress'] }
    if ($t.cancelAt) { $t.progress = "Cancelling$([char]0x2026)" }
    if ($s -and $s['status'] -eq 'done') {
        [void]$t.proc.WaitForExit(3000)
        $entry = & $save $t $s
        $t.progress = '3D model ready'
        Cad-DropDir $t
        Done-Task $t $entry
        return
    }
    if ($s -and $s['status'] -in 'failed', 'cancelled') {
        [void]$t.proc.WaitForExit(3000)
        Cad-DropDir $t; Fail-Task $t ([string]$s['error']) (Error-Kind $s['error']); return
    }
    # cad_run.py stops itself within a second of a cancel; this is the backstop if it hangs.
    if ($t.cancelAt -and ((Get-Date) - $t.cancelAt).TotalSeconds -gt 8 -and -not $t.proc.HasExited) {
        Log "$($t.kind) $($t.id): did not stop on its own, ending it"
        & taskkill.exe /PID $t.proc.Id /T /F 2>$null | Out-Null
    }
    if ($t.proc.HasExited) {
        Start-Sleep -Milliseconds 300   # let the last status write land
        try { $s = $Json.DeserializeObject([IO.File]::ReadAllText($t.status_file, $Utf8)) } catch { $s = $null }
        if ($s -and $s['status'] -in 'done', 'failed', 'cancelled') { return }   # picked up next tick
        Cad-DropDir $t
        if ($t.cancelAt) { Fail-Task $t 'Cancelled.'; return }
        $tail = (Get-Content -LiteralPath $t.log -Tail 4 -ErrorAction SilentlyContinue) -join ' '
        Fail-Task $t "$stopped $tail" "$stopped $(Error-Kind $tail)"
    }
}

function Handle-Cad($ctx, $m, $path) {
    if ($m -eq 'GET' -and $path -eq '/gw/cad/mesh') {   # the mesh models set up in config\mesh-models.json (gw\mesh.ps1)
        $list = @(foreach ($x in @(Mesh-Models)) { [ordered]@{ id = $x.id; name = $x.name; input = $x.input; note = $x.note; ready = $x.ready; problem = $x.problem } })
        Send-Json $ctx 200 @{ models = $list; config = $MeshCfgFile; cad = (Cad-Installed) }; return $true
    }
    if ($m -eq 'POST' -and $path -eq '/gw/cad') {
        $data = Read-Json $ctx
        if ($data['mesh']) { Handle-Mesh $ctx $data; return $true }   # a mesh model: no CadQuery needed
        if (-not (Cad-Installed)) { Send-Json $ctx 409 @{ error = "The 3D Models engine is not installed. Run $Root\tools\setup-cad.ps1 on your computer." }; return $true }
        if ($data['import'] -is [Collections.IDictionary]) {   # a STEP file opened from the user's device
            $name = (([string]$data['import']['name'] -replace '\\', '/') -replace '^.*/', '') -replace '[<>:"|?*\x00-\x1f]', '' -replace '\s+', ' '
            $ext = [IO.Path]::GetExtension($name).ToLowerInvariant()
            if ($ext -notin '.step', '.stp') { Send-Json $ctx 400 @{ error = 'Open a STEP file (.step or .stp) here. STL, OBJ, 3MF and GLB open in the page itself.' }; return $true }
            $stem = ([IO.Path]::GetFileNameWithoutExtension($name)).Trim(' ', '.'); if (-not $stem) { $stem = 'part' }
            if ($stem.Length -gt 80) { $stem = $stem.Substring(0, 80) }
            $bytes = $null; try { $bytes = [Convert]::FromBase64String([string]$data['import']['data']) } catch {}
            if (-not $bytes -or $bytes.Length -lt 64) { Send-Json $ctx 400 @{ error = 'The file arrived empty or cut off. Choose it again.' }; return $true }
            if (Cad-Running) { Send-Json $ctx 409 @{ error = 'A 3D model is already being made. Wait for it to finish, or cancel it.' }; return $true }
            $limit = 120; if ($data['limit']) { $limit = [Math]::Max(10, [Math]::Min(600, [int]$data['limit'])) }
            $t = Start-Cad '' $null $null $null 1 $limit $true @{ name = "$stem$ext"; bytes = $bytes }
            Send-Json $ctx 202 @{ task = $t.id }; return $true
        }
        $prompt = ([string]$data['prompt']).Trim()
        if ($prompt.Length -gt 4000) { Send-Json $ctx 400 @{ error = 'Keep the description under 4000 characters.' }; return $true }
        $from = $null; $scriptPath = $null
        if ($data['from']) {
            $from = Find-Entry ([string]$data['from'])
            if (-not $from -or [string]$from['kind'] -ne 'cad' -or -not $from['files'] -or -not $from['files']['py']) { Send-Json $ctx 404 @{ error = 'That model is gone from the gallery.' }; return $true }
            $scriptPath = Inside $Out ([string]$from['files']['py'])
            if (-not $scriptPath -or -not (Test-Path -LiteralPath $scriptPath -PathType Leaf)) { Send-Json $ctx 404 @{ error = 'That model''s script file is missing.' }; return $true }
        }
        if (-not $prompt -and -not $from) { Send-Json $ctx 400 @{ error = 'Describe the part to make.' }; return $true }
        $params = $null
        if ($data['params'] -is [Collections.IDictionary] -and $from) {
            $params = [ordered]@{}
            foreach ($k in @($data['params'].Keys | Select-Object -First 100)) {
                $v = $data['params'][$k]
                if ([string]$k -notmatch '^[A-Za-z_][A-Za-z0-9_]{0,60}$') { continue }
                if ($v -is [bool]) { $params[[string]$k] = $v }
                elseif ($v -is [string]) { $params[[string]$k] = $(if ($v.Length -gt 200) { $v.Substring(0, 200) } else { $v }) }
                else { try { $params[[string]$k] = [double]$v } catch {} }
            }
        }
        if (Cad-Running) { Send-Json $ctx 409 @{ error = 'A model is already being made. Wait for it to finish, or cancel it.' }; return $true }
        if ($prompt -and -not (Engine-Ready 'llm')) { Send-Json $ctx 409 @{ error = 'needs-llm' }; return $true }
        if ($prompt -and $EngineRoom -and -not (Inside-Hold 'cad' 'llm')) { Send-Json $ctx 409 @{ error = $InsideBusy }; return $true }
        $tries = 3; if ($data['tries']) { $tries = [Math]::Max(1, [Math]::Min(5, [int]$data['tries'])) }
        $limit = 60; if ($data['limit']) { $limit = [Math]::Max(10, [Math]::Min(600, [int]$data['limit'])) }
        $write = 600; if ($data['write']) { $write = [Math]::Max(60, [Math]::Min(3600, [int]$data['write'])) }
        $think = -not ($data.ContainsKey('think') -and $data['think'] -eq $false)
        $check = -not ($data.ContainsKey('check') -and $data['check'] -eq $false)
        $t = Start-Cad $prompt $from $scriptPath $params $tries $limit $check $null $write $think
        Send-Json $ctx 202 @{ task = $t.id }; return $true
    }
    if ($m -eq 'POST' -and $path -eq '/gw/cad/cancel') {
        $data = Read-Json $ctx
        $t = $Tasks[[string]$data['task']]
        if (-not $t -or $t.kind -ne 'cad') { Send-Json $ctx 404 @{ error = 'unknown task' }; return $true }
        if ($t.status -eq 'running' -and -not $t.cancelAt) {
            [IO.File]::WriteAllText("$($t.status_file).cancel", 'cancel'); $t.cancelAt = Get-Date; $t.progress = "Cancelling$([char]0x2026)"
            Log "cad $($t.id): cancel requested"
        }
        Send-Json $ctx 200 @{ ok = $true }; return $true
    }
    return $false
}
