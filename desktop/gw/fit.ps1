# Model picks for this PC's hardware, from llmfit (github.com/AlexsJones/llmfit, MIT): it reads the GPU, VRAM, RAM and
# CPU and scores its catalogue of open models for fit and speed. Used by the Manage sheet's "Add a model" (web\fit.js);
# kept apart so a first-start screen can use it too. Dot-sourced by gateway.ps1 after gw\models.ps1.
#   GET  /gw/models/fit?use=coding|chat|reasoning|multimodal|general   {installed, system, models:[...]}  llama.cpp
#                                       models that have a GGUF download, best first (llmfit's own order)
#   POST /gw/models/fit/install         downloads llmfit's newest signed Windows build into <engine>\tools\llmfit
#   GET  /gw/models/hf?repo=owner/name  {files:[{path, bytes}]} the GGUF files of a Hugging Face repo
# llmfit is found at <engine>\tools\llmfit\llmfit.exe, else on PATH (any copy you installed yourself, e.g. winget).
# It reads the hardware only and sends nothing anywhere. All three run off the main loop.

$LlmfitDir = "$Root\tools\llmfit"
function Find-Llmfit {
    if (Test-Path -LiteralPath "$LlmfitDir\llmfit.exe") { return "$LlmfitDir\llmfit.exe" }
    $c = Get-Command llmfit -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($c) { return [string]$c.Source }
    return $null
}
$FitScript = {
    param($ctx, $op, $arg, $exe, $dir, $token)
    Add-Type -AssemblyName System.Web.Extensions
    $ser = New-Object System.Web.Script.Serialization.JavaScriptSerializer; $ser.MaxJsonLength = [int]::MaxValue
    $code = 200; $out = $null
    $web = {
        Add-Type -AssemblyName System.Net.Http
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        $h = New-Object System.Net.Http.HttpClientHandler; $h.AllowAutoRedirect = $true
        $c = New-Object System.Net.Http.HttpClient $h; $c.Timeout = [TimeSpan]::FromSeconds(120)
        $c.DefaultRequestHeaders.UserAgent.ParseAdd('Northstar-Studio/1.0'); $c
    }
    try {
        if ($op -eq 'recommend') {
            $p = New-Object Diagnostics.Process
            $p.StartInfo.FileName = $exe; $p.StartInfo.UseShellExecute = $false; $p.StartInfo.CreateNoWindow = $true
            $p.StartInfo.RedirectStandardOutput = $true; $p.StartInfo.RedirectStandardError = $true
            # -n = all of them: llmfit's catalogue has over 20,000 models and it cuts the list by its own score before we can
            # drop the ones with no GGUF download, so a small number hides new models.
            $p.StartInfo.Arguments = 'recommend --json --codes --runtime llamacpp -n 1000000' + $(if ($arg) { " --use-case $arg" })
            [void]$p.Start(); $errTask = $p.StandardError.ReadToEndAsync(); $txt = $p.StandardOutput.ReadToEnd()
            if (-not $p.WaitForExit(60000)) { try { $p.Kill() } catch {}; throw 'llmfit took over a minute.' }
            if ($p.ExitCode -ne 0) { throw "llmfit failed: $(([string]$errTask.Result).Trim())" }
            $d = $ser.DeserializeObject($txt); $s = $d['system']; $list = New-Object System.Collections.ArrayList
            foreach ($m in $d['models']) {
                $src = @($m['gguf_sources'] | ForEach-Object { [string]$_['repo'] } | Where-Object { $_ })
                if (-not $src.Count -or -not $m['runnable']) { continue }
                [void]$list.Add([ordered]@{ name = [string]$m['name']; params = [string]$m['parameter_count']; params_b = $m['params_b']; moe = [bool]$m['is_moe']
                    category = [string]$m['category']; fit = [string]$m['fit_level']; run = [string]$m['run_mode']; score = $m['score']; tps = $m['estimated_tps']
                    mem = $m['memory_required_gb']; quant = [string]$m['best_quant']; ctx = $m['context_length']; date = [string]$m['release_date']
                    license = [string]$m['license']; caps = [string[]]@($m['capability_ids']); repos = [string[]]$src })
            }
            $out = [ordered]@{ installed = $true; system = [ordered]@{ gpu = [string]$s['gpu_name']; vram_gb = $s['gpu_vram_gb']; ram_gb = $s['total_ram_gb']; backend = [string]$s['backend'] }
                               models = $list.ToArray() }
        } elseif ($op -eq 'files') {
            $c = & $web
            $m = New-Object System.Net.Http.HttpRequestMessage 'GET', "https://huggingface.co/api/models/$arg/tree/main?recursive=true"
            if ($token) { $m.Headers.Authorization = New-Object System.Net.Http.Headers.AuthenticationHeaderValue 'Bearer', $token }
            $r = $c.SendAsync($m).Result
            if (-not $r.IsSuccessStatusCode) { $code = 502; throw "Hugging Face said HTTP $([int]$r.StatusCode) for $arg." }
            $files = @(foreach ($f in $ser.DeserializeObject($r.Content.ReadAsStringAsync().Result)) {
                if ([string]$f['type'] -eq 'file' -and ([string]$f['path']) -like '*.gguf') {
                    [ordered]@{ path = [string]$f['path']; bytes = [long]$(if ($f['lfs']) { $f['lfs']['size'] } else { $f['size'] }) } } })
            $out = [ordered]@{ repo = $arg; files = $files }
        } else {
            # install: the newest release that has a Windows build (signed builds can lag a release), checked against its .sha256.
            $c = & $web; $tag = $null
            $h2 = New-Object System.Net.Http.HttpClientHandler; $h2.AllowAutoRedirect = $false
            $c2 = New-Object System.Net.Http.HttpClient $h2; $c2.DefaultRequestHeaders.UserAgent.ParseAdd('Northstar-Studio/1.0')
            $loc = $c2.GetAsync('https://github.com/AlexsJones/llmfit/releases/latest').Result.Headers.Location
            if ($loc -and "$loc" -match '/tag/(v\d+)\.(\d+)\.(\d+)$') { $tag = @([int]$Matches[1].Substring(1), [int]$Matches[2], [int]$Matches[3]) }
            if (-not $tag) { throw 'Could not find the newest llmfit release on GitHub.' }
            $zip = $null
            foreach ($patch in @($tag[2]..[Math]::Max(0, $tag[2] - 3))) {
                $v = "v$($tag[0]).$($tag[1]).$patch"; $u = "https://github.com/AlexsJones/llmfit/releases/download/$v/llmfit-$v-x86_64-pc-windows-msvc.zip"
                $r = $c.GetAsync($u).Result
                if ($r.IsSuccessStatusCode) { $zip = $r.Content.ReadAsByteArrayAsync().Result; $ver = $v; $sumUrl = "$u.sha256"; break }
            }
            if (-not $zip) { throw 'No Windows build of llmfit found in its last releases. Install it yourself (winget install AlexsJones.llmfit) and try again.' }
            $sum = ([string]$c.GetStringAsync($sumUrl).Result).Trim().Split(' ')[0].ToLowerInvariant()
            $got = -join ([Security.Cryptography.SHA256]::Create().ComputeHash($zip) | ForEach-Object { $_.ToString('x2') })
            if ($sum -ne $got) { throw 'The llmfit download did not match its checksum. Nothing was installed.' }
            Add-Type -AssemblyName System.IO.Compression
            $za = New-Object IO.Compression.ZipArchive (New-Object IO.MemoryStream (, $zip))
            $e = @($za.Entries | Where-Object { $_.Name -eq 'llmfit.exe' })[0]
            if (-not $e) { throw 'The llmfit download had no llmfit.exe.' }
            [void][IO.Directory]::CreateDirectory($dir)
            $fs = [IO.File]::Create("$dir\llmfit.exe.part"); try { $e.Open().CopyTo($fs) } finally { $fs.Dispose() }
            if ([IO.File]::Exists("$dir\llmfit.exe")) { [IO.File]::Delete("$dir\llmfit.exe") }
            [IO.File]::Move("$dir\llmfit.exe.part", "$dir\llmfit.exe")
            $out = [ordered]@{ ok = $true; version = $ver }
        }
    } catch {
        $e = $_.Exception; while ($e.InnerException) { $e = $e.InnerException }
        if ($code -eq 200) { $code = 500 }; $out = @{ error = [string]$e.Message }
    }
    $res = $ctx.Response
    # Plain types only above: JavaScriptSerializer stops on PowerShell's wrapped pipeline arrays ("circular reference").
    # If it fails anyway, say so instead of sending an empty answer.
    try { $txt = $ser.Serialize($out) } catch { $code = 500; $txt = $ser.Serialize(@{ error = "Could not send llmfit's answer: $($_.Exception.Message)" }) }
    try {
        $buf = [Text.Encoding]::UTF8.GetBytes($txt)
        $res.StatusCode = $code; $res.ContentType = 'application/json; charset=utf-8'; $res.ContentLength64 = $buf.Length
        $res.OutputStream.Write($buf, 0, $buf.Length)
    } catch {} finally { try { $res.Close() } catch {} }
}
$FitUses = 'general', 'chat', 'coding', 'reasoning', 'multimodal'

