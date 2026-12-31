# Throwaway: the README's own line from main on a clean Windows, then Next with Chat ticked, a small model and one message. Never merged.
$ErrorActionPreference = 'Continue'
Copy-Item "$env:SystemRoot\System32\where.exe" "$env:SystemRoot\System32\nvidia-smi.exe"
$url = 'http://127.0.0.1:1240'; $eng = 'C:\Northstar\Engine'
$env:PASTE = [regex]::Match((Invoke-RestMethod 'https://raw.githubusercontent.com/TheNeuroDev/Northstar-Studio/main/README.md'), 'irm https://\S+ \| iex').Value; "pasted: $env:PASTE"
"C: $([Math]::Round((Get-PSDrive C).Free / 1GB)) GB free"
function Got { [long](Get-NetAdapterStatistics | Sort-Object ReceivedBytes -Descending | Select-Object -First 1).ReceivedBytes }
function Post($p, $b) { try { $r = Invoke-WebRequest -UseBasicParsing "$url$p" -Method Post -Body ($b | ConvertTo-Json) -ContentType 'application/json' -Headers @{ Origin = $url } -TimeoutSec 60; "$($r.StatusCode) $($r.Content)" } catch { "$($_.Exception.Message) $($_.ErrorDetails.Message)" } }
function Status { try { Invoke-RestMethod "$url/gw/status" -TimeoutSec 10 } catch { $null } }
$names = "$env:RUNNER_TEMP\names.txt"; Clear-DnsClientCache
$watch = Start-Process powershell.exe "-NoProfile -Command `"while (`$true) { Get-DnsClientCache | ForEach-Object { `$_.Entry } | Add-Content '$names'; Start-Sleep -Milliseconds 700 }`"" -WindowStyle Hidden -PassThru
$got = Got; $t = [Diagnostics.Stopwatch]::StartNew(); function S { "$([Math]::Round($t.Elapsed.TotalSeconds, 1)) s " }
$win = Start-Process powershell.exe '-NoProfile -NoExit -ExecutionPolicy Restricted -Command "$null = Start-Transcript D:\win.txt; iex $env:PASTE"' -PassThru
while ($t.Elapsed.TotalSeconds -lt 120 -and -not (Status)) { Start-Sleep -Milliseconds 200 }; "$(S) PAGE $([bool](Status))"
$null = $win.WaitForExit(60000); "$(S) TERMINAL CLOSED $($win.HasExited)"
$b = Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -like '*127.0.0.1:1240*' -and $_.Name -match 'edge|explorer|chrome' } | Select-Object -First 1; "BROWSER $($b.Name)"
Start-Sleep 40; $st = Status
"$(S) AT THE FEATURES: received $([Math]::Round(((Got) - $got) / 1e6)) MB, waiting parts $(@($st.install.parts | Where-Object { $_ }).Count), engine files $(@(Get-ChildItem "$eng\install", "$eng\llama.cpp" -Recurse -File -ErrorAction SilentlyContinue).Count), Northstar $([Math]::Round((Get-ChildItem C:\Northstar -Recurse -File -Force | Measure-Object Length -Sum).Sum / 1e6, 1)) MB, version $(Get-Content "$eng\VERSION" -Raw)"
"LOOKED UP: $(@(Get-Content $names | Sort-Object -Unique) -join ', ')"
$n = $t.Elapsed.TotalSeconds; "$(S) NEXT: $(Post '/gw/install' @{ key = 'llm'; do = 'add' })"
"$(S) MODEL: $(Post '/gw/models/download' @{ kind = 'llm'; url = 'https://huggingface.co/Qwen/Qwen2.5-0.5B-Instruct-GGUF/resolve/main/qwen2.5-0.5b-instruct-q4_k_m.gguf'; use = @('chat', 'code'); group = 'try'; count = 1; main = $true })"
while ($t.Elapsed.TotalSeconds -lt $n + 240 -and -not (Status).installed.llm) { Start-Sleep -Milliseconds 400 }; "$(S) CHAT'S ENGINE IN: $((Status).installed.llm), $([Math]::Round($t.Elapsed.TotalSeconds - $n, 1)) s after Next; parts asked for: $((Get-ChildItem "$eng\install\*.json").BaseName -join ',')"
while ($t.Elapsed.TotalSeconds -lt $n + 300 -and (Status).chat_model -notmatch 'qwen') { Start-Sleep -Milliseconds 500 }; "$(S) MODEL IN USE: $((Status).chat_model)"
"$(S) USE: $(Post '/gw/use' @{ engine = 'llm' })"
$u = $t.Elapsed.TotalSeconds; while ($t.Elapsed.TotalSeconds -lt $u + 150) { $st = Status; if ($st.engine -eq 'llm' -and $st.ready) { break }; if ($st.switching.stage -eq 'error') { break }; Start-Sleep 1 }
"$(S) LOADED: $($st.engine) ready=$($st.ready) error=$($st.switching.error)"
$sid = 's_' + [guid]::NewGuid().ToString('N')
$body = @{ model = 'northstar-chat'; stream = $true; max_tokens = 40; messages = @(@{ role = 'user'; content = 'Say hello in one short sentence.' }) } | ConvertTo-Json -Depth 5
try { $r = Invoke-WebRequest -UseBasicParsing "$url/gw/llm/start?id=$sid" -Method Post -Body $body -ContentType 'application/json' -Headers @{ Origin = $url; 'X-Northstar-Chat' = 'probe' } -TimeoutSec 60; "$(S) SENT $($r.StatusCode)" } catch { "$(S) SEND: $($_.Exception.Message) $($_.ErrorDetails.Message)" }
$a = & curl.exe -s -N --max-time 60 "$url/gw/llm/stream/$sid"
"$(S) ANSWER: $(@($a | Where-Object { $_ -match '^data: \{' } | ForEach-Object { try { ($_.Substring(6) | ConvertFrom-Json).choices[0].delta.content } catch {} }) -join '')"
"raw: $(($a | Select-Object -First 4) -join ' ' )"
'== window'; Get-Content D:\win.txt | Select-Object -Skip 18
'== llama-server.log'; Get-Content "$eng\logs\llama-server.log" -Tail 25 -ErrorAction SilentlyContinue
'== gateway.log'; Get-Content "$eng\logs\gateway.log" -Tail 40 -ErrorAction SilentlyContinue
Stop-Process -Id $watch.Id -Force; exit 0
