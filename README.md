# Northstar Studio

**Your Private, Self hosted AI Dashboard - Chat, Code, Image, Video, Music, and Voice**

One PC with a GPU is all you need: it runs the models and serves the page at `http://127.0.0.1:1240/`.
Optionally, reach it from your phone or another computer over Tailscale.
Everything stays on your own machines: models, outputs, chats, logins.

Three modes in one dark, phone-friendly web page:

- **Studio**: images, image edits, upscales, (experimental) video, voice cloning, music.
- **Chat**: a private chat with your local LLM. History is saved on your desktop.
- **Code**: an AI coding workspace (OpenCode) with one folder per project, with the model's file tools fenced to that folder. Run `tools\setup-agent-user.ps1` once (as administrator) to wall the agent in for real: it then runs as its own Windows user, and Windows blocks its file tools, shell commands and add-ons outside the Code folder and any extra folders you add. Every guard can be switched off in Code > Settings > Advanced.

This repo is a **template**. It holds the code only. You bring your own models, secrets and (if you want remote access) network names. Northstar runs local models only; it does not use cloud AI services.

---

## How it fits together

Optional remote access is shown on the left. With one PC you skip it and open the page on that PC.

```
 laptop / phone  ──(Tailscale, private)──►  desktop PC ("Data Center")
   browser or                                 gateway.ps1  :1240  (serves the page, switches engines)
   NorthstarLauncher.pyw                           ├─ sd-server   :1234  images / video  (stable-diffusion.cpp)
                                               ├─ llama-server:8099  chat + code LLM (llama.cpp)
                                               ├─ voice       :8002  Chatterbox-Turbo
                                               ├─ music       :8001  ACE-Step 1.5
                                               └─ OpenCode    :4096  behind the sign-in gate :4097
```

- One GPU engine runs at a time. The page switches them for you.
- The gateway only answers `127.0.0.1`. `tailscale serve` publishes it to your tailnet over HTTPS. Nothing is open to the internet.

## What you need

- **One PC**: Windows 10/11, NVIDIA GPU, free disk for models (size depends on the models you pick).
- **Optional, for remote access and the Code workspace:** Tailscale (free personal plan is fine) with MagicDNS and HTTPS certificates turned on. The Code workspace needs the HTTPS address even on one PC.
- **Optional, for a second machine:** OpenSSH Server on the host PC for deploying, and on the laptop Windows + Python 3.11 for the launcher app.

## Setup (about an hour, mostly downloads)

> An AI assistant can do this for you: point it at [docs/INSTALL.md](docs/INSTALL.md), a step-by-step runbook with a check after each step.

Do these in order. Each step is one thing.

### 1. Desktop folders
1. Make `C:\Northstar\Engine`, then a link so the scripts' `C:\AI` paths work:
   `cmd /c mklink /J C:\AI C:\Northstar\Engine`
2. Copy this repo's `desktop\` contents into `C:\AI` (or use `scripts\deploy.ps1` from a laptop, step 6).
3. Copy `desktop\config\northstar.example.json` to `C:\AI\config\northstar.json` and set `publicHost` to your desktop's tailnet name.

### 2. Engines
Download the release builds into these folders:
- llama.cpp (CUDA build) → `C:\AI\llama.cpp\` (needs `llama-server.exe`)
- stable-diffusion.cpp (CUDA build) → `C:\AI\sd\` (needs `sd-server.exe`)

### 3. Models
Northstar ships no models and recommends none. Pick the ones that suit your hardware: see **[docs/INSTALL-MODELS.md](docs/INSTALL-MODELS.md)** (how to research, filter and wire them in). Then point `C:\AI\config\chat-model.json` / `code-model.json` at your chosen GGUF (copy the `*.example.json` files).
Optional: `C:\AI\tools\setup-audio.ps1` and `install-ffmpeg.ps1` install the voice and music engines. The `download-*.ps1` scripts are examples of how to script a download, not a model list to follow.

### 4. Secrets and logins
See **[docs/SECRETS.md](docs/SECRETS.md)**. Secrets live in `C:\AI\secrets\` on the desktop. They are never in this repo.

### 5. Start the gateway and publish it
1. Register a scheduled task **"Northstar Gateway"** that runs at startup:
   `powershell -NoProfile -ExecutionPolicy Bypass -File C:\AI\gateway.ps1`
2. Publish it to your tailnet: `tailscale serve --bg --https=443 http://127.0.0.1:1240`
3. Code workspace (optional): `powershell -ExecutionPolicy Bypass -File C:\AI\tools\setup-code.ps1`
4. Open `https://<your-desktop>.<your-tailnet>.ts.net/` from any device on your tailnet.

