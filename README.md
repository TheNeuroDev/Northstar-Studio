<p align="center">
  <img src="docs/assets/readme/hero.svg" width="100%" alt="Northstar Studio: chat, code, images, video, voice and music on your own PC">
</p>

<h3 align="center">A whole AI studio that lives on your PC and answers only to you.</h3>

<p align="center">
  <img src="docs/assets/readme/badge-local.svg" alt="100% local AI">
  <img src="docs/assets/readme/badge-no-cloud-ai.svg" alt="No cloud AI">
  <img src="docs/assets/readme/badge-windows.svg" alt="Windows 10 and 11">
  <img src="docs/assets/readme/badge-nvidia.svg" alt="NVIDIA GPU">
  <img src="docs/assets/readme/badge-noncommercial.svg" alt="Free for noncommercial use">
</p>

<p align="center">
  <a href="#quick-start"><b>Quick start</b></a> &nbsp;·&nbsp;
  <a href="#how-it-works"><b>How it works</b></a> &nbsp;·&nbsp;
  <a href="#privacy-honestly"><b>Privacy</b></a> &nbsp;·&nbsp;
  <a href="docs/INSTALL.md"><b>Full install guide</b></a>
</p>

<br>

Northstar Studio turns one PC with an NVIDIA GPU into your own private AI studio. Make images, clone a voice, score a song, chat with a local model and build software with an AI coding agent, all from one page that works just as well on your phone.

Your prompts, chats, images, songs, code and logins live on your PC. Northstar runs the models **you** choose and calls no cloud AI. Away from home, you reach it over your own private network, never the open internet.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/stays-home-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/readme/stays-home-light.svg">
    <img src="docs/assets/readme/stays-home-dark.svg" alt="Your PC sits at the center with your chats, images, songs, code, memory and logins. Your phone and laptop reach it over a private network. Only phone pings you turn on and model downloads you start ever reach the internet.">
  </picture>
</p>

<p align="center"><img src="docs/assets/readme/divider.svg" alt="" width="100%"></p>

## Meet the modes

<table>
  <tr>
    <td width="33%" valign="top">
      <img src="docs/assets/readme/mode-studio.svg" alt="Studio" width="100%">
      <p><b>Studio.</b> Images, edits, upscales, voice clones, music, video clips, 3D CAD parts and experimental video. Your GPU does the work, and the files never leave home.</p>
    </td>
    <td width="33%" valign="top">
      <img src="docs/assets/readme/mode-chat.svg" alt="Chat" width="100%">
      <p><b>Chat.</b> A private chat with the model you picked. Switch models mid-conversation, and keep your history on your desktop.</p>
    </td>
    <td width="33%" valign="top">
      <img src="docs/assets/readme/mode-code.svg" alt="Code" width="100%">
      <p><b>Code.</b> An AI coding agent fenced to one folder per project. It explains each shell command and asks before running it.</p>
    </td>
  </tr>
</table>

**Also inside**

- **Gallery:** everything you've made, newest first, ready to download or share from your phone.
- **Manage:** see what's using your disk, add models by link or upload, and get suggestions sized for your GPU and RAM.
- **Welcome screen:** on the first start it checks your PC, suggests a model that fits, and lets you name the app and pick its color.
- **Memory:** Chat and Code share notes they save for you, and you can read or forget any of them.
- **Phone pings:** an optional nudge when a render finishes or Code needs your OK.
- **Power and cost:** see what your GPU is costing you in electricity.

<p align="center"><img src="docs/assets/readme/divider.svg" alt="" width="100%"></p>

## How it works

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/how-it-works-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="docs/assets/readme/how-it-works-light.svg">
  <img src="docs/assets/readme/how-it-works-dark.svg" alt="Your phone and laptop reach the gateway on your PC over Tailscale. The gateway serves the page and runs one engine at a time: stable-diffusion.cpp for images and video, llama.cpp for chat and code, Chatterbox-Turbo for voice, ACE-Step 1.5 for music, and OpenCode for the Code workspace." width="100%">
</picture>

One small PowerShell gateway serves the page and switches the GPU between engines, so only one model is loaded at a time. It only answers on this PC. Tailscale carries the page to your other devices, privately and encrypted.

<details>
<summary><b>Ports and engines</b></summary>

