# Secrets, logins and personal values

**Rule:** nothing personal goes in git. This repo only ships placeholders (`YOUR-...`) and `*.example.json` files.

## Where each thing lives

| What | Where | Made by |
|---|---|---|
| Northstar Code (OpenCode) password | `C:\AI\secrets\opencode-password.txt` (desktop) | `setup-code.ps1` makes a random one |
| Northstar Code username (optional, default `opencode`) | `C:\AI\secrets\opencode-username.txt` | you, or `scripts\set-opencode-login.ps1` |
| OpenCode's own server key (new random one at every start; only the gate uses it) | `C:\AI\secrets\opencode-server-key.txt` | `mode.ps1`, automatically |
| Code sign-in sessions (hashes only) | `C:\AI\secrets\code-gate-sessions.txt` | the gate, automatically |
| Desktop tailnet name | `C:\AI\config\northstar.json` → `publicHost` | you (copy `desktop\config\northstar.example.json`) |
| Laptop settings: page URL, SSH target, laptop folder | `northstar.config.json` in the repo root (gitignored) | you (copy `northstar.config.example.json`) |
| SSH key (laptop → desktop) | your Windows user's `.ssh` + ssh-agent | `ssh-keygen`, then add the public key to the desktop's `authorized_keys` |
| Electricity rate (cost tracker) | `C:\AI\config\electricity.json` | the page (Cost panel) |
| GitHub token for the Code GitHub add-on (optional) | `C:\AI\secrets\github-token.txt` (desktop), one line | you (see below) |
| Key for a Code add-on (optional, one per add-on) | `C:\AI\secrets\mcp-<name>-token.txt` (desktop), one line | you (see below) |
| Hugging Face / other API tokens | your user profile (for example `huggingface-cli login`) | you |

## Set up the Code login

1. On the desktop: `powershell -ExecutionPolicy Bypass -File C:\AI\tools\setup-code.ps1` (makes a random password).
2. To pick your own login from the laptop: `powershell -ExecutionPolicy Bypass -File scripts\set-opencode-login.ps1`.
   It asks for the username and password, sends them over SSH on stdin (never on a command line or in a laptop file), and restarts OpenCode.

## GitHub add-on token (optional)

The Code page's GitHub add-on lets the agent read repositories, files, issues and pull requests without cloning them. It uses GitHub's own MCP server, read-only.

1. On github.com: Settings > Developer settings > Fine-grained tokens > Generate new token. For public repos only, choose "Public repositories (read-only)"; for your private ones, pick them and give Contents, Issues and Pull requests read-only access.
2. On the desktop, save it as the only line of `C:\AI\secrets\github-token.txt` (Notepad is fine). Don't paste it into a chat or the page.
3. In Northstar: Code > Settings > GitHub add-on, then Restart workspace.

`mode.ps1` reads the file into an environment variable when it starts OpenCode, so the token never sits in `opencode.json`. Delete the file to turn the add-on off for good.

## Add-on keys (optional)

Most add-ons in Code > Settings > Add need no key. If your own add-on's server wants one (an API key or token sent as `Authorization: Bearer ...`):

1. On the desktop, save the key as the only line of `C:\AI\secrets\mcp-<name>-token.txt`, where `<name>` is the add-on's name in Northstar (for example `mcp-my-docs-token.txt`).
2. In Northstar: Code > Settings > Restart workspace. The add-on's row then says "key set".

Like the GitHub token, `mode.ps1` hands it to OpenCode through an environment variable, so it never sits in `opencode.json` or on the page. Servers that need a browser sign-in (OAuth) aren't supported from the page yet.

## Lock down the secrets folder (recommended)

Only your Windows user should read it:
```powershell
icacls C:\AI\secrets /inheritance:r /grant:r "$($env:USERNAME):(OI)(CI)F" "SYSTEM:(OI)(CI)F"
```

## Before you push anything

Run a quick check from the repo root (Git Bash or WSL):
```bash
git grep -nIE "ts\.net|100\.[0-9]+\.[0-9]+\.[0-9]+|C:\\\\Users\\\\|password\s*[:=]|token|api[_-]?key" -- . ':!docs/SECRETS.md'
```
Anything that's not a placeholder or a variable name should not be committed. A tool like `gitleaks` or `trufflehog` is even better.

## For AI assistants

Never ask for, print, guess or store a password, token or key. Point the user to the files above and let them do it.
