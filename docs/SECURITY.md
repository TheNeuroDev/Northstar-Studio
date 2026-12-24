# Security checklist

How Northstar is protected, and how to check it on your own PC. Run these after installing, after changing Tailscale or
Windows settings, and before trusting a new device on your tailnet. Every command is read-only.

| Layer | What protects it | Check (PowerShell on the host PC) | Expected |
|---|---|---|---|
| Who can reach the page | The gateway answers only its own PC (`gw\http.ps1` `Begin-Request`, loopback check, before any request body is read). It listens on `http://+:1240/`, but only answers the host names `127.0.0.1`, `localhost` and your `publicHost`: a web page whose own name was pointed at this PC (DNS rebinding) is refused, so it can't read chats or files. | From another PC on your LAN: `curl http://<host-pc-lan-ip>:1240/gw/status` | `403` |
| Remote access | `tailscale serve` (tailnet only). Never `funnel`. | `tailscale serve status`; `tailscale funnel status` | both entries say "(tailnet only)" |
| Who on the tailnet | Your tailnet's access rules (admin console), and `allowedTailnetUsers` in `northstar.json`: when set, only those Tailscale accounts get in through `tailscale serve` (it adds `Tailscale-User-Login` and removes any copy a client sent; tagged devices have none, so they're refused). Empty = anyone you let reach this PC has full control of Northstar. Another Windows user or program on the PC is refused unless `allowOtherWindowsUsers` is true (`gw\agentguard.ps1` `Test-Access`). Open `/gw/whoami` on a device to see its login. | Admin console > Access controls | only your own devices reach the host PC on 443 / 8443. Optional: remove the `funnel` node attribute so it can't be turned on by mistake. |
| Who on the tailnet | Your tailnet's access rules (admin console). Anyone you let reach this PC has full control of Northstar. | Admin console > Access controls | only your own devices reach the host PC on 443 / 8443. Optional: remove the `funnel` node attribute so it can't be turned on by mistake. |
| Switches that loosen the wall | Turning the Code fence off, admin on, shell without asking, giving the agent a folder, a program add-on, and changing Magnitude's program are only allowed at the host PC, by the Windows user Northstar runs as (traced like Uninstall, `gw\setup.ps1` `Test-RiskyChangeAllowed`). A phone, the laptop or another Windows account gets `403`; turning them back off works from anywhere. `"ownerOnlySwitches": false` in `northstar.json` allows them everywhere. | From your phone: Code > Settings > turn the fence off | refused with a message |
| Host names | Every answer carries `X-Frame-Options: SAMEORIGIN` (no other site can frame Delete or Uninstall) and `Referrer-Policy: same-origin`. Another host name gets `403` before routing. | `curl -H "Host: evil.example" http://127.0.0.1:1240/gw/status` | `403` |
| Cross-site requests | POSTs need the page's own Origin: a host Northstar serves, on the very address the request came in on, so another app's page on `localhost` is refused too. Only the Code agent's `remember`, `notify` and `studio_job` calls carry none, each only while its switch is on. | `Invoke-WebRequest -Method POST http://127.0.0.1:1240/gw/memory/add -Headers @{Origin='https://evil.example'}` | `403`, nothing saved |
| Code workspace | Sign-in gate on 8443 (30-day cookie), OpenCode only on 127.0.0.1:4096. | `curl.exe -s -o NUL -w "%{http_code}" http://127.0.0.1:4097/` | `401` |
| Engines | Every engine binds 127.0.0.1. | `Get-NetTCPConnection -State Listen \| ? LocalPort -in 1234,4096,4097,8001,8002,8003,8099` | `LocalAddress` 127.0.0.1 |
| Secrets | `C:\Northstar\Engine\secrets` readable by you, Administrators and SYSTEM only (docs/SECRETS.md). | `icacls C:\Northstar\Engine\secrets` | no Users / Everyone / NorthstarAgent entries |
| The Code agent | Optional agent user + wall (docs/CODE.md); the gateway refuses every request from it except the switches you turned on. | `powershell -File C:\Northstar\Engine\tools\agent-sandbox-test.ps1` | every probe PASS |
| Uploads and imports | Paths stay inside their folder; size caps; a write that would leave less than 5 GB free is refused (Code uploads, GitHub imports, Clip uploads). | | |
| The repo | No secrets or personal values committed. | `scripts\check-before-push.ps1` (runs gitleaks when installed: `winget install gitleaks.gitleaks`) | OK |

Not covered, by design: the agent's shell commands can use the internet, and anything you run on your own Windows user
can read what you can. Those are your switches (Code > Settings), not limits Northstar sets for you.