### 6. Laptop (optional)
1. Copy `northstar.config.example.json` to `northstar.config.json` and fill it in. (It's in `.gitignore`.)
2. Deploy changes: `powershell -ExecutionPolicy Bypass -File scripts\deploy.ps1` (`-WebOnly` for page-only).
   It refuses PowerShell that doesn't parse and backs up the live files to `C:\AI\archive\deploy-<time>\` first.
3. Check it: `powershell -ExecutionPolicy Bypass -File tests\smoke.ps1`
4. App window: run `NorthstarLauncher.pyw` with pythonw. Put a portable ungoogled-chromium in `app\engine\` for a private app window (Firefox is the fallback).

Optional extras: `scripts\setup-syncthing.ps1` + `scripts\setup-mirror.ps1` (two-way mirror of `C:\Northstar` over Tailscale), `scripts\backup-datacenter.ps1` + `scripts\register-backup-task.ps1` (pull-only versioned backup to the laptop).

## Your personal setup stays local

Keep a **`Northstar` folder on your own machine** (for example `C:\Northstar` on the desktop, or a mirror on your laptop) for everything that's yours: config, secrets, models, outputs, chats, notes about your hardware and network.
Nothing in that folder belongs in git. `.gitignore` already blocks the usual suspects (`northstar.config.json`, `secrets/`, model files, media).

## Repo layout

| Path | What |
|---|---|
| `desktop/` | Everything that runs on the desktop. Mirrors `C:\AI`. |
| `desktop/gateway.ps1`, `desktop/gw/*.ps1` | The web server + API (PowerShell 5.1). |
| `desktop/mode.ps1`, `desktop/llm-config.ps1` | Engine switching and LLM settings. |
| `desktop/web/` | The page: `index.html` plus small scripts and styles split by area (map in `AGENTS.md` section 9). |
| `desktop/tools/` | Setup and download scripts, Code sign-in gate. |
| `desktop/config/` | Model settings + `*.example.json` templates. |
| `scripts/` | Laptop-side: deploy, login change, mirror, backup, and `check-before-push.ps1` (run before every push). |
| `tests/` | Smoke test + Playwright end-to-end tests (`NORTHSTAR_URL` must be set). |
| `NorthstarLauncher.pyw` | Laptop launcher (private app window). |
| `laptop/code/opencode.json` | Example OpenCode client config pointing at your desktop's model. |
| `AGENTS.md` | Guide for AI assistants working on or supporting Northstar. |

## Security notes

- The tailnet is the lock. Don't publish the gateway with `tailscale funnel` or port forwarding.
- POSTs from foreign web origins are refused (`publicHost` in `northstar.json` is the allowed one).
- Northstar Code's file tools stay in its own project folder, and every shell command asks first (with a plain-words explanation). Without the agent user, the fence does not cover shell commands: an approved command runs as your Windows user and can reach any folder you can. With it (`tools\setup-agent-user.ps1`), the agent runs as the standard Windows user `NorthstarAgent`, Northstar's folders are locked to you, and the gateway refuses settings changes from the agent. Still open with the wall on: shell commands can use the internet, and the agent can read what any standard Windows user can (Program Files, ProgramData). `tools\uninstall.ps1` removes Northstar, the agent user included (it asks before deleting your files and models, and keeps them by default).
- Never commit `northstar.config.json`, `C:\AI\config\northstar.json`, anything in `secrets\`, or model files.

## Models and licenses

You choose the models; this repo ships none. Each model has its own license (some are non-commercial or research-only). Check it before you use a model's output commercially.
