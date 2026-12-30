# Troubleshooting Northstar

Moved out of `AGENTS.md` (12. Troubleshooting) so assistants only read it when the task needs it. Start with `AGENTS.md`.

Read-only checks to give the user (PowerShell on the host PC):

```powershell
Get-ScheduledTask 'Northstar Gateway' | Select-Object TaskName, State
Get-NetTCPConnection -State Listen -LocalPort 1240,1234,8099,4096,4097,8001,8002,8003 -ErrorAction SilentlyContinue |
  Select-Object LocalPort, @{n='Process';e={(Get-Process -Id $_.OwningProcess -ErrorAction SilentlyContinue).ProcessName}}
Invoke-RestMethod http://127.0.0.1:1240/gw/status | ConvertTo-Json -Depth 4
& 'C:\Program Files\Tailscale\tailscale.exe' status
& 'C:\Program Files\Tailscale\tailscale.exe' serve status
nvidia-smi --query-gpu=memory.used,memory.total,power.draw,utilization.gpu --format=csv
Get-ChildItem C:\Northstar\Engine\logs -File | Sort-Object LastWriteTime -Descending | Select-Object -First 8 Name, LastWriteTime, Length
Get-Content C:\Northstar\Engine\logs\gateway.log -Tail 40
```

| Symptom | Likely cause | Check / do |
|---|---|---|
| Page won't load | Gateway down; or (remote access) the client's Tailscale is off, a VPN is in the way, or the host PC is offline | Single PC: the checks above, then `http://127.0.0.1:1240/`. Remote: Tailscale on, VPN split tunnel, `tailscale status`. Restart the gateway (below) only with OK. |
| Broke right after a deploy | Bad deploy | Roll back from the newest `C:\Northstar\Engine\archive\deploy-*` (below). |
| Page unstyled | Extension rewriting CSS, stale cache | Clean app window, hard refresh. |
| Stuck loading a mode | Engine slow/failed, VRAM held | `/gw/status` → `switching`; tail the engine log; `nvidia-smi`. `mode.ps1 stop`, then pick the mode again. |
| "Waiting for the GPU." (409 `media-busy`) | Another Studio job is running | It starts by itself when that job ends. **Run now instead** stops the other job, and it is lost. |
| Task result missing after a restart | Gateway restart forgets running tasks | Re-run. |
| Code sign-in fails | Wrong login, gate down | Reset with `set-opencode-login.ps1`; `mode.ps1 gate`; `code-gate.log`. |
| Chat won't load with Magnitude as the engine | Magnitude not installed or not found, wrong model ID, first load still tuning, or 8099 taken | The switch error says which. `C:\Northstar\Engine\logs\magnitude-bridge.log`, `magnitude-serve.log`, Magnitude's own `%USERPROFILE%\.magnitude\logs\`; check the model is still listed in Manage > Chat & Code models; raise the load time limit in Manage > Chat & Code engine > More. Back to llama.cpp there if needed. |
| Studio slow or out of GPU memory after Chat on Magnitude | Magnitude still running (it tunes models on the GPU while idle) | Manage > Chat & Code engine > More: "Quit Magnitude when Studio needs the GPU" on; quit the Magnitude app; turn off a self-restarting `magnitude serve` service. |
| Code workspace blank | GPU not in Code mode, OpenCode down | `/gw/status` engine = `code`; click Code again; `opencode.log`. |
| Code says "opens at this PC or from the tailnet address" | Opened under another address (not `http://127.0.0.1:1240`, `localhost` or `https://<publicHost>/`) | At the PC use `http://127.0.0.1:1240`; elsewhere `https://<publicHost>/` (check `northstar.json`). |
| Code at the PC: "Couldn't reach the workspace" | The gate isn't running, or the page was opened through an SSH tunnel that only forwards 1240 | `mode.ps1 gate`; `code-gate.log`; for a tunnel, forward 4097 too. |

Reversible fixes (still ask first):

```powershell
# Restart the gateway
Stop-ScheduledTask -TaskName 'Northstar Gateway'
Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -like '*gateway.ps1*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
Start-Sleep 2; Start-ScheduledTask -TaskName 'Northstar Gateway'; Start-Sleep 4
[bool](Get-NetTCPConnection -LocalPort 1240 -State Listen -ErrorAction SilentlyContinue)

# Stop all GPU engines
powershell -NoProfile -ExecutionPolicy Bypass -File C:\Northstar\Engine\mode.ps1 stop

# Roll back the last deploy (from a second machine: scripts\rollback.ps1 latest). On the PC itself: confirm the folder first, copy, then restart the gateway
$b = Get-ChildItem C:\Northstar\Engine\archive -Directory -Filter 'deploy-*' | Sort-Object Name -Descending | Select-Object -First 1
$b.FullName
Copy-Item "$($b.FullName)\*.ps1" C:\Northstar\Engine\ -Force; Copy-Item "$($b.FullName)\web\*" C:\Northstar\Engine\web\ -Force; Copy-Item "$($b.FullName)\gw\*" C:\Northstar\Engine\gw\ -Force
foreach ($d in 'tools', 'audio') { if (Test-Path "$($b.FullName)\$d") { Copy-Item "$($b.FullName)\$d\*" "C:\Northstar\Engine\$d\" -Force } }
```
