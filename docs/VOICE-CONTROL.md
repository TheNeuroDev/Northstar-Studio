# Voice Control (Code > Voice Control)

[Freefall](https://github.com/walidboulanouar/freefall) looks at a computer's screen and works out the clicks and typing for a task. Northstar lets it think with your own host computer's Chat model instead of a cloud one. It is off until you make a key.

**What works now:** the tab shows if everything is ready, and `dry-run` on the laptop prints Freefall's plan for a task. Nothing is clicked or typed, and nothing can be started from the tab. Windows only.

## Set it up

You need Python 3.11 or newer and this repo's folder on the computer Freefall should use (the laptop, or the host computer itself), and a Chat model that can see images: a (vision) model in Settings > Models & files.

1. Get Freefall's Windows installer from its [releases page](https://github.com/walidboulanouar/freefall/releases). It is not signed, so compare its checksum with the one on that page before you run it:
   ```powershell
   Get-FileHash .\the-installer.msi -Algorithm SHA256
   ```
2. In Northstar: Code > Voice Control > **Make a key**. Then, in the Northstar folder on that computer:
   ```powershell
   python laptop\voice_bridge.py setup
   ```
   Paste the key when it asks. It is saved in `northstar.config.json` (gitignored). No tailnet yet? On the host computer itself, `publicUrl` can be `http://127.0.0.1:1240`.
3. Open Northstar with `NorthstarLauncher.pyw`: it starts the bridge, which ends with it. Without the launcher: `python laptop\voice_bridge.py`.

Try it (the task is shown as a plan only):
```powershell
python laptop\voice_bridge.py check
python laptop\voice_bridge.py dry-run "Open Notepad"
```

## Settings

| Setting | Where | Default |
|---|---|---|
| Keep phones and tablets out (`voiceControl.phoneCheck`) | the tab's settings button | on |
| Freefall's model (`config\freefall-model.json`) | the same place | same as Chat |
| Think before each step (`voiceControl.thinking`) | the same place | off |
| Freefall's folder (`voiceControl.freefallDir`) | the laptop's `northstar.config.json` | found automatically |
| Longest reply, in tokens, thinking included (`voiceControl.maxTokens`) | the same file | 1500 |

A phone or tablet is a device with touch and no mouse or trackpad, not a narrow window.

## Which model

Freefall sends a new screenshot at every step. A model that fits on the graphics card answers in about a second; a big one that runs partly on the CPU can need 15 seconds or more just to read the screenshot, with or without thinking. So get a small vision model (Settings > Models & files > Add a model, use **Multimodal**: it lists what fits your PC) and pick it as Freefall's model. It takes the graphics card for itself, so it takes turns with Chat and Code: press **Load now** in the tab before a run, and Chat and Code load their own model again when you go back to them.

Not solved yet: some models point on a 0 to 1000 scale instead of in pixels, and Freefall expects pixels, so their clicks would land in the wrong place. Keyboard steps are not affected. It doesn't matter in a dry run.

## What it opens, and what it doesn't

- **The key** lets a program call three gateway paths: `POST /gw/voice-control/hello`, `GET /gw/voice-control/v1/models` and `POST /gw/voice-control/v1/chat/completions`. Everywhere else the gateway treats a request with the key like any other. These checks still come first: this PC or your tailnet only, `allowedTailnetUsers`, and the wall around the Code agent. A web page is refused on these paths even with the key.
- The host computer keeps only the key's SHA-256. Whoever has the key and is on your tailnet can use your Chat model. **Make a new key** or **Remove the key** shuts the old one out at once.
- **Screenshots** go from the laptop to your host computer's model, over your tailnet or inside the computer. `publicUrl` must be https, except on the computer itself. The bridge gives Freefall its own settings for each run, so it can't pick a cloud model, and leaves out cloud API keys.
- **A locked screen**: a run does not start, and a running one is stopped within about a second. When Windows can't say if the screen is locked, that counts as locked.
- **Each run** gets a new, empty folder for Freefall's to-do list, deleted afterwards, so an old task can't slip into a new one.
- The bridge opens no port. It calls out every 5 seconds with this computer's name, whether Freefall is installed and its version, and whether the screen is locked.

## When a chip is not green

Press it: it says what to do. The bridge's own log is `app\voice-bridge.log` next to the launcher. After a gateway restart the laptop shows again within 5 seconds, if it is on.
