<p align="center">
  <img src="docs/assets/readme/hero.svg" width="100%" alt="Northstar Studio: chat, code, images, video, voice and music on your own computer">
</p>

<h3 align="center">A whole AI studio that lives on your computer and answers only to you.</h3>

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

Northstar Studio turns one computer with an NVIDIA GPU into your own private AI studio. Make images, clone a voice, score a song, chat with a local model and build software with an AI coding agent, all from one page that works just as well on your phone.

Your prompts, chats, images, songs, code and logins live on your computer. Northstar runs the models **you** choose and calls no cloud AI. Away from home, you reach it over your own private network, never the open internet.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/stays-home-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/readme/stays-home-light.svg">
    <img src="docs/assets/readme/stays-home-dark.svg" alt="Your computer sits at the center with your chats, images, songs, code, memory and logins. Your phone and laptop reach it over a private network. Only phone pings you turn on and model downloads you start ever reach the internet.">
  </picture>
</p>

<p align="center"><img src="docs/assets/readme/divider.svg" alt="" width="100%"></p>

## Meet the modes

<table>
  <tr>
    <td width="33%" valign="top">
      <img src="docs/assets/readme/mode-studio.svg" alt="Studio" width="100%">
      <p><b>Studio.</b> Images, edits, upscales, voice clones, music, 3D models (CAD parts, or meshes from your own text-to-3D model), video, and captioned clips cut from your videos. Your GPU does the work, and the files never leave home. Video needs the strongest GPU: see [INSTALL-MODELS](docs/INSTALL-MODELS.md#image--video).</p>
    </td>
    <td width="33%" valign="top">
      <img src="docs/assets/readme/mode-chat.svg" alt="Chat" width="100%">
      <p><b>Chat.</b> A private chat with the model you picked. Hold the mic to talk, and it answers out loud. Switch models mid-conversation, and keep your history on your computer.</p>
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
- **Welcome screen:** on the first start it checks your computer, lets you remove parts you won't use, suggests models that fit, and lets you pick the app's color.
- **Memory:** Chat and Code share notes they save for you, and you can read or forget any of them.
- **Phone pings:** an optional nudge when a render finishes or Code needs your OK.
- **Power and cost:** see what your GPU is costing you in electricity.

<p align="center"><img src="docs/assets/readme/divider.svg" alt="" width="100%"></p>

## How it works

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/how-it-works-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="docs/assets/readme/how-it-works-light.svg">
  <img src="docs/assets/readme/how-it-works-dark.svg" alt="Your phone and laptop reach the gateway on your computer over Tailscale. The gateway serves the page and runs one engine at a time: stable-diffusion.cpp for images and video, llama.cpp for chat and code, Chatterbox-Turbo for voice, ACE-Step 1.5 for music, and OpenCode for the Code workspace." width="100%">
</picture>

One small PowerShell gateway serves the page and switches the GPU between engines, so only one model is loaded at a time. It only answers on this computer. Tailscale carries the page to your other devices, privately and encrypted.

<details>
<summary><b>Ports and engines</b></summary>

```
 laptop / phone  ──(Tailscale, private)──►  host computer
   browser or                                 gateway.ps1  :1240  (serves the page, switches engines)
   NorthstarLauncher.pyw                       ├─ sd-server   :1234  images / video  (stable-diffusion.cpp)
                                               ├─ llama-server:8099  chat + code LLM (llama.cpp, or Magnitude)
                                               ├─ voice       :8002  Chatterbox-Turbo
                                               ├─ speech      :8003  Talk: Parakeet + Kokoro (CPU)
                                               ├─ music       :8001  ACE-Step 1.5
                                               └─ OpenCode    :4096  behind the sign-in gate :4097
```

- One GPU engine runs at a time (Talk is the exception: it runs the Chat model and the voice together). The page switches them for you.
- The gateway only answers `127.0.0.1`. `tailscale serve` publishes it to your tailnet over HTTPS. Nothing is open to the internet.

</details>

<p align="center"><img src="docs/assets/readme/divider.svg" alt="" width="100%"></p>

## Quick start

Windows 10 or 11 with an NVIDIA GPU. About an hour, mostly downloads.

**Download the ZIP**

> **Why "Unblock"?** Windows marks files downloaded from the internet. Because `Install.cmd` is a plain script, which can't carry a publisher's signature, Windows would then warn "Unknown publisher" before it runs. Unblocking the ZIP before you extract it removes that mark, so the warning doesn't appear. Skipped it? Click **Run** (or **More info**, then **Run anyway**). The whole installer is [`Install.cmd`](Install.cmd) and [`scripts/install.ps1`](scripts/install.ps1), if you'd like to read it first.

1. Click **Code > Download ZIP** at the top of this page. (When a version is published under [Releases](https://github.com/TheNeuroDev/Northstar-Studio/releases), its ZIP and `SHA256SUMS.txt` are there too.)
2. Right-click the ZIP > **Properties** > tick **Unblock** > **OK**.
3. Extract it to a folder you'll keep.
4. Double-click **`Install.cmd`** and click **Yes** when Windows asks for administrator rights.
5. When it asks, say yes to a Northstar shortcut on your Desktop and Start menu. Northstar opens in your browser when the install is done: follow the welcome screen.

**Or use git, in a terminal**

1. `git clone https://github.com/TheNeuroDev/Northstar-Studio.git`
2. `cd Northstar-Studio`
3. `.\Install.cmd`, then answer its two questions (go ahead, and add shortcuts).
4. Northstar opens in your browser when the install is done: follow the welcome screen.

Later, open Northstar from its Desktop or Start menu shortcut. Run `Install.cmd` again any time to update. Installing by hand, options, or phone access: [docs/INSTALL.md](docs/INSTALL.md).


<p align="center"><img src="docs/assets/readme/divider.svg" alt="" width="100%"></p>

## Privacy, honestly

A promise is only worth something if it's exact, so here is everything that can leave your computer, and when.

| What | Where it goes |
| --- | --- |
| Prompts, chats, creations, uploads, memory, logins | Stay on your computer |
| Downloads | Only when you start one: the installer (engines and tools from their official releases), a model, or llmfit and its model list (once a week by itself only if you turn that on in Manage > Add a model). A Hugging Face token, if you use one, goes only to huggingface.co |
| Model search | Only when you open setup's Your Studio step or Manage > Find an image model: Northstar asks Hugging Face (or ModelScope, if Hugging Face can't be reached) for current models by name and tag (for Music and Voice, the models of their engine's own makers). For the first few Chat and Code models it suggests, it asks Hugging Face how big their files are. Your GPU, disk and prompts are checked on your computer and never sent |
| Clip links | A YouTube link you give Clip is downloaded from YouTube. Uploaded videos stay on your computer |
| Phone pings | Off by default. When on, they go through ntfy.sh or your own ntfy server, and only say what happened unless you turn on details |
| Your phone and laptop | Off by default. Turned on in the welcome screen (Your way > Phone and laptop access), they reach the page over Tailscale, between your own devices; setting it up signs you in to Tailscale and, if asked, downloads its installer from tailscale.com |
| Private web search | Off by default. When on, Chat and Code search through SearXNG on your computer, sent out through Tor (or your proxy). Search engines and sites see the words you search for and the pages that are opened, but not your home IP, accounts or cookies. Approved shell commands, add-ons and downloads don't go through it ([docs/SEARCH.md](docs/SEARCH.md)) |
| The Code agent | Its file tools stay in its project folder. Web search and web pages are on by default, so its search terms and the pages it opens leave your computer (switch them off in Code > Settings). Shell commands ask first by default, and an approved command can use the internet |

Your settings, secrets, models and creations live in `C:\Northstar` (or the folder you chose) and never go in git.

> [!IMPORTANT]
> The tailnet is the lock. Never publish the gateway with `tailscale funnel` or port forwarding.

<details>
<summary><b>Security notes</b></summary>

- POSTs from foreign web origins are refused (`publicHost` in `northstar.json` is the allowed one).
- Northstar Code's file tools stay in its own project folder, and every shell command asks first (with a plain-words explanation). Without the agent user, the fence does not cover shell commands: an approved command runs as your Windows user and can reach any folder you can. With it (`tools\setup-agent-user.ps1`), the agent runs as the standard Windows user `NorthstarAgent`, Northstar's folders are locked to you, and the gateway refuses settings changes from the agent. Still open with the wall on: shell commands can use the internet, and the agent can read what any standard Windows user can (Program Files, ProgramData). `Uninstall.cmd` removes Northstar, the agent user included (it asks before deleting your files and models, and keeps them by default).
- Never commit `northstar.config.json`, `C:\Northstar\Engine\config\northstar.json`, anything in `secrets\`, or model files.

Each protection layer, with a check you can run, is in [docs/SECURITY.md](docs/SECURITY.md).

</details>

## Your models, your call

Northstar ships no models. The welcome screen suggests ones that fit your computer, from [llmfit](https://github.com/AlexsJones/llmfit)'s public list, and you pick. To choose your own: [docs/INSTALL-MODELS.md](docs/INSTALL-MODELS.md) shows how to research, filter and wire them in.

> [!CAUTION]
> Northstar runs models and model files that you choose and download yourself. Model files can contain code, so only use files from sources you trust. Northstar and its authors are not responsible for anything a model or model file you bring does, including malicious code. Each model also has its own license, and some are non-commercial or research-only: check it before you use a model's output commercially.

## For tinkerers

This repo is a **template**: it holds the code only. You bring your own models, secrets and network names.

<details>
<summary><b>Repo layout</b></summary>

| Path | What |
|---|---|
| `desktop/` | Everything that runs on the host computer. Mirrors `C:\Northstar\Engine`. |
| `desktop/gateway.ps1`, `desktop/gw/*.ps1` | The web server + API (PowerShell 5.1). |
| `desktop/mode.ps1`, `desktop/llm-config.ps1` | Engine switching and LLM settings. |
| `desktop/web/` | The page: `index.html` plus small scripts and styles split by area (map in `AGENTS.md` section 9). |
| `desktop/tools/` | Setup and download scripts, Code sign-in gate. |
| `desktop/config/` | Model settings + `*.example.json` templates. |
| `Install.cmd`, `Uninstall.cmd` | Install or update Northstar, and remove it (`scripts/install.ps1`, `desktop/tools/uninstall.ps1`). |
| `scripts/` | The installer, deploy, login change and `check-before-push.ps1` (run before every push). Backup to a second PC: `scripts/extras/`. |
| `tests/` | `tests\run.ps1 fast` runs the checks that need no running host computer; `smoke` and `live` run against your host computer. |
| `NorthstarLauncher.pyw` | Laptop launcher (private app window). |
| `laptop/code/opencode.json` | Example OpenCode client config pointing at your host computer's model. |
| `AGENTS.md` | Guide for AI assistants working on or supporting Northstar. |

</details>

- [`CHANGELOG.md`](CHANGELOG.md): one line per change, newest first.
- [`docs/`](docs): install, models, secrets, security, troubleshooting, phone testing and [releasing](docs/RELEASING.md) guides.

## Thanks

Northstar is glue around other people's open-source work. The template downloads or installs these, each under its own license (checked on each project's page, Dec 2026):

**Engines and tools it installs**

| Project | What it does in Northstar | License |
| --- | --- | --- |
| [llama.cpp](https://github.com/ggml-org/llama.cpp) | Runs your Chat and Code model | MIT |
| [stable-diffusion.cpp](https://github.com/leejet/stable-diffusion.cpp) | Makes images and video in Studio | MIT |
| [ACE-Step 1.5](https://github.com/ace-step/ACE-Step-1.5) | Makes music | MIT |
| [Chatterbox](https://github.com/resemble-ai/chatterbox) | Voice: reads text aloud in a voice you give it | MIT |
| [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) | Talk: hears you and speaks on the CPU | Apache-2.0 |
| [AutoClip](https://github.com/artbyjazi/autoclip) | Clip: cuts captioned short clips from a video | MIT |
| [faster-whisper](https://github.com/SYSTRAN/faster-whisper) | Clip's captions (through AutoClip) | MIT |
| [CadQuery](https://github.com/CadQuery/cadquery) | 3D Models: turns the model's script into a real solid | Apache-2.0 |
| [OpenCode](https://github.com/anomalyco/opencode) | The Code workspace, and Bun inside it runs the sign-in gate | MIT |
| [llmfit](https://github.com/AlexsJones/llmfit) | Checks your computer and suggests models that fit | MIT |
| [uv](https://github.com/astral-sh/uv) | Installs Python and each engine's packages | MIT or Apache-2.0 |
| [SearXNG](https://github.com/searxng/searxng) | Private web search: a search engine on your computer (optional, off by default) | AGPL-3.0 |
| [Tor](https://www.torproject.org) | Private web search: sends searches and pages out without your home IP (optional) | BSD-3-Clause |
| [PyTorch](https://github.com/pytorch/pytorch) | Runs the voice and music models on the GPU | BSD-3-Clause |
| [FFmpeg](https://ffmpeg.org) ([gyan.dev](https://www.gyan.dev/ffmpeg/builds/) Windows build) | Reads and writes audio and video | GPLv3 (this build) |

**Models it downloads for Talk and Clip** (you pick every other model yourself)

| Model | Used for | License |
| --- | --- | --- |
| [Parakeet TDT 0.6B v3](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3) (NVIDIA) | Talk: speech to text | CC-BY-4.0 |
| [Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M) | Talk: the CPU voice | Apache-2.0 |
| [Whisper large-v3-turbo](https://github.com/openai/whisper) (OpenAI) | Clip: captions | MIT |

**Works with** (installed and signed in to by you, not by Northstar): [Tailscale](https://tailscale.com) for reaching Northstar from your phone, and [ntfy](https://github.com/binwiederhier/ntfy) (Apache-2.0 or GPLv2) for phone pings.

**Fonts:** [Inter Tight](https://github.com/rsms/inter-tight), [Instrument Serif](https://github.com/Instrument/instrument-serif) and [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono), all SIL OFL 1.1 (see [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md)).

**For development only:** [Playwright](https://github.com/microsoft/playwright) (Apache-2.0) drives the page tests.

Each of these brings its own dependencies, which keep their own licenses.

## License

Northstar is free for any noncommercial use: run it, change it and share it under the [PolyForm Noncommercial License 1.0.0](LICENSE). Commercial use is not allowed, and that includes selling it or using it in paid work. The embedded fonts keep their own license: see [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

Earlier versions were published under the MIT license, and those versions stay MIT.

<br>

<p align="center">
  <img src="docs/assets/readme/footer.svg" width="100%" alt="Built for people who'd rather own their tools. Free for noncommercial use.">
</p>
