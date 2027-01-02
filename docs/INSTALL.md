# Fresh install runbook (Windows)

Moved out of `AGENTS.md` (16. Fresh install runbook (Windows)) so assistants only read it when the task needs it. Start with `AGENTS.md`.

**A single Windows PC with an NVIDIA GPU, running everything locally, is all this runbook needs.** Steps marked *(bonus)* are optional extras for remote access or a second machine: skip them unless the user wants them.
Status: written from a real working setup and checked against its file layout, but **not yet run on a clean machine**. If a step fails, trust the machine, say what you saw, and fix this section afterwards (section 17).
Do the steps in order. Each ends with a **Check**: don't move on until it passes. Anything needing admin rights or network changes is **[STOP]** until the user says go.

**The one-step way** is the install line below. It ends in `Install.cmd` (it asks for admin), which runs steps 2, 4, 6, 6b, 7, 8 and 9 below for the user: `scripts\install.ps1`. It puts in the page and its gateway, which takes seconds, opens the page and ends (log: `%TEMP%\northstar-install-*.log`). No engine is downloaded by it: Chat, pictures, voice, music, Clip, 3D CAD and Code wait until they are ticked on the page and **Next** is pressed, and are then installed without a window while the page is used: `desktop\tools\install-parts.ps1`, shown by `gw\install.ps1` (state in `<engine>\install`, logs `<engine>\logs\install-parts.log` and `install-code.log`). It keeps what is already installed, and an update adds or removes no part. Options: `-With chat,image,voice,music,clip,cad,code` (or `all`: these parts without a tick on the page; `none`: an update leaves every part alone), `-Plan` (changes nothing), `-Yes` (doesn't open the page). It downloads no Chat, Code or image model (step 5 is the welcome screen's, or the user's), and Code works at the host PC without anything else; with Tailscale installed and signed in, `-With code` also sets `publicHost` and publishes ports 443 and 8443 for phones and laptops (without it: setup's *Your way* step, or Manage). For an AI helping: run `-Plan` first and show it, and run the real install only with the user's OK (**[STOP]**). The steps below stay the reference for what it does and for fixing a part that failed.

