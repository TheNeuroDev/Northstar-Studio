# Model picks for this PC's hardware, from llmfit (github.com/AlexsJones/llmfit, MIT): it reads the GPU, VRAM, RAM and
# CPU and scores its catalogue of open models for fit and speed. Used by the Manage sheet's "Add a model" (web\fit.js);
# kept apart so a first-start screen can use it too. Dot-sourced by gateway.ps1 after gw\models.ps1.
#   GET  /gw/models/fit?use=coding|chat|reasoning|multimodal|general   {installed, system, models:[...]}  llama.cpp
#                                       models that have a GGUF download, best first (llmfit's own order); quality is
#                                       llmfit's quality score and measured a tok/s you measured, both used by web\rank.js
#   POST /gw/models/fit/install         downloads llmfit's newest signed Windows build into <engine>\tools\llmfit
#   POST /gw/models/fit/catalog         gets llmfit's newest model list (its releases lag behind it) from its GitHub
#                                       repo into <engine>\tools\llmfit\catalog.json; install does it too, and so does
#                                       GET /gw/models/fit when the list is a week old or more and a person turned that on (20 s at most)
#   POST /gw/models/fit/weekly {on}     that weekly update on or off (off until you turn it on: <engine>\tools\llmfit\weekly-list; a no-weekly-list from before keeps it off)
#   GET  /gw/models/hf?repo=owner/name  {files:[{path, bytes}]} the GGUF files of a Hugging Face repo
# llmfit is found at <engine>\tools\llmfit\llmfit.exe, else on PATH (any copy you installed yourself, e.g. winget).
# It reads the hardware only and sends nothing anywhere. The newer list is handed to it as its "custom models" file; if you
# keep a custom_models.json of your own for llmfit, yours is used instead. All of it runs off the main loop.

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
    $own = $env:LLMFIT_CUSTOM_MODELS -or (Test-Path -LiteralPath "$env:APPDATA\llmfit\custom_models.json")
    $getList = {
        param($c)
        $txt = $c.GetStringAsync('https://raw.githubusercontent.com/AlexsJones/llmfit/main/llmfit-core/data/hf_models.json').Result
        $n = @($ser.DeserializeObject($txt)).Count
        if ($n -lt 1000) { throw "llmfit's model list looks wrong ($n models). The old one was kept." }
        [void][IO.Directory]::CreateDirectory($dir)
        [IO.File]::WriteAllText("$dir\catalog.json.part", $txt, (New-Object Text.UTF8Encoding $false))
        if ([IO.File]::Exists("$dir\catalog.json")) { [IO.File]::Delete("$dir\catalog.json") }
        [IO.File]::Move("$dir\catalog.json.part", "$dir\catalog.json")
        return $n
    }
    try {
        if ($op -eq 'recommend') {
            # Turned on, and llmfit's model list is a week old or more (or never fetched): get the newest first, so new models and their
            # release dates show without a new Northstar or llmfit. Best effort and quick: offline, or a slow GitHub, keeps
            # the list you have, and it tries again a day later (catalog.tried). Your own custom_models.json is never replaced.
            # Off, as it is until a person turns it on (Manage > Add a model > Update the model list every week): only the button gets it.
            $weekly = [IO.File]::Exists("$dir\weekly-list") -and -not [IO.File]::Exists("$dir\no-weekly-list")
            $old = { param($f, $days) -not [IO.File]::Exists($f) -or ([DateTime]::Now - [IO.File]::GetLastWriteTime($f)).TotalDays -ge $days }
            if (-not $own -and $weekly -and (& $old "$dir\catalog.json" 7) -and (& $old "$dir\catalog.tried" 1)) {
                try { [void][IO.Directory]::CreateDirectory($dir); [IO.File]::WriteAllText("$dir\catalog.tried", '') } catch {}
                try { $c = & $web; $c.Timeout = [TimeSpan]::FromSeconds(20); [void](& $getList $c) } catch {}
            }
            $p = New-Object Diagnostics.Process
            $p.StartInfo.FileName = $exe; $p.StartInfo.UseShellExecute = $false; $p.StartInfo.CreateNoWindow = $true
            $p.StartInfo.RedirectStandardOutput = $true; $p.StartInfo.RedirectStandardError = $true
            # -n = all of them: llmfit's catalogue has over 20,000 models and it cuts the list by its own score before we can
            # drop the ones with no GGUF download, so a small number hides new models.
            $p.StartInfo.Arguments = 'recommend --json --codes --runtime llamacpp -n 1000000' + $(if ($arg) { " --use-case $arg" })
            # Rate against all of the PC's RAM: llmfit counts only what is free right now, so a loaded model would hide the
            # bigger ones. (VRAM is already counted in full.)
            Add-Type -AssemblyName Microsoft.VisualBasic
            $ramMb = [long]((New-Object Microsoft.VisualBasic.Devices.ComputerInfo).TotalPhysicalMemory / 1MB)
            if ($ramMb -gt 0) { $p.StartInfo.Arguments += " --ram ${ramMb}M" }
            $listed = ''
            if (-not $own -and [IO.File]::Exists("$dir\catalog.json")) {
                $p.StartInfo.EnvironmentVariables['LLMFIT_CUSTOM_MODELS'] = "$dir\catalog.json"
                $listed = [IO.File]::GetLastWriteTime("$dir\catalog.json").ToString('yyyy-MM-dd')
            }
            [void]$p.Start(); $errTask = $p.StandardError.ReadToEndAsync(); $txt = $p.StandardOutput.ReadToEnd()
            if (-not $p.WaitForExit(60000)) { try { $p.Kill() } catch {}; throw 'llmfit took over a minute.' }
            if ($p.ExitCode -ne 0) { throw "llmfit failed: $(([string]$errTask.Result).Trim())" }
            # Always answer {installed, system, models}: an empty or odd llmfit answer is a clear error, never a null page.
            $d = $null; try { $d = $ser.DeserializeObject($txt) } catch {}
            if ($d -isnot [Collections.IDictionary] -or $d['system'] -isnot [Collections.IDictionary]) { throw "llmfit answered without a hardware report, so nothing could be rated. Try again." }
            $s = $d['system']; $list = New-Object System.Collections.ArrayList
            foreach ($m in @($d['models'] | Where-Object { $_ -is [Collections.IDictionary] })) {
                $src = @($m['gguf_sources'] | ForEach-Object { [string]$_['repo'] } | Where-Object { $_ })
                if (-not $src.Count -or -not $m['runnable']) { continue }
                [void]$list.Add([ordered]@{ name = [string]$m['name']; params = [string]$m['parameter_count']; params_b = $m['params_b']; moe = [bool]$m['is_moe']
                    category = [string]$m['category']; fit = [string]$m['fit_level']; run = [string]$m['run_mode']; score = $m['score']; tps = $m['estimated_tps']
                    mem = $m['memory_required_gb']; quant = [string]$m['best_quant']; ctx = $m['context_length']; date = [string]$m['release_date']
                    license = [string]$m['license']; caps = [string[]]@($m['capability_ids']); repos = [string[]]$src
                    quality = $(if ($m['score_components']) { $m['score_components']['quality'] }); measured = $m['measured_tps'] })
            }
            $out = [ordered]@{ installed = $true; listed = $listed; weekly = [bool]$weekly; system = [ordered]@{ gpu = [string]$s['gpu_name']; vram_gb = $s['gpu_vram_gb']; ram_gb = $s['total_ram_gb']; backend = [string]$s['backend'] }
                               models = $list.ToArray() }
        } elseif ($op -eq 'catalog') {
            if ($own) { $code = 409; throw 'You keep a custom model list for llmfit, so that one is used.' }
            $n = & $getList (& $web); $out = [ordered]@{ ok = $true; models = [int]$n }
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
            if (-not $own) { try { [void](& $getList $c) } catch {} }   # without it the list built into the release is used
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
    if ($m -eq 'POST' -and $path -eq '/gw/models/fit/catalog') {
        Log 'llmfit: newest model list'
        Start-Work $FitScript @($ctx, 'catalog', $null, $null, $LlmfitDir, $null) | Out-Null; return $true
    }
    if ($m -eq 'POST' -and $path -eq '/gw/models/fit/weekly') {
        $data = Read-Json $ctx; $on = $data['on']
        if ($on -isnot [bool]) { Send-Json $ctx 400 @{ error = 'on must be true or false.' }; return $true }
        try {
            $f = "$LlmfitDir\$(if ($on) { 'weekly-list' } else { 'no-weekly-list' })"; $gone = "$LlmfitDir\$(if ($on) { 'no-weekly-list' } else { 'weekly-list' })"
            if ([IO.File]::Exists($gone)) { [IO.File]::Delete($gone) }
            [void][IO.Directory]::CreateDirectory($LlmfitDir); [IO.File]::WriteAllText($f, '')
            Log "llmfit: weekly model list $(if ($on) { 'on' } else { 'off' })"
            Send-Json $ctx 200 ([ordered]@{ ok = $true; weekly = [bool]$on })
        } catch { Send-Json $ctx 500 @{ error = "Couldn't save that: $($_.Exception.Message)" } }
        return $true
    }
    if ($m -eq 'POST' -and $path -eq '/gw/models/fit/install') {
        Log 'llmfit: install'
        Start-Work $FitScript @($ctx, 'install', $null, $null, $LlmfitDir, $null) | Out-Null; return $true
    }
    return $false
}
