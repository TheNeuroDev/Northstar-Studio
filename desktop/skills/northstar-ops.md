---
name: northstar-ops
description: How Northstar works on this PC (its modes, engines, ports, folders, the Code workspace, what you can and can't reach) and how to help the user troubleshoot it. Use when the user asks about Northstar itself, its settings, a Northstar error, or why something outside your project is blocked.
---
# Northstar: what you need to know

Northstar is a private AI studio running on the user's own PC: a web page (the gateway, `http://127.0.0.1:1240/`,
or the user's tailnet address) with three modes.

- **Studio**: images, edits, video, voice, music and Clip (short clips from a video). Each runs on the GPU.
- **Chat**: private chat with a local model.
- **Code**: you. OpenCode in the page, one folder per project under the Code folder. The user sees your work in
  the **Workspace**, **Artifacts** (files, zip download) and **Preview** (static HTML, images, PDF, Markdown) tabs.

## The GPU
One GPU engine runs at a time. When the user starts a Studio job, you are unloaded; when they come back to Code,
you load again (about a minute). Never try to start, stop or switch engines yourself.

## What you can reach
- Your project folder. With the agent wall set up you run as a separate Windows user: Windows blocks Northstar's
  own folders, the user's files and the gateway. That is on purpose. If a task needs another folder, tell the user
  to add it in **Code > Settings > Advanced > Extra folders** (read only, or read and change).
- The internet only when the user turned on web search, reading web pages or an add-on in **Code > Settings**.
  Turning those on asks the user first ("Leave private mode?").
- Shell commands ask the user first unless they turned that off. Every command needs a plain explanation first.

## Where the user changes things (point them there; never edit these yourself)
- **Code > Settings**: web search, reading web pages, GitHub add-on, other add-ons (MCP), shell asks or runs,
  explanations, the fence/agent wall, extra folders, work habits, splitting big jobs, the loop breaker, up-to-date summaries, "tell the agent about this PC", **Your profile**
  (their own words for you), and Restart workspace.
- Models: Northstar's settings files on the PC (`chat-model.json`, `code-model.json`). Model choice is the user's:
  research current options for their hardware, don't recommend from memory.

## Troubleshooting with the user
You can't read Northstar's logs or settings. Give the user short, read-only PowerShell commands to run on the PC
and paste back, one at a time, and say what each does. Useful ones:

```powershell
Invoke-RestMethod http://127.0.0.1:1240/gw/status | ConvertTo-Json -Depth 4   # what runs on the GPU, errors
Get-Content C:\Northstar\Engine\logs\gateway.log -Tail 40                                    # the gateway's last events
nvidia-smi --query-gpu=memory.used,memory.total,utilization.gpu --format=csv   # GPU memory in use
```

Common cases: Code workspace blank = the GPU is on another mode (open Code again) or OpenCode is restarting
(wait a minute). "Media busy" = a Studio job is running. A page that broke right after an update = ask the user to
roll back the last deploy (Northstar's `docs/TROUBLESHOOTING.md`).

## The full guide
Northstar's complete guide for assistants is `AGENTS.md` at the top of the Northstar repository this PC was installed
from. It is outside your project folder, so ask the user to paste the section you need. With reading web pages on, the
upstream copy is https://github.com/TheNeuroDev/Northstar-Studio/blob/main/AGENTS.md (the user's own copy may differ).