```
 laptop / phone  ──(Tailscale, private)──►  desktop PC
   browser or                                 gateway.ps1  :1240  (serves the page, switches engines)
   NorthstarLauncher.pyw                           ├─ sd-server   :1234  images / video  (stable-diffusion.cpp)
                                               ├─ llama-server:8099  chat + code LLM (llama.cpp)
                                               ├─ voice       :8002  Chatterbox-Turbo
                                               ├─ speech      :8003  Talk: Parakeet + Kokoro (CPU)
                                               ├─ music       :8001  ACE-Step 1.5
                                               └─ OpenCode    :4096  behind the sign-in gate :4097
```

- One GPU engine runs at a time. The page switches them for you.
- The gateway only answers `127.0.0.1`. `tailscale serve` publishes it to your tailnet over HTTPS. Nothing is open to the internet.

</details>

<p align="center"><img src="docs/assets/readme/divider.svg" alt="" width="100%"></p>

## Quick start

About an hour, mostly downloads. Grab a coffee while the models arrive.

1. **Check your PC:** Windows 10 or 11, an NVIDIA GPU, and free disk space for the models you pick.
2. **Make the folders:** create `C:\Northstar\Engine` and copy this repo's `desktop\` into it.
3. **Add the engines:** the CUDA builds of llama.cpp and stable-diffusion.cpp.
4. **Start the gateway** and open `http://127.0.0.1:1240`. The Welcome screen checks your PC and suggests a model that fits.
5. **Take it with you (optional):** publish it to your tailnet with `tailscale serve` and open it from your phone.

> [!TIP]
> Prefer to let an AI assistant do it? Point it at [docs/INSTALL.md](docs/INSTALL.md), a step-by-step runbook with a check after each step.

<details>
<summary><b>Full setup, step by step</b></summary>

**What you need**

- **One PC**: Windows 10/11, NVIDIA GPU, free disk for models (size depends on the models you pick).
- **Optional, for remote access and the Code workspace:** Tailscale (free personal plan is fine) with MagicDNS and HTTPS certificates turned on. The Code workspace needs the HTTPS address even on one PC.
- **Optional, for a second machine:** OpenSSH Server on the host PC for deploying, and on the laptop Windows + Python 3.11 for the launcher app.

Do these in order. Each step is one thing.