function Handle-Fit($ctx, $m, $path) {
    $q = [Web.HttpUtility]::ParseQueryString($ctx.Request.Url.Query)
    if ($m -eq 'GET' -and $path -eq '/gw/models/fit') {
        $use = [string]$q['use']; if ($use -and $use -notin $FitUses) { Send-Json $ctx 400 @{ error = "use must be one of $($FitUses -join ', ')." }; return $true }
        $exe = Find-Llmfit
        if (-not $exe) { Send-Json $ctx 200 ([ordered]@{ installed = $false; models = @() }); return $true }
        Start-Work $FitScript @($ctx, 'recommend', $use, $exe, $LlmfitDir, $null) | Out-Null; return $true
    }
    if ($m -eq 'GET' -and $path -eq '/gw/models/hf') {
        $repo = [string]$q['repo']
        if ($repo -notmatch '^[\w.-]+/[\w.-]+$' -or $repo -match '\.\.') { Send-Json $ctx 400 @{ error = 'repo must look like owner/name.' }; return $true }
        $token = if (Test-Path -LiteralPath $HfTokenFile) { ([IO.File]::ReadAllText($HfTokenFile)).Trim() } else { $null }
        Start-Work $FitScript @($ctx, 'files', $repo, $null, $null, $token) | Out-Null; return $true
    }
    if ($m -eq 'POST' -and $path -eq '/gw/models/fit/install') {
        Log 'llmfit: install'
        Start-Work $FitScript @($ctx, 'install', $null, $null, $LlmfitDir, $null) | Out-Null; return $true
    }
    return $false
}
