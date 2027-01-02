# Secrets, logins and personal values

**Rule:** nothing personal goes in git. This repo only ships placeholders (`YOUR-...`) and `*.example.json` files.

## Where each thing lives

| What | Where | Made by |
|---|---|---|
| Northstar Code (OpenCode) password | `C:\Northstar\Engine\secrets\opencode-password.txt` (host computer) | `setup-code.ps1` makes a random one |
| Northstar Code username (optional, default `opencode`) | `C:\Northstar\Engine\secrets\opencode-username.txt` | you, or `scripts\set-opencode-login.ps1` |
| OpenCode's own server key (new random one at every start; only the gate uses it) | `C:\Northstar\Engine\secrets\opencode-server-key.txt` | `mode.ps1`, automatically |
| Key to the language model, once the front door runs the engines | `C:\Northstar\Engine\secrets\model-key.txt`; OpenCode's settings hold it too (`%ProgramData%\opencode`), and every Windows account of this computer can read those. It opens the language model and nothing else | `northstar.exe`, automatically |
| Key between a test copy of the front door and the running gateway (gone after `try-stop`) | `C:\Northstar\Engine\secrets\door-key.txt` | `northstar.exe`, automatically |
| The same keys on their way into OpenCode (its server key, GitHub's and the add-ons'), when the agent has its own Windows account; written again at every start | `C:\Northstar\Engine\agent\run.json`: you, administrators and the agent may read it. The copy to a second computer (`scripts\extras\backup-host.ps1`) leaves it out | `mode.ps1`, automatically |
| Northstar's own sign-in, when you turned it on: how your password is checked (Argon2id, never the password itself) and your passkeys' public halves | `C:\Northstar\Engine\secrets\login.json` | `northstar.exe`, when you turn it on in Settings |
| Who is signed in (hashes only), and wrong tries | `C:\Northstar\Engine\secrets\login-devices.json` | `northstar.exe`, automatically |
| The mark that the sign-in is on (empty). While it is there nothing answers in the front door's place. To turn the sign-in off when you can't sign in: stop Northstar, then `northstar.exe login off --root C:\Northstar\Engine` | `C:\Northstar\Engine\secrets\login-in-use` | `northstar.exe`, automatically |
| Key for Northstar's own scripts while the sign-in is on (new at every start; it only reads how Northstar stands) | `C:\Northstar\Engine\secrets\program-key.txt` | `northstar.exe`, automatically |
| Code sign-in sessions (hashes only) | `C:\Northstar\Engine\secrets\code-gate-sessions.txt` | the gate, automatically |
| Host computer tailnet name | `C:\Northstar\Engine\config\northstar.json` → `publicHost` | you (copy `desktop\config\northstar.example.json`) |
| Laptop settings: page URL, SSH target, laptop folder | `northstar.config.json` in the repo root (gitignored) | you (copy `northstar.config.example.json`) |
| SSH key (laptop → host computer) | your Windows user's `.ssh` + ssh-agent | `ssh-keygen`, then add the public key to the host computer's `authorized_keys` |
| Electricity rate (cost tracker) | `C:\Northstar\Engine\config\electricity.json` | the page (Cost panel) |
| GitHub token for the Code GitHub add-on (optional) | `C:\Northstar\Engine\secrets\github-token.txt` (host computer), one line | you (see below) |
| Voice Control key (optional): lets Freefall on your laptop use the Chat model, nothing else | host computer: only its SHA-256, `C:\Northstar\Engine\secrets\voice-control-key.txt`; laptop: `northstar.config.json` → `voiceControl.key` (gitignored) | Code > Voice Control > Make a key |
| Key for a Code add-on (optional, one per add-on) | `C:\Northstar\Engine\secrets\mcp-<name>-token.txt` (host computer), one line | you (see below) |
| Hugging Face / other API tokens | your user profile (for example `huggingface-cli login`) | you |

## Set up the Code login

1. On the host computer: `powershell -ExecutionPolicy Bypass -File C:\Northstar\Engine\tools\setup-code.ps1` (makes a random password).
2. To pick your own login from the laptop: `powershell -ExecutionPolicy Bypass -File scripts\set-opencode-login.ps1`.
   It asks for the username and password, sends them over SSH on stdin (never on a command line or in a laptop file), and restarts OpenCode.

## GitHub add-on token (optional)

The Code page's GitHub add-on lets the agent read repositories, files, issues and pull requests without cloning them. It uses GitHub's own MCP server, read-only.

1. On github.com: Settings > Developer settings > Fine-grained tokens > Generate new token. For public repos only, choose "Public repositories (read-only)"; for your private ones, pick them and give Contents, Issues and Pull requests read-only access.
2. In Northstar: Code > Settings > switch on GitHub add-on. It asks for the token: paste it and Save key, then Restart workspace. The key button next to the switch changes or removes it later. (By hand instead: save it as the only line of `C:\Northstar\Engine\secrets\github-token.txt`.) Don't paste it into a chat.

`mode.ps1` reads the file into an environment variable when it starts OpenCode, so the token never sits in `opencode.json`. Delete the file to turn the add-on off for good.

## Add-on keys (optional)

Most add-ons in Code > Settings > Add need no key. If yours does, type it in the Add form's "Key or token" box, or later with the key button on the add-on's row, then Restart workspace. The row then says "key set". A server address gets it as `Authorization: Bearer <key>`; a program on this PC gets it in the environment variable you name in "Key variable it reads" (for example `MY_API_KEY`).

The page sends the key once; the gateway saves it as the only line of `C:\Northstar\Engine\secrets\mcp-<name>-token.txt` (you can also write that file by hand) and never sends it back. Like the GitHub token, `mode.ps1` hands it to OpenCode through an environment variable, so it never sits in `opencode.json`. Removing an add-on deletes its key. Servers that need a browser sign-in (OAuth) aren't supported from the page yet.

## Lock down the secrets folder (recommended)

Only your Windows user should read it:
```powershell
icacls C:\Northstar\Engine\secrets /inheritance:r /grant:r "$($env:USERNAME):(OI)(CI)F" "SYSTEM:(OI)(CI)F"
```

## Before you push anything

Run a quick check from the repo root (Git Bash or WSL):
```bash
git grep -nIE "ts\.net|100\.[0-9]+\.[0-9]+\.[0-9]+|C:\\\\Users\\\\|password\s*[:=]|token|api[_-]?key" -- . ':!docs/SECRETS.md'
```
Anything that's not a placeholder or a variable name should not be committed. A tool like `gitleaks` or `trufflehog` is even better.

## For AI assistants

Never ask for, print, guess or store a password, token or key. Point the user to the files above and let them do it.