### The install line
In PowerShell, in a normal window (Windows key, type PowerShell, Enter):
```powershell
irm https://raw.githubusercontent.com/TheNeuroDev/Northstar-Studio/main/get.ps1 | iex
```
With options, for the script (`-Version`) or for the installer (all the others):
```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/TheNeuroDev/Northstar-Studio/main/get.ps1))) -Folder D:\Northstar -With clip
```
- **What it does:** it downloads what Northstar needs to run (about 1 MB, without the tests and guides of this repo) into `%LOCALAPPDATA%\Northstar\Setup`, checks it and starts `Install.cmd` from there. It needs no Git and changes no Windows setting. `Uninstall.cmd` is in that folder too, and removes the folder with the rest.
- **Which version:** the newest [release](https://github.com/TheNeuroDev/Northstar-Studio/releases), or `main` as long as there is none. `-Version v0.1.0` takes that one.
- **What the check is worth:** every file is compared with the list of that exact version (`files.sha256` in this repo, a SHA-256 for each file), which comes from another address than the download. A broken, mixed-up or changed download is thrown away before anything runs. A version without such a list, or one where it doesn't fit, is compared with the list GitHub keeps itself. With neither, nothing is installed. Both lists come from GitHub, so this check alone can't help if this repo or GitHub itself were taken over.
- **Signed releases:** a release also has a list of its own files, signed with a key that only Northstar's owner has (`docs/RELEASING.md`). Once the public half of that key is written in `get.ps1`, the line uses a release only when its list is signed with that key and names that very version, and the release's program (`northstar.exe`) only when it is the file the list names. Anything else is refused with "Nothing was installed or changed". What this doesn't cover: the line itself comes from this repo, so someone who can change `get.ps1` on `main` can change the key in it. And a branch or a commit asked for with `-Version` is no release and has no list. A name like `v1.0.0` always counts as a release. Until the key is written there, nothing is signed.
- **When an antivirus blocks a file:** the line stops, names the file, and nothing is changed. Please [report it](https://github.com/TheNeuroDev/Northstar-Studio/issues) with the file's name and what the antivirus called it. Don't add an exception for Northstar.
- **When GitHub is busy:** its API answers only so many questions an hour for everyone behind one internet address (an office, a school, some providers). The line doesn't need it. Chat's engine is normally the newest, which only the API knows: without an answer it is the version in Northstar's own list (`$Engines` in `tools\install-parts.ps1`), the one the tests install, checked against its SHA-256.
- **Northstar is already here:** it is updated in the folder it is in. Its program files are replaced. `config`, `secrets`, models, chats, creations and Code projects stay. A job that is running stops, because Northstar restarts.
- **Going back:** the same line with `-Version` and the release you had before. Your files stay here as well. (Deployed with `scripts\deploy.ps1`? Then `scripts\rollback.ps1` still does it.)
- **No warning about the file:** Windows puts a "downloaded from the internet" mark on what a browser saves, and warns about programs with that mark. Files that PowerShell fetches don't get it. Smart App Control, when it is on, also checks programs without the mark, so it can still block an engine that nobody signed.
- **Your own copy of the repo** (to change the code): run `Install.cmd` in it. It does the same from there.

### What Windows asks
- **"Do you want to allow this app to make changes to your device?":** once. The installer needs administrator rights to set up its folders and the gateway's background task. Click **Yes**. After **No** it says so and nothing is installed; only the download stays in its folder.
- **The terminal** says which version it gets and that every file matches GitHub's list, and shows a bar. The bar follows the work: what has arrived, how many files are checked, and the installer's steps. It closes when the page opens.
- **An account without administrator rights** is asked for an administrator's password. Northstar is still installed for the account that pasted the line: it runs as that account, and the icons setup offers go on its Desktop and in its Start menu. `-Plan` names both. It then starts when that account signs in, not with the computer, because Windows lets nobody set up the other kind for someone else.
- There are no other questions. Options: `-Plan` (only show what it would do), `-Folder D:\Northstar` (another place than `C:\Northstar`), `-With clip,code` (install these too, without ticking them on the page).
- **Smart App Control** (Windows 11, Windows Security > App & browser control): where it is on, Windows blocks programs without a signature that Microsoft doesn't know yet, and shows a notice. Northstar's page and its installer are scripts and work, but parts of the engines may be blocked. One program can't be let through. Setup says so before you tick anything.
- **To open it again:** setup asks whether you want an icon on your Desktop and in the Start menu, and makes them when you press **Next**. Manage > *Setup & uninstall* changes that later. They open http://127.0.0.1:1240/ in your browser, which works without an icon too. Is there a "Northstar" shortcut already that opens something else, like another computer's Northstar? It stays, and the new one is called "Northstar on this computer".

### What is downloaded
The install itself downloads only Northstar's own files (about 3 MB). Every feature has a tick in setup's *Your computer* step (later: Manage > **Add or remove features**) that says what it downloads; Chat's is on at first. **Next** starts the ticked ones, and nothing of them is fetched before. Close setup earlier and nothing was downloaded: it opens there again. Models come on top: you pick those yourself. Measured on 2026-12-31, each part alone:

| Part | Download | On the disk | The largest files in it |
| --- | --- | --- | --- |
| Chat (llama.cpp) | 0.8 GB | 1.5 GB | the engine 0.39 GB, NVIDIA's CUDA files 0.39 GB |
| Image and video (stable-diffusion.cpp) | 1.0 GB | 1.3 GB | NVIDIA's CUDA files 0.56 GB, the engine 0.41 GB |
| Voice (Chatterbox, and Talk's speech server) | 3.7 GB | 6.7 GB | PyTorch 2.6 GB, speech to text 0.49 GB, the Kokoro voice 0.35 GB |
| Music (ACE-Step) | 4.2 GB | 7.0 GB | PyTorch 3.2 GB, FFmpeg 0.12 GB |
| Clip (autoclip) | 3.4 GB | 4.8 GB | Whisper 1.6 GB, NVIDIA's cuDNN 0.70 GB and cuBLAS 0.55 GB |
| 3D CAD (CadQuery) | 0.35 GB | 1.2 GB | VTK 0.08 GB |
| Code (OpenCode) | 0.17 GB | 0.3 GB | OpenCode 0.14 GB |

PyTorch is large because it brings NVIDIA's libraries for the graphics card with it. Voice and Music each need another version of it. While Voice or Music is installed it needs about twice its room for a few minutes.

### While something is installed
- **You can use the page.** The strip with the star says what is being downloaded and how far it is; in setup that is under Activity, at the top right. Setup's *Your computer* step lists every part: **Leave out** what still waits.
- **Using something that isn't there yet** (a chat message, a picture) waits and starts by itself when its engine is in, as long as the page stays open. Models can be picked and downloaded meanwhile.
- **Closing the terminal or the page, or restarting the computer** stops nothing for good: it goes on by itself, and a download goes on where it stopped. One exception: for an account without administrator rights, Code's part doesn't go on after a restart.
- **Code needs an administrator** (it makes a Windows account for its agent). On an administrator's own Northstar a tick is enough. Otherwise tick it and paste the line again: it does what you ticked. The page says which of the two it is.
- **Something failed** (no internet, a full drive)? The part says why in plain words, with **Try again** and the file that has the details.
- **Python:** Voice, Music, Clip and 3D CAD each run on a Python that Northstar fetches for itself (`Engine\tools\python`). One that is on your computer already, like the Microsoft Store's, is never used or changed. A feature an older Northstar built on such a Python is built again when you add it.

### Step 0. Ask the user first
1. Windows 10/11? (Linux, macOS and AMD GPUs are not supported: the scripts are Windows PowerShell 5.1 and the engines are CUDA builds.)
2. NVIDIA GPU model and VRAM (`nvidia-smi`), RAM, free disk (need ~150 GB: models alone ~90 GB). Northstar runs whatever this machine can: weaker hardware means smaller models and slower results.
3. Do they want only this PC, or also remote access from a laptop/phone *(bonus)*, or a second machine to deploy from *(bonus)*? If remote access: do they use Tailscale, and are MagicDNS and HTTPS certificates enabled in its admin console?
4. Which Windows user will run Northstar? (It owns `C:\Northstar\Engine\secrets`.)
5. Do they want voice, music and the Code workspace? (All optional. Code works at the host PC; from a phone or laptop it needs Tailscale, see section 3.)
6. Do they keep personal notes in a local `Northstar` folder? Read it for anything already decided (section 0).

### Step 1. Prerequisites
- **NVIDIA driver** with CUDA 12 support. Check: `nvidia-smi` prints the GPU.
- `curl.exe` is built into Windows 10+. Nothing else is needed (no Python, Node or git): Northstar's scripts download what they need.
- *(bonus, remote access)* **Tailscale**: install, sign in, turn on **MagicDNS** and **HTTPS Certificates** in the admin console. Check: `tailscale status` lists this PC. The welcome screen's **Your way > Phone and laptop access** does this from the page instead (install, sign-in by QR code, step 8's `tailscale serve`, and `publicHost`), on the host PC only.
- *(bonus, second machine)* **OpenSSH Server**. Admin PowerShell: `Add-WindowsCapability -Online -Name OpenSSH.Server~~~~0.0.1.0; Set-Service sshd -StartupType Automatic; Start-Service sshd`. Put the other machine's public key in `C:\Users\<user>\.ssh\authorized_keys` (admin accounts: `C:\ProgramData\ssh\administrators_authorized_keys`). Check: from that machine, `ssh -o BatchMode=yes <user>@<host-pc> hostname` works.
- *(bonus, unattended PC)* **Power**: Balanced plan with sleep and hibernate off.

### Step 2. Folders and files
```powershell
New-Item -ItemType Directory -Force C:\Northstar\Engine, C:\Northstar\Studio, C:\Northstar\Chats, C:\Northstar\Code | Out-Null
```
Copy this repo's `desktop\*` into `C:\Northstar\Engine` (so `C:\Northstar\Engine\gateway.ps1`, `C:\Northstar\Engine\mode.ps1`, `C:\Northstar\Engine\llm-config.ps1`, `C:\Northstar\Engine\gw\`, `C:\Northstar\Engine\web\`, `C:\Northstar\Engine\tools\`, `C:\Northstar\Engine\audio\`, `C:\Northstar\Engine\config\` exist), then `New-Item -ItemType Directory -Force C:\Northstar\Engine\logs, C:\Northstar\Engine\secrets, C:\Northstar\Engine\models, C:\Northstar\Engine\image-models`.
Check: `Test-Path C:\Northstar\Engine\gateway.ps1` is True.

### Step 3. Your settings (only for remote access)
On a single PC, skip this: the gateway works without `northstar.json`. For remote access, copy `C:\Northstar\Engine\config\northstar.example.json` to `C:\Northstar\Engine\config\northstar.json` and set `publicHost` to the PC's full tailnet name (no `https://`). Optional anywhere: `paths.example.json` to `paths.json` to move Studio/Chats/Code. Check: the files parse (`Get-Content ... | ConvertFrom-Json`).

### Step 4. Engines (not in this repo)
Download release builds, unzip, and copy **all** files from the zip into the folder (the exe needs its DLLs next to it):
| Engine | From | Into | Must exist |
|---|---|---|---|
| llama.cpp, Windows x64 **CUDA 12** build (plus the matching `cudart` zip if the build asks for it) | github.com/ggml-org/llama.cpp/releases | `C:\Northstar\Engine\llama.cpp\` | `llama-server.exe` |
| stable-diffusion.cpp **master-1117-0d71f96**, Windows x64 **CUDA 12** build and its `cudart` zip | github.com/leejet/stable-diffusion.cpp/releases/tag/master-1117-0d71f96 | `C:\Northstar\Engine\sd\` | `sd-server.exe` |
llama.cpp: pick the newest release whose asset names say `win`, `x64` and `cuda12`/`cu12`. stable-diffusion.cpp: use the release named here, not a newer one. Releases from 2026-11-24 on dropped the calls Northstar loads a picked model and upscales with. Check: `& C:\Northstar\Engine\llama.cpp\llama-server.exe --version` and `& C:\Northstar\Engine\sd\sd-server.exe --help` both print without a missing-DLL error.

### Step 5. Choose and install models
**Research first, don't copy.** Follow `docs/INSTALL-MODELS.md` section 2: ask the user about hardware and priorities, search the web for the current best options per slot, filter by runtime support / VRAM fit / license, present 2-3 candidates with trade-offs, let the user choose. Then download from the model's official or trusted repository (check sizes), write `C:\Northstar\Engine\config\chat-model.json` and `code-model.json` from the `*.example.json` files, and write `C:\Northstar\Engine\config\models.json` from `models.example.json` for any image models (INSTALL-MODELS section 3). `tools\download-gguf.ps1` downloads the GGUF files you chose (resumable).
**Fit the model to the machine.** Rough guide by VRAM (tune `ctx`, `cpu_moe`, `kv_type` in the config; these are starting points to adjust, not tested recommendations):
| VRAM | Starting points |
|---|---|
| 24 GB+ | `cpu_moe` 0, larger `ctx` |
| about 12 GB | a larger MoE model with some experts on the CPU (`cpu_moe`), moderate `ctx`, q8_0 KV cache |
| about 8 GB | lower `ctx`, higher `cpu_moe`, or a smaller quantization; large image models will be slow. **[UNKNOWN]** not tested |
| under 8 GB | a small dense GGUF for chat; skip the large image models. **[UNKNOWN]** not tested |
Only add `extra_args` your chosen model's card recommends. **Check:** every file you downloaded exists with the expected size, and `mode.ps1 llm` prints `ok` (it stops with a clear message if no model is configured).

### Step 6. Voice and music (optional)
`C:\Northstar\Engine\tools\setup-audio.ps1`, then `install-ffmpeg.ps1`. Their models are picked on the page afterwards (setup's Your Studio step), not here. Check: `C:\Northstar\Engine\audio\voice\.venv\Scripts\python.exe`, `C:\Northstar\Engine\audio\speech\.venv\Scripts\python.exe` (Talk: hearing and the Kokoro voice, CPU only), `C:\Northstar\Engine\audio\tts\kokoro\model.onnx` and `C:\Northstar\Engine\audio\ace-step\.venv` exist. Skip this and the page's Voice/Music tabs will report "not installed".

### Step 6b. Clip (optional)
`C:\Northstar\Engine\tools\setup-clip.ps1` (needs `uv` and ffmpeg from step 6). It installs autoclip at a pinned commit into `C:\Northstar\Engine\clip`, the CUDA libraries for Whisper, the face-tracking models and the Whisper model, and points autoclip at the local llama-server. Nothing is sent anywhere at run time (`HF_HUB_OFFLINE`, no API keys); only if the Whisper model was deleted in Manage does the next Clip job download it again. Check: it ends with `autoclip doctor` saying Ready and `ok clip engine installed`.

### Step 6c. 3D Models, CAD (optional)
`C:\Northstar\Engine\tools\setup-cad.ps1` (needs `uv` from step 6). It makes a Python 3.11 environment in `C:\Northstar\Engine\cad` with CadQuery (about 1-2 GB) and builds a sample part. Studio > 3D Models then uses your Chat model to write each part's script and builds it on the CPU, so it needs no GPU memory of its own. No AI model comes with it: to use a model made for writing CAD code, add its GGUF under Manage > Models & files and pick it in 3D Models > Settings. Check: it ends with `ok:` and `Done.` The viewer can also open a 3D file from your phone or PC: STL, OBJ, 3MF and GLB show in the browser without this step; a STEP file needs it, since the desktop converts it.

### Step 6d. 3D Models, mesh models (optional)
Studio > 3D Models > Make it with > **Mesh model** runs a text-to-3D or picture-to-3D model that **you** set up (for example Hunyuan3D or TRELLIS). None comes with Northstar, and none is downloaded for you: pick one with the user (research its GPU memory needs, license and Windows support first, as for any model in `docs/INSTALL-MODELS.md`).
1. Install the model in its own folder and Python environment, following its own README (for example `C:\Northstar\Engine\mesh\<model>\.venv`). **[STOP]** before any large download or driver/CUDA install until the user agrees.
2. Copy `C:\Northstar\Engine\tools\mesh_adapter_example.py` into that folder as `northstar_mesh.py` and change `make_mesh()` to call the model. The contract is at the top of the file and of `tools\mesh_run.py`: read the prompt and picture from environment variables, save one `.glb`, `.obj`, `.stl` or `.ply` file into `NORTHSTAR_MESH_OUT`, optionally print `progress 0.4 message` lines.
3. Copy `desktop\config\mesh-models.example.json` to `C:\Northstar\Engine\config\mesh-models.json` and list the model: its Python, adapter, folder, `input` (`text`, `image` or `both`) and a time limit. The example's first entry is a test adapter that makes a box with no AI (any Python 3.8+ can run it); use it to check the setup, then delete it.

A mesh job frees the GPU first (the Chat, image, voice and music engines unload; Chat and Studio load again on their next use) and pages wait while it runs. The result is scaled so its longest side is the size set in the panel (100 mm by default), turned Z-up and set on Z = 0. You get the model's own file (colors and textures kept), STL and 3MF. Check: pick the test adapter, press Make 3D model, and a 100 × 50 × 25 mm box appears. Logs: `C:\Northstar\Engine\logs\mesh-<task>.log`.

### Step 7. Start the gateway
Quick test first (works anywhere, stops when the window closes): `powershell -NoProfile -ExecutionPolicy Bypass -File C:\Northstar\Engine\gateway.ps1`.
To start it automatically at boot (admin PowerShell, **[STOP]** until the user agrees):
```powershell
$a = New-ScheduledTaskAction -Execute powershell.exe -Argument '-NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File C:\Northstar\Engine\gateway.ps1'
$p = New-ScheduledTaskPrincipal -UserId "$env:USERDOMAIN\$env:USERNAME" -LogonType S4U -RunLevel Highest
$s = New-ScheduledTaskSettingsSet -ExecutionTimeLimit 0 -RestartCount 999 -RestartInterval (New-TimeSpan -Minutes 1) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable
Register-ScheduledTask 'Northstar Gateway' -Action $a -Trigger (New-ScheduledTaskTrigger -AtStartup) -Principal $p -Settings $s
Start-ScheduledTask 'Northstar Gateway'
```
(The task starts as admin only because the gateway can't listen on its port without the reservation the next command makes; the restart/battery settings are the same ones this repo's other tasks use.)
Then take its admin rights away (admin PowerShell, once; `Install.cmd` does this when it starts the gateway): `C:\Northstar\Engine\tools\setup-no-admin.ps1`. It gives your account only the two things the gateway used admin for (its port and Code's house rules folder), sets the task to normal rights and restarts it, so restarts and deploys need no admin prompt. Windows can give the gateway administrator rights all the same; the script asks it and says so ([SECURITY.md](SECURITY.md), Gateway rights). Run it after `tools\setup-agent-user.ps1` (or add `-WithAgent`), so your account may start the agent's tasks too: without the agent user, Code's agent runs as you and can change Northstar's own files. `-Undo` (or `Install.cmd -GatewayAsAdmin`) goes back to admin. Without admin, Manage > Uninstall Northstar can't remove Northstar from the page (use `Uninstall.cmd`), and Code's "administrator rights" switch gives the agent none.
Check: `Get-NetTCPConnection -LocalPort 1240 -State Listen` returns a row, `Invoke-RestMethod http://127.0.0.1:1240/gw/status` returns JSON, and **`http://127.0.0.1:1240/` opens Northstar in a browser on this PC**. If not, read `C:\Northstar\Engine\logs\gateway.log`. For a single-PC user, the core install is now done.

With no model configured yet, the page opens the **welcome screen**: name and color, what is installed, a model suggested for this PC (it downloads and is switched to by itself), everyday settings. So step 5's Chat/Code part can also be done there, by the user. It can be skipped, and opened again from Manage > Run setup again.

### Step 8. Remote access *(bonus)*
```powershell
& 'C:\Program Files\Tailscale\tailscale.exe' serve --bg --https=443 http://127.0.0.1:1240
```
Check: `tailscale serve status` lists `https://<publicHost>` proxying `127.0.0.1:1240`, and `https://<publicHost>/` opens the page from **another** device on the tailnet. Never use `tailscale funnel`.

### Step 9. Code workspace (optional; Tailscale only for phones and laptops, see section 3)
As the gateway's Windows user: `powershell -ExecutionPolicy Bypass -File C:\Northstar\Engine\tools\setup-code.ps1`. It installs OpenCode 2 (pinned version, hash-checked), locks `%ProgramData%\opencode` to administrators, writes `C:\Northstar\Engine\secrets\opencode-password.txt`, and, when Tailscale is installed, publishes port 8443 on the tailnet. Without Tailscale it says so and Code works at the PC only. Do **not** read the password for the user: tell them to open that file themselves, or set their own with `scripts\set-opencode-login.ps1` (docs/SECRETS.md; that script needs the second-machine SSH setup, or run its steps by hand on the PC).
Check: open `http://127.0.0.1:1240` at the PC (or the tailnet address), choose Code; `mode.ps1 code` prints `ok`; `Get-NetTCPConnection -LocalPort 4096,4097 -State Listen` shows both; signing in works.

### Step 10. A second machine *(bonus)*
Only for users who deploy or back up from another Windows PC.
1. Copy `northstar.config.example.json` to `northstar.config.json` and fill in `publicUrl`, `desktopSsh` (`user@host-pc-ip-or-name`), `laptopRoot`, and `desktopRoot` if Northstar is not in `C:\Northstar\Engine` on the host computer.
2. `scripts\deploy.ps1` pushes later changes (SSH from step 1).
3. `tests\smoke.ps1` is the post-deploy check. Playwright tests need `NORTHSTAR_URL`.
4. `NorthstarLauncher.pyw` (run with pythonw) opens the page as an app window; put a portable ungoogled-chromium in `app\engine\` for a private window, else it uses Firefox.
5. Optional extras in `scripts\extras\`: `backup-host.ps1` + `register-backup-task.ps1` (pull-only versioned backup of the host PC to the second PC).

### Step 11. Final verification
| Test | Expected |
|---|---|
| `tests\smoke.ps1 -Base http://127.0.0.1:1240` | 7 lines starting `ok` |
| Chat: send "hello" | Reply streams (first load ~1 min) |
| Studio > Image fast > a short prompt | Image appears, saved under `C:\Northstar\Studio\<yyyy-MM>\` |
| Reboot (if the boot task was created) and don't sign in | `http://127.0.0.1:1240/` still loads |
| *(bonus)* page opens from a phone on the tailnet | Northstar loads, dark theme, no Google requests |
| *(optional)* Code | Sign in, create a project, the model answers |

### Known sharp edges for installers
- Older setups keep the engine at `C:\AI` (a plain folder or a link to `C:\Northstar\Engine`). That still works: every script uses the folder it is in, and `Install.cmd` updates `C:\AI` in place when it holds Northstar. Never delete a link with a recursive delete (it can delete the real folder).
- The first image or music load is slow (model load); the loading screen is normal.
- Image mode loads the profile that was picked (setup adds profiles to `C:\Northstar\Engine\config\models.json`). `preload` in that file is optional: a model sd-server already loads at start. With no profile, no `preload` and no upscaler, image mode says that there is no image model yet.
- Port 8080 is avoided on purpose; Northstar uses 1240, 1234, 8099, 4096, 4097, 8001, 8002, 8003, 8443.

## Uninstall
Double-click `Uninstall.cmd` in the repo (it asks for admin), or Manage > **Uninstall Northstar** on the page (on the host PC only, as the Windows user Northstar runs as; from a phone or laptop it shows this command instead), or in an administrator PowerShell: `powershell -ExecutionPolicy Bypass -File C:\Northstar\Engine\tools\uninstall.ps1`. It shows everything it will remove (scheduled tasks, processes, the `NorthstarAgent` user and its folder permissions, tailscale serve entries pointing at Northstar, `Northstar*` firewall rules, OpenCode's Northstar settings in `%ProgramData%\opencode` and `%USERPROFILE%\.config\opencode`, the engine folder (and an older setup's `C:\AI` link), the test kit `%TEMP%\northstar-e2e`, the voice model in the Hugging Face cache, the launcher's shortcuts), then asks you to type `REMOVE`, then asks whether to delete your files too (default: keep them; models move to `C:\Northstar\models-kept`, Code chats to `code-chats-kept`). `-Plan` only shows the plan (no admin needed), `-Yes` skips the questions and keeps your files, `-Yes -DeleteMyFiles` deletes them too. It ends by checking that nothing is left and lists anything that is (a file in use: restart and run it again; it works without the engine folder too, so run the repo's copy). Programs Northstar didn't install (Tailscale, Python, Bun, drivers) are left alone. Log: `%TEMP%\northstar-uninstall-<time>.log`.