### 1. Desktop folders
1. Make `C:\Northstar\Engine` (the engine folder; any plain path works, everything follows the folder it's in).
2. Copy this repo's `desktop\` contents into `C:\Northstar\Engine` (or use `scripts\deploy.ps1` from a laptop, step 6).
3. Copy `desktop\config\northstar.example.json` to `C:\Northstar\Engine\config\northstar.json` and set `publicHost` to your desktop's tailnet name.

### 2. Engines
Download the release builds into these folders:
- llama.cpp (CUDA build) → `C:\Northstar\Engine\llama.cpp\` (needs `llama-server.exe`)
- stable-diffusion.cpp (CUDA build) → `C:\Northstar\Engine\sd\` (needs `sd-server.exe`)

### 3. Models
Northstar ships no models and recommends none. Pick the ones that suit your hardware: see **[docs/INSTALL-MODELS.md](docs/INSTALL-MODELS.md)** (how to research, filter and wire them in). Then point `C:\Northstar\Engine\config\chat-model.json` / `code-model.json` at your chosen GGUF (copy the `*.example.json` files).
Optional: `C:\Northstar\Engine\tools\setup-audio.ps1` and `install-ffmpeg.ps1` install the voice and music engines, and Talk's CPU speech server (hearing and the Kokoro voice). Pick your models on the welcome screen, or download a GGUF with `tools\download-gguf.ps1`.

### 4. Secrets and logins
See **[docs/SECRETS.md](docs/SECRETS.md)**. Secrets live in `C:\Northstar\Engine\secrets\` on the desktop. They are never in this repo.

### 5. Start the gateway and publish it
1. Register a scheduled task **"Northstar Gateway"** that runs at startup:
   `powershell -NoProfile -ExecutionPolicy Bypass -File C:\Northstar\Engine\gateway.ps1`
2. Publish it to your tailnet: `tailscale serve --bg --https=443 http://127.0.0.1:1240`
3. Code workspace (optional): `powershell -ExecutionPolicy Bypass -File C:\Northstar\Engine\tools\setup-code.ps1`
4. Open `https://<your-desktop>.<your-tailnet>.ts.net/` from any device on your tailnet.

### 6. Laptop (optional)
1. Copy `northstar.config.example.json` to `northstar.config.json` and fill it in. (It's in `.gitignore`.)
2. Deploy changes: `powershell -ExecutionPolicy Bypass -File scripts\deploy.ps1` (`-WebOnly` for page-only).
   It refuses PowerShell that doesn't parse and backs up the live files to `C:\Northstar\Engine\archive\deploy-<time>\` first.
3. Check it: `powershell -ExecutionPolicy Bypass -File tests\smoke.ps1`
4. App window: run `NorthstarLauncher.pyw` with pythonw. Put a portable ungoogled-chromium in `app\engine\` for a private app window (Firefox is the fallback).

Optional extras for a second PC, in `scripts\extras\`: `setup-syncthing.ps1` + `setup-mirror.ps1` (two-way mirror of the Northstar folder over Tailscale), `backup-host.ps1` + `register-backup-task.ps1` (pull-only versioned backup of the host PC to the second PC).

</details>

<p align="center"><img src="docs/assets/readme/divider.svg" alt="" width="100%"></p>

## Privacy, honestly

A promise is only worth something if it's exact, so here is everything that can leave your PC, and when.

| What | Where it goes |
| --- | --- |
| Prompts, chats, creations, uploads, memory, logins | Stay on your PC (and your own laptop, if you turn on the mirror) |
| Model downloads | Only when you start one. A Hugging Face token, if you use one, goes only to huggingface.co |
| Phone pings | Off by default. When on, they go through ntfy.sh or your own ntfy server, and you can leave the details out |
| Your phone and laptop | Reach the page over Tailscale, between your own devices |
| The Code agent | Its file tools stay in its project folder. Shell commands ask first by default, and an approved command can use the internet |

Keep your own setup in a **`Northstar` folder on your own machine** (for example `C:\Northstar`): config, secrets, models, outputs, chats and notes about your hardware. None of it belongs in git, and `.gitignore` already blocks the usual suspects.

> [!IMPORTANT]
> The tailnet is the lock. Never publish the gateway with `tailscale funnel` or port forwarding.

<details>
<summary><b>Security notes</b></summary>

- The tailnet is the lock. Don't publish the gateway with `tailscale funnel` or port forwarding.
- POSTs from foreign web origins are refused (`publicHost` in `northstar.json` is the allowed one).
- Northstar Code's file tools stay in its own project folder, and every shell command asks first (with a plain-words explanation). Without the agent user, the fence does not cover shell commands: an approved command runs as your Windows user and can reach any folder you can. With it (`tools\setup-agent-user.ps1`), the agent runs as the standard Windows user `NorthstarAgent`, Northstar's folders are locked to you, and the gateway refuses settings changes from the agent. Still open with the wall on: shell commands can use the internet, and the agent can read what any standard Windows user can (Program Files, ProgramData). `tools\uninstall.ps1` removes Northstar, the agent user included (it asks before deleting your files and models, and keeps them by default).
- Never commit `northstar.config.json`, `C:\Northstar\Engine\config\northstar.json`, anything in `secrets\`, or model files.

Each protection layer, with a check you can run, is in [docs/SECURITY.md](docs/SECURITY.md).

</details>

## Your models, your call

Northstar ships no models and recommends none. You pick the ones that suit your hardware: [docs/INSTALL-MODELS.md](docs/INSTALL-MODELS.md) shows how to research, filter and wire them in.

> [!CAUTION]
> Northstar runs models and model files that you choose and download yourself. Model files can contain code, so only use files from sources you trust. Northstar and its authors are not responsible for anything a model or model file you bring does, including malicious code. Each model also has its own license, and some are non-commercial or research-only: check it before you use a model's output commercially.

## For tinkerers

This repo is a **template**: it holds the code only. You bring your own models, secrets and network names.

<details>
<summary><b>Repo layout</b></summary>

| Path | What |
|---|---|
| `desktop/` | Everything that runs on the desktop. Mirrors `C:\Northstar\Engine`. |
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

</details>

- [`AGENTS.md`](AGENTS.md): the guide for AI assistants working on or supporting Northstar.
- [`CHANGELOG.md`](CHANGELOG.md): one line per change, newest first.
- [`docs/`](docs): install, models, secrets, security, troubleshooting and phone testing guides.

## License

Northstar is free for any noncommercial use: run it, change it and share it under the [PolyForm Noncommercial License 1.0.0](LICENSE). Commercial use is not allowed, and that includes selling it or using it in paid work. The embedded fonts keep their own license: see [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

Earlier versions were published under the MIT license, and those versions stay MIT.

<br>

<p align="center">
  <img src="docs/assets/readme/footer.svg" width="100%" alt="Built for people who'd rather own their tools. Free for noncommercial use.">
</p>
