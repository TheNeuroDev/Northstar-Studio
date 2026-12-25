# Voice Control's gateway side on the real gateway.ps1, from a scratch copy on a spare port with a stand-in for llama-server:
# who gets in with the key, what the key can't do, what the page sees, and the real bridge checking in.
#   powershell -File tests\voice_control_test.ps1 [path to python.exe]
# Safe next to a running Northstar: own port, own folders, no leftover-process clean-up, no power sampler (like gateway_start_test.ps1).
param([string]$Python = '')
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Net.Http
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
function Free-Port { $l = New-Object Net.Sockets.TcpListener ([Net.IPAddress]::Loopback, 0); $l.Start(); $p = $l.LocalEndpoint.Port; $l.Stop(); $p }
$tmp = Join-Path $env:TEMP "ns-voice-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
$root = "$tmp\Engine"; $u8 = New-Object Text.UTF8Encoding $false; $gwProc = $null; $llm = $null; $fake = $null
$port = Free-Port; $llmPort = Free-Port; $base = "http://127.0.0.1:$port"
$http = New-Object Net.Http.HttpClient; $http.Timeout = [TimeSpan]::FromSeconds(20)
# One request -> @{ code; body; json }
function Call($method, $path, $body, $headers = @{}) {
    $q = New-Object Net.Http.HttpRequestMessage (New-Object Net.Http.HttpMethod $method), "$base$path"
    foreach ($k in $headers.Keys) { [void]$q.Headers.TryAddWithoutValidation($k, [string]$headers[$k]) }
    if ($null -ne $body) { $q.Content = New-Object Net.Http.StringContent $body, $u8, 'application/json' }
    $r = $http.SendAsync($q).Result; $t = $r.Content.ReadAsStringAsync().Result
    $j = $null; try { $j = $t | ConvertFrom-Json } catch {}
    return @{ code = [int]$r.StatusCode; body = $t; json = $j }
}
try {
    New-Item -ItemType Directory -Force $tmp | Out-Null
    $repo = Split-Path -Parent $PSScriptRoot
    Copy-Item -LiteralPath "$repo\desktop" -Destination $root -Recurse
    Get-ChildItem -LiteralPath "$root\config" -Filter '*.json' | Remove-Item
    [IO.File]::WriteAllText("$root\config\paths.json", (@{ code = "$tmp\Code"; studio = "$tmp\Studio"; chats = "$tmp\Chats" } | ConvertTo-Json), $u8)
    $src = [IO.File]::ReadAllText("$root\gateway.ps1"); $first = "`$ErrorActionPreference = 'Stop'"
    $swap = [ordered]@{ '$Port   = 1240' = "`$Port   = $port"; '"http://+:$Port/"' = '"http://127.0.0.1:$Port/"'; "'http://127.0.0.1:8099'" = "'http://127.0.0.1:$llmPort'" }
    foreach ($k in $swap.Keys) { if (-not $src.Contains($k)) { throw "gateway.ps1 no longer has: $k" }; $src = $src.Replace($k, $swap[$k]) }
    [IO.File]::WriteAllText("$root\gateway.ps1", $src.Insert($src.IndexOf($first), "function Get-CimInstance { }`r`n"), $u8)
    $en = [IO.File]::ReadAllText("$root\gw\energy.ps1"); [IO.File]::WriteAllText("$root\gw\energy.ps1", $en.Replace('$EnergyHandle = $EnergyPs.BeginInvoke()', ''), $u8)

    # Stands in for llama-server: answers with the path and body it got, and whether it saw the key.
    $llm = New-Object Net.HttpListener; $llm.Prefixes.Add("http://127.0.0.1:$llmPort/"); $llm.Start()
    $fake = [PowerShell]::Create().AddScript({ param($l) while ($l.IsListening) { try { $c = $l.GetContext()
        $b = (New-Object IO.StreamReader $c.Request.InputStream).ReadToEnd()
        $o = [Text.Encoding]::UTF8.GetBytes((ConvertTo-Json -Compress @{ path = $c.Request.Url.AbsolutePath; got = $b; auth = [string]$c.Request.Headers['Authorization'] }))
        $c.Response.ContentType = 'application/json'; $c.Response.OutputStream.Write($o, 0, $o.Length); $c.Response.Close() } catch {} } }).AddArgument($llm)
    [void]$fake.BeginInvoke()

    $gwProc = Start-Process powershell.exe -ArgumentList "-NoProfile -NonInteractive -ExecutionPolicy Bypass -File `"$root\gateway.ps1`"" -RedirectStandardOutput "$tmp\out.txt" -RedirectStandardError "$tmp\err.txt" -WindowStyle Hidden -PassThru
    $up = $false; $until = (Get-Date).AddSeconds(90)
    while (-not $up -and (Get-Date) -lt $until -and -not $gwProc.HasExited) { try { $up = (Call GET '/gw/voice-control').code -eq 200 } catch { Start-Sleep -Milliseconds 400 } }
    Check 'the gateway starts and answers' $up
    if (-not $up) { [IO.File]::ReadAllText("$tmp\err.txt") -split "`r?`n" | Select-Object -First 8 | ForEach-Object { "       $_" }; throw 'no gateway' }

    $page = @{ Origin = $base }; $chat = '/gw/voice-control/v1/chat/completions'; $hello = '/gw/voice-control/hello'; $me = '{"name":"Test laptop","freefall":true,"version":"0.2.0","locked":false}'
    $s = (Call GET '/gw/voice-control').json
    Check 'off until someone sets it up: no key, no computers, phones kept out' ($s.key -eq $false -and @($s.computers).Count -eq 0 -and $s.phoneCheck -eq $true)
    Check 'without a key nothing gets in' ((Call POST $hello $me).code -eq 401 -and (Call POST $chat '{}').code -eq 401 -and (Call GET '/gw/voice-control/v1/models').code -eq 401)
    Check 'an empty or made-up key is refused' ((Call POST $hello $me @{ Authorization = 'Bearer ' }).code -eq 401 -and (Call POST $hello $me @{ Authorization = 'Bearer vc_' + ('0' * 64) }).code -eq 401)
    Check 'only the page can make a key' ((Call POST '/gw/voice-control/key' '{}').code -eq 403 -and (Call POST '/gw/voice-control/key' '{}' @{ Origin = 'http://127.0.0.1:3000' }).code -eq 403)
    $k = (Call POST '/gw/voice-control/key' '{}' $page).json; $key = [string]$k.new; $auth = @{ Authorization = "Bearer $key" }
    Check 'the page gets a new key once' ($key -cmatch '^vc_[0-9a-f]{64}$' -and $k.key -eq $true -and (Call GET '/gw/voice-control').body -notmatch 'vc_')
    Check 'the key itself is not kept on disk' (-not (Get-ChildItem "$root\secrets", "$root\logs", "$root\config" -Recurse -File -ErrorAction SilentlyContinue | Where-Object { [IO.File]::ReadAllText($_.FullName).Contains($key) }))
    $r = Call POST $chat '{"messages":[]}' $auth
    Check 'Freefall reaches the model with it, on the right path' ($r.code -eq 200 -and $r.json.path -eq '/v1/chat/completions' -and ($r.json.got | ConvertFrom-Json).PSObject.Properties['messages'])
    Check 'with thinking off' (($r.json.got | ConvertFrom-Json).chat_template_kwargs.enable_thinking -eq $false)
    $big = '{"messages":[{"role":"user","content":"' + ('A' * 3000000) + [char]0xE9 + '"}]}'; $g = (Call POST $chat $big $auth).json.got | ConvertFrom-Json
    Check 'a screenshot-sized request arrives whole' ($g.messages[0].content.Length -eq 3000001 -and $g.messages[0].content.EndsWith([string][char]0xE9))
    [void](Call POST '/gw/voice-control/settings' '{"thinking":true}' $page)
    Check 'unless it is switched on: then the request is passed on unchanged' ((Call POST $chat '{"messages":[]}' $auth).json.got -eq '{"messages":[]}' -and (Call GET '/gw/voice-control').json.phoneCheck -eq $true)
    [void](Call POST '/gw/voice-control/settings' '{"thinking":false}' $page)
    # Freefall's own model: stand-in files, recognised by name.
    New-Item -ItemType Directory -Force "$root\models" | Out-Null
    foreach ($n in 'Small.gguf', 'Small-mmproj.gguf', 'Blind.gguf') { [IO.File]::WriteAllText("$root\models\$n", 'x') }
    $ms = @((Call GET '/gw/voice-control/models').json.models)
    Check 'only models that can see are offered' ($ms.Count -eq 1 -and $ms[0].path -eq 'Small.gguf' -and $ms[0].now -eq $false)
    Check 'one that cannot, or a made-up path, is refused' ((Call POST '/gw/voice-control/settings' '{"model":"Blind.gguf"}' $page).code -eq 400 -and (Call POST '/gw/voice-control/settings' '{"model":"..\\..\\Small.gguf"}' $page).code -eq 400 -and -not (Test-Path "$root\config\freefall-model.json"))
    $s = (Call POST '/gw/voice-control/settings' '{"model":"Small.gguf"}' $page).json; $fm = Get-Content "$root\config\freefall-model.json" -Raw | ConvertFrom-Json
    Check 'a picked one is saved with its vision file' ($s.model -eq 'Small' -and $s.loaded -eq $false -and $fm.gguf -like '*\Small.gguf' -and $fm.mmproj -like '*\Small-mmproj.gguf' -and $fm.cpu_moe -eq -1)
    Check 'and the model list says who uses it' (((Call GET '/gw/models').json.llm.files | Where-Object { $_.name -eq 'Small.gguf' }).used -contains 'Voice Control')
    Check 'a rename keeps it' ((Call POST '/gw/models/rename' '{"kind":"llm","path":"Small.gguf","to":"Tiny.gguf"}' $page).code -eq 200 -and (Get-Content "$root\config\freefall-model.json" -Raw | ConvertFrom-Json).gguf -like '*\Tiny.gguf')
    Check 'Same as Chat removes it' ((Call POST '/gw/voice-control/settings' '{"model":""}' $page).json.model -eq '' -and -not (Test-Path "$root\config\freefall-model.json"))
    Check 'and the key is not passed on' ($r.json.auth -eq '')
    Check 'the model list too' ((Call GET '/gw/voice-control/v1/models' $null $auth).json.path -eq '/v1/models')
    Check 'a web page with the key is still refused' ((Call POST $hello $me ($auth + $page)).code -eq 401 -and (Call POST $chat '{}' ($auth + @{ Origin = 'http://evil.example' })).code -eq 401)
    $other = [ordered]@{ '/llm/v1/chat/completions' = '{}'; '/gw/voice-control/key' = '{"remove":true}'; '/gw/voice-control/settings' = '{"phoneCheck":false}'; '/gw/use' = '{}'; '/gw/llm/start' = '{}'; '/gw/code/save' = '{}'; '/gw/setup' = '{}' }
    $let = @($other.Keys | Where-Object { (Call POST $_ $other[$_] $auth).code -ne 403 })
    Check "the key opens nothing else$(if ($let) { ': let through ' + ($let -join ', ') })" (-not $let)
    # Saving a memory note takes no Origin while its switch is on (the Code agent's tool, gw\memory.ps1): the key must change nothing.
    Check 'and changes nothing where no Origin is needed' ((Call POST '/gw/memory/add' '{}' $auth).code -eq (Call POST '/gw/memory/add' '{}').code)
    Check 'look-alike paths are not let through' ((Call POST '/gw/voice-control/v1/completions' '{}' $auth).code -eq 403 -and (Call POST '/GW/voice-control/hello' $me $auth).code -eq 403 -and (Call POST "$chat/../../../../llm/v1/chat/completions" '{}' $auth).code -eq 403)
    Check 'a hello shows the computer' ((Call POST $hello $me $auth).code -eq 200)
    $c = @((Call GET '/gw/voice-control').json.computers)
    Check 'with its state' ($c.Count -eq 1 -and $c[0].name -eq 'Test laptop' -and $c[0].online -eq $true -and $c[0].freefall -eq $true -and $c[0].version -eq '0.2.0' -and $c[0].locked -eq $false)
    [void](Call POST $hello '{"name":"Test laptop","version":"<b>"}' $auth); $c = @((Call GET '/gw/voice-control').json.computers)
    Check 'unknown lock state counts as locked, a bad version is dropped' ($c[0].locked -eq $true -and $c[0].version -eq '' -and $c[0].freefall -eq $false)
    Check 'bad hellos are refused' ((Call POST $hello '{}' $auth).code -eq 400 -and (Call POST $hello 'not json' $auth).code -eq 400 -and (Call POST $hello '[1]' $auth).code -eq 400 -and (Call POST $hello ('{"name":"' + ('x' * 41) + '"}') $auth).code -eq 400)
    foreach ($i in 1..12) { [void](Call POST $hello "{`"name`":`"pc$i`"}" $auth) }
    Check 'at most 8 computers are remembered' (@((Call GET '/gw/voice-control').json.computers).Count -eq 8)
    Check 'the phone check can be turned off, and stays off' ((Call POST '/gw/voice-control/settings' '{"phoneCheck":false}' $page).json.phoneCheck -eq $false -and [IO.File]::ReadAllText("$root\config\northstar.json") -match '"phoneCheck"\s*:\s*false' -and (Call GET '/gw/voice-control').json.phoneCheck -eq $false)
    Check 'and takes only true or false' ((Call POST '/gw/voice-control/settings' '{"phoneCheck":"no"}' $page).code -eq 400)
    $k2 = [string](Call POST '/gw/voice-control/key' '{}' $page).json.new
    Check 'a new key replaces the old one' ((Call POST $hello $me $auth).code -eq 401 -and (Call POST $hello $me @{ Authorization = "Bearer $k2" }).code -eq 200)
    if ($Python) {
        # The real bridge, from a copy of its folder so no real settings are read.
        New-Item -ItemType Directory "$tmp\laptop\laptop" -Force | Out-Null; Copy-Item "$repo\laptop\voice_bridge.py" "$tmp\laptop\laptop"
        [IO.File]::WriteAllText("$tmp\laptop\northstar.config.json", (@{ publicUrl = $base; voiceControl = @{ key = $k2 } } | ConvertTo-Json), $u8)
        $watch = Start-Process powershell.exe -ArgumentList '-NoProfile -Command Start-Sleep 60' -WindowStyle Hidden -PassThru
        $b = Start-Process $Python -ArgumentList "-B `"$tmp\laptop\laptop\voice_bridge.py`" --parent $($watch.Id)" -WindowStyle Hidden -PassThru; $null = $b.Handle
        $name = [Net.Dns]::GetHostName(); $name = $name.Substring(0, [Math]::Min(40, $name.Length)); $seen = $false
        foreach ($i in 1..40) { if (@((Call GET '/gw/voice-control').json.computers | Where-Object { $_.name -eq $name -and $_.online }).Count) { $seen = $true; break }; Start-Sleep -Milliseconds 250 }
        Check 'the real bridge checks in' $seen
        Stop-Process -Id $watch.Id -Force
        $gone = $b.WaitForExit(10000); if (-not $gone) { Stop-Process -Id $b.Id -Force }
        Check 'and ends when the launcher does' $gone
    } else { '  skipped the real bridge: no Python given' }
    Check 'removing the key shuts it all' ((Call POST '/gw/voice-control/key' '{"remove":true}' $page).json.key -eq $false -and (Call POST $hello $me @{ Authorization = "Bearer $k2" }).code -eq 401 -and @((Call GET '/gw/voice-control').json.computers).Count -eq 0)
} catch { "  FAIL stopped: $_"; $fails++ } finally {
    if ($gwProc -and -not $gwProc.HasExited) { & taskkill.exe /PID $gwProc.Id /T /F 2>$null | Out-Null }   # only the copy started here
    if ($llm) { $llm.Close() }; if ($fake) { $fake.Stop(); $fake.Dispose() }
    Start-Sleep -Milliseconds 500; Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
if ($fails) { Write-Host "voice_control_test: $fails failed"; exit 1 } else { Write-Host 'voice_control_test: all passed'; exit 0 }
