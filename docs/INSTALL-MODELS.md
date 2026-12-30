# Choosing and installing models

**Northstar ships no models and recommends none.** Setup searches for current ones that fit your PC and lets you pick (below), but none is a default. Which models you run is your decision, and the best ones change every month. This is a guide to *choosing and wiring in* models for your own hardware. It names no preferred model on purpose.

If you are an AI assistant: do **not** steer the user toward a particular model, and do **not** answer from memory. Research the current options (section 2), present a few with trade-offs, and let the user choose.

## 1. Slots: what Northstar needs, and how each is wired

| Slot | What the code expects | Swapping it |
|---|---|---|
| **Chat** and **Code** LLM | Any GGUF that [llama.cpp](https://github.com/ggml-org/llama.cpp) can run, served by `llama-server` | Edit `C:\Northstar\Engine\config\chat-model.json` / `code-model.json` (section 3). No code change. |
| **Image, Edit, Upscale, Video** | Any model [stable-diffusion.cpp](https://github.com/leejet/stable-diffusion.cpp) supports, served by `sd-server` | Describe it in `C:\Northstar\Engine\config\models.json` (section 3). No gateway or page code change. |
| **Voice** and **Music** | Northstar integrates a specific voice engine (`desktop\audio\voice_server.py`) and music engine (`setup-audio.ps1`, `mode.ps1`) | Swapping the *engine* needs code changes; section 3 lists the HTTP contract to match and the files to touch. Swapping its *weights* may not. |

Only one engine holds the GPU at a time, so each slot only has to fit in VRAM on its own.

## 2. How to research models (for you or your AI)

1. **Ask the user** (hardware first): GPU model and VRAM (`nvidia-smi`), system RAM, free disk. Then what they care about: quality vs speed, license terms (commercial use?), content policy (filtered or unfiltered), languages, context length.
2. **Search the web for the current options, per slot.** Read recent sources: model cards, release notes, community benchmarks, the runtime's own supported-model list. Note each source's date. Anything older than a few months is probably not the best available.
3. **Filter hard:**
   - **Runtime support.** The LLM must run in llama.cpp (GGUF). Image/video models must be on stable-diffusion.cpp's supported list. A great model with no support in these runtimes is not usable here.
   - **Fit.** Weights at the chosen quantization, plus context/KV cache, plus text encoder and VAE (image models), must fit in VRAM, or offload to RAM at acceptable speed. Mixture-of-experts LLMs can keep some experts on the CPU (`cpu_moe`).
   - **License.** Read it. Some are research or non-commercial only.
   - **Maintenance and trust.** Prefer official or well-known quantizers. Check the repo's activity and recent community reports.
4. **Present 2-3 candidates per slot** with size, expected speed on this hardware, license and trade-offs. Say what you could not verify. Let the user pick.
5. **Download from the model's official or trusted repository.** Check the file size against the listing before and after. Never run a download script you haven't read.
6. **Wire it in** (section 3), **test** it (Northstar's page, then `tests\smoke.ps1`), and record the choice in the user's *local* notes, not in this repo.
7. Re-check periodically: the field moves fast.

**A shortcut for the Image, Edit, Upscale and Video slots:** setup's *Your Studio* step (also Manage > Image & video models > *Find an image or video model for this PC*) searches Hugging Face live, then ModelScope if Hugging Face can't be reached, for current models of the families in `desktop\gw\picker-families.json` (one per stable-diffusion.cpp recipe: the main file is searched, the text encoder and VAE it needs come with it). It shows up to three picks that fit the GPU: Best for this computer, Lighter and Also good. Image and Edit are ranked by speed per picture and by how much detail the file keeps, and of two that are equal there one whose license allows paid use comes first, then the bigger model; nobody's rating is used. Upscale puts the makers' own releases on GitHub first (`releases` in that file), with a small, quick one beside the best. Each has a plain line from the family's `about` and how it fits this GPU, plus license (a repack shows its original's) and uploader (Video, Music and Voice: Large, Medium and Small), and Show more for the rest, community fine-tunes included. A pick downloads every file (each checked against the SHA-256 the site lists) and adds its profile to `config\models.json`, so nothing is edited by hand. A video pick becomes the profile named `video` and adds a `video` block to it (`fps`, `inputs`: `text`, `image` or `both`, and `res`: the Quality buttons, `480` and/or `704`), which the Video tab follows; add the same block to a video profile you write by hand. A new model *family* appears once stable-diffusion.cpp supports it and it has an entry in that file; new quantizations and fine-tunes of a family appear by themselves. The same step has an **Edit** section (an edit pick becomes a profile with `"feature": "edit"` and `ui.editProfile`; Edit shows a switch once you have two) and an **Upscale** section (a 4x ESRGAN or MoSR file in `upscale_models\`, named in `ui.upscaler`). Your own upscaler: Manage > Add a model > *Image & video*, folder `upscale_models`, then *Use for Upscale* beside the file. The engine loads `.pth` and `.safetensors` files of those two kinds; Real-ESRGAN's small `realesr-general-x4v3` is another kind and is refused.

**A shortcut for the Chat / Code slot:** the page's Manage sheet > Add a model > *Suggested for this computer* runs [llmfit](https://github.com/AlexsJones/llmfit) (MIT) on the host PC: it reads the GPU, VRAM and RAM and rates the llama.cpp models in its catalogue for fit and speed, with their GGUF downloads. It is a starting point, not research: its catalogue can miss the newest or fine-tuned models, and speeds are estimates. "Get llmfit" puts its Windows build in `C:\Northstar\Engine\tools\llmfit\`; a copy you installed yourself (`winget install AlexsJones.llmfit`) works too.

## 3. Wiring a model in

### Chat / Code LLM
Copy `desktop\config\chat-model.example.json` to `C:\Northstar\Engine\config\chat-model.json` (and `code-model.example.json` to `code-model.json`) and set at least `gguf`:

```json
{
  "name": "My chat model",
  "gguf": "C:\\Northstar\\Engine\\models\\YOUR-MODEL.gguf",
  "mmproj": "",
  "ctx": 32768,
  "cpu_moe": 0,
  "kv_type": "q8_0",
  "extra_args": "",
  "server": "C:\\Northstar\\Engine\\llama.cpp\\llama-server.exe"
}
```
- `mmproj`: the vision projector, if the model has one and you want image input.
- `ctx`, `cpu_moe`, `kv_type`: tune to your VRAM. Less VRAM: lower `ctx`, raise `cpu_moe` (MoE models), or pick a smaller quantization. `cpu_moe: -1` leaves the placement to llama.cpp (`--fit`), which is what the first model picked in the page gets; set a number to tune it yourself.
- `kv_type`: `q8_0` takes about half the VRAM of `f16` for the same `ctx`. Spend what it frees on a longer `ctx` or a lower `cpu_moe` (more of the model on the GPU = faster answers); use `f16` if the model's card warns against quantized KV.
- `--cache-reuse` (in `extra_args`) looks tempting for long chats, but llama.cpp switches it off when a vision projector (`mmproj`) is loaded and for models whose memory can't be shifted (hybrid / recurrent ones). `llama-server.log` then says `cache_reuse is not supported`. Reusing the unchanged start of a chat is on without it.
- `extra_args`: any extra `llama-server` flags the model's card recommends.
- If Chat and Code have identical settings they share one llama-server, so switching is instant.
- **Without these files the code falls back to a placeholder path that won't exist on your machine, and the LLM will fail to start.** Create them before first use.

### Chat / Code engine: llama.cpp or Magnitude
llama.cpp is the default. [Magnitude](https://magnitude.dev) is an optional second engine: often faster to answer on big mixture-of-experts models (it streams experts from RAM and the SSD and tunes the model for your GPU), but slower to load. Choose in the page: **Manage > Chat & Code engine**, which also lists the pros and cons. It applies the next time Chat or Code loads its model (the page offers **Reload now**); the gateway needs no restart.
- Install Magnitude yourself (its own installer, or its CLI) and get a model in it. Magnitude runs models from its own list, named by a **Magnitude model ID** (`magnitude models list` on the host computer, or its Models page): `hf:owner/repo/file.gguf` or `local:...`. A GGUF you already have can be added with `magnitude models folders add <folder>`. **Manage > Chat & Code models** shows Magnitude's models once you tap Magnitude: **Use for Chat** or **Use for Code** picks the model and the engine together, so there is no ID to paste. Vision files are not used by Magnitude.
- Northstar starts `magnitude serve` when neither it nor the Magnitude app is running, and `tools\magnitude-bridge.ps1` on llama-server's port (8099), so Chat, Code and Clip need no other change. The first load of a model can take minutes (Magnitude tunes it); later loads about 40 s.
- Magnitude tunes models on the GPU while it waits. With **Quit Magnitude when Studio needs the GPU** on (the default), Northstar quits it completely before any other engine starts, including a Magnitude app you opened yourself. Off: only its model is unloaded. If you registered `magnitude serve` as a service that restarts itself, it will come back: turn that off, or the switch.
- Saved in `C:\Northstar\Engine\config\northstar.json`: `"llmEngine": "llama" | "magnitude"` and a `"magnitude"` block (`chat`, `code`, `exe`, `port`, `quitForGpu`, `loadTimeoutSec`); see `desktop\llm-config.ps1`.

### Image / video
Video takes the most GPU memory of anything in Northstar, and how much depends on the model and clip size you pick. stable-diffusion.cpp's [video guide](https://github.com/leejet/stable-diffusion.cpp/blob/master/docs/wan.md) notes that even ~12 GB cards need `--vae-tiling` for some video models.

Put the files under `C:\Northstar\Engine\image-models\` in sd-server's layout: `diffusion_models\`, `text_encoders\`, `vae\`, `upscale_models\`. Then copy `desktop\config\models.example.json` to `C:\Northstar\Engine\config\models.json` and describe them: each entry under `profiles` has a `label`, an sd-server `recipe` name and the component file paths relative to `C:\Northstar\Engine\image-models` (use the recipe and files the model's stable-diffusion.cpp docs give). `preload` is optional: a model sd-server loads at start, before a profile is asked for. Profile keys are yours to choose, except that a profile named `video` is used for video and one named `edit` for image edits. The page builds its image picker from your profiles. To control it (button labels and notes, step ranges, sampler settings such as guidance, size, which profile edits use), add an optional `ui` block; `models.example.json` explains each field. Setting up a new model family usually means reading its stable-diffusion.cpp recipe for the right `recipe`, files and sampler settings.

### Voice and music: swapping weights vs swapping the engine

These two slots are the part of Northstar that is **code-defined, not config-defined.** `desktop\audio\voice_server.py` is a small server around one voice engine, and the music engine is installed by `desktop\tools\setup-audio.ps1` and driven by the music task in `desktop\gateway.ps1`. The names the page shows can be changed under `ui.engines` in `models.json`, but the engine itself needs a code change. `install-ffmpeg.ps1` is needed for MP3 output.

**Swapping weights inside the same engine** (a different checkpoint of the engine already installed) needs no Northstar change: setup's *Your Studio* step lists the engine's own models, searched live (`desktop\gw\picker-audio.json`). For Music, ACE-Step 1.5's models from its Hugging Face organization, each with the biggest song planner (its language model) that fits the GPU; the pick downloads them into `audio\ace-step\checkpoints` and sets `ACESTEP_CONFIG_PATH` and `ACESTEP_LM_MODEL_PATH` in `audio\ace-step\.env` (also saved in `config\music.json`). For Voice, Chatterbox Turbo, the original Chatterbox or Chatterbox Multilingual (with its language); the pick downloads into `audio\voice\models` and writes `config\voice.json`, which `voice_server.py` reads. Either takes effect the next time that engine starts. A newer checkpoint of ACE-Step 1.5 appears by itself; a new Chatterbox model needs a line in `picker-audio.json` and its class in `voice_server.py`. `prefetch-music-models.ps1` is an optional by-hand download of one fixed set.

**Swapping the engine itself.** Research current options first (section 2; do not default to one). Then the cleanest route is to leave the gateway and page alone and make the new engine **speak the same small HTTP contract** the old one does, on the same loopback port. Then change only the install and start steps. The gateway handles tasks, progress, saving and the gallery.

*Voice contract* (a server on `127.0.0.1:8002`; `voice_server.py` is the reference implementation):

| Route | Gateway sends | Server answers |
|---|---|---|
| `GET /health` | | `200` once the model is loaded |
| `GET /voices` | | `{"voices":[{"name","seconds"}],"ref":{"min","max"}}`, the saved voice samples; `ref` = seconds of a sample the engine needs (more than `min`) and uses (`max`, or null if unknown); the page shows it next to the recorder |
| `POST /voices` | `{"name","wav"}` (base64 WAV, longer than `ref.min` s) | `{"ok":true,"name","seconds"}` |
| `POST /voices/delete` | `{"name"}` | `{"ok":true}` |
| `POST /tts` | `{"text","voice","temperature"}` (`voice` empty = built-in voice) | `{"wav": <base64 WAV>, "sr","seconds","ms"}`, or `{"error"}` with a 4xx |

*Music contract* (a server on `127.0.0.1:8001`; the gateway's music task in `gateway.ps1` talks to ACE-Step's REST API this way):

| Route | Gateway sends | Server answers |
|---|---|---|
| `GET /health` | | any status below 500 means "up" |
| `POST /release_task` | `{"prompt","lyrics","duration",...}` plus optional `bpm`, `key_scale`, `time_signature` | `{"data":{"task_id"}}` |
| `POST /query_result` | `{"task_id_list":[id]}` | `{"data":[{"status": 0 working, 1 done, 2 failed, "progress_text","result"}]}`; on done, `result` lists items whose `file` is a URL path |
| `GET <that file path>` | | the audio bytes (the gateway saves them, as MP3 when ffmpeg is present) |
| `POST /v1/create_sample` | `{"query","instrumental","vocal_language"}` | the engine's own lyric/caption helper (used by "auto lyrics"; skip it if your engine has none) |

Music is more tightly tied to its engine than voice is (lyric writing, tempo and key fields). Expect to adapt the music task stages (`starting`, `composing`, `downloading` in `gateway.ps1`) rather than only wrap a server.

**Files to touch when you swap an engine:**

1. `desktop\tools\setup-audio.ps1`: create the new engine's environment and download its weights.
2. `desktop\audio\voice_server.py` (voice) or your own adapter server (music): serve the contract above.
3. `desktop\mode.ps1`: the `'voice'` / `'music'` start blocks (`$VoiceDir`, `$VoicePy`, `$VoicePort`, `$AceDir`, `$AcePort`, and the `Start-Detached` line). Keep the port, or change it here and in `$Voice` / `$Music` in `gateway.ps1`.
4. `desktop\gateway.ps1`: only if the contract differs. The readiness check (`Engine-Ready`) and the task code are the places.
5. `models.json`, `ui.engines`: the names the page displays.

**Check it:** run `tests\smoke.ps1`, switch to Voice or Music in the page and make one clip, and read `C:\Northstar\Engine\logs\voice-server.log` / `music-server.log` if it does not come up. The engine must free the GPU when `mode.ps1` stops it, because only one engine holds the GPU at a time. Record your choice in your own local notes (`MY-NORTHSTAR.md`), not in this repo.

## 4. Where files go

| Folder | What goes there |
|---|---|
| `C:\Northstar\Engine\models\` | LLM GGUFs and vision projectors |
| `C:\Northstar\Engine\image-models\diffusion_models\`, `text_encoders\`, `vae\`, `upscale_models\` | Image and video components |
| `C:\Northstar\Engine\audio\...` | Voice and music engines and weights (created by `setup-audio.ps1`) |

A finished download gets a `<file>.done` marker so reruns skip it.

## 5. Download scripts

`desktop\tools\download-gguf.ps1 -Repo owner/Some-Model-GGUF -Files ...` downloads the GGUF files you chose into the models folder: resumable, retries slow connections, and writes a `.done` marker per finished file. The welcome screen and Manage's model picker use the same kind of download. `prefetch-music-models.ps1` fetches the files the music engine (ACE-Step 1.5) needs; it is part of the voice and music install, not a model choice.

## 6. Hugging Face tokens

Most open models need no token. For a gated model, download it with your own token on the host PC (for example `huggingface-cli login`, which stores it in your user profile). Never put a token in a script in this repo.

## 7. Licenses

Check each model's license before you use its output. Some are non-commercial or research-only.
