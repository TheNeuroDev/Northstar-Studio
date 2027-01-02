# Private web search

Off by default. When it's on, Chat and Code search the web through a search engine that runs on your host computer (SearXNG), sent out through Tor, and open result pages the same way.

## What it hides, and what it doesn't

- **Hides:** your home IP address, your accounts and cookies, and which searches came from the same person (searches change between four Tor circuits, and each page gets its own).
- **Doesn't hide:** the words you search for and the pages that are opened. The search engines and the sites see them. A very specific search (an address, a full name) can still point to you, so keep personal details out of searches. That's why Chat shows you the words before they go out.
- A Tor exit can read or change plain `http` pages (not `https` ones). Your internet provider can see that the host computer uses Tor, though not what for.
- **Not covered:** in Code, shell commands you approve, add-ons (MCP), the GitHub add-on and model downloads go out the usual way.
- When SearXNG starts, it fetches a public list of tracking links to strip from results, through the same route.

## Install and turn on

1. On the host computer, in PowerShell: `powershell -ExecutionPolicy Bypass -File C:\Northstar\Engine\tools\setup-search.ps1`. It installs SearXNG (a pinned commit) in its own Python 3.11 environment and the Tor Expert Bundle, checks both downloads against their SHA-256 (Tor also comes from the Tor Project's archive, once a newer version has replaced the pinned one), then runs a self-test: one search, and one page through Tor that `check.torproject.org` confirms is Tor. About 200 MB in `C:\Northstar\Engine\search`. Needs uv (`setup-audio.ps1` installs it). `-Remove` deletes it.
2. Chat settings or Code > Settings > **Web search** > **Private web search** on. Turning it on asks first ("Leave private mode?").
3. If Code is running, press **Restart Code** under the switch (a reply in progress stops). Until then Code keeps its usual web search, and the page says it is not private yet.

## How it works

- **Chat:** tap **Search** in the message box, then send. The Chat model writes a short search from your message, you see it and can change it (**Show each search before it goes out**, on by default), then the results and the top result pages (**Pages Chat reads per search**, 2) go into the message, marked as information, not instructions. The links show under your message.
- **Code:** OpenCode's own web search (Exa, an outside company) and its page reads are switched off. The agent gets `web_search` and `web_fetch` instead, which ask you before each search and page while the preview is on. Code's own **Web search** and **Read web pages** switches still decide whether the agent may use them.
- **Routes:** **Tor** (default), **Your own proxy** (a `socks5h://`, `socks5://`, `http://` or `https://` address with a port, for example a VPN's SOCKS5 proxy), or **Direct** (engines see your home IP, but no account or cookie).
- **Fails closed:** if the helper, SearXNG or Tor isn't running or can't connect, the search says so and nothing is sent. It never falls back to Exa or your home connection.
- **The first start on Tor can take some minutes.** The page says how far it is ("Connecting to Tor (45%)"), and it is waited for as long as it moves. It is called stuck only when Tor gets no further for two minutes, finds no way out, or says that the clock is wrong. Tor keeps its notes in `search\tor-data`, so later starts should be quicker.
- **On demand:** nothing runs until the first search. The gateway starts `tools\search_helper.py`, which starts SearXNG and Tor, and everything stops after **15 idle minutes** (`idleStopMin`) or with **Stop** in the settings.
- **Limits:** 10 searches a minute and 30 pages a minute (`perMinute`), a 2 MB cap per page, at most 5 redirects, only the usual web ports (80 and 443), and a 20 s timeout (`timeoutSec`).

## Settings

`C:\Northstar\Engine\config\search.json` (not in git; `desktop\config\search.example.json` shows the shape). The page writes it. Unknown or bad values fall back to the defaults, and a proxy route with no address falls back to Tor.

| Key | Default | What |
| --- | --- | --- |
| `enabled` | `false` | Chat's Search button and Code's private tools |
| `route` | `tor` | `tor`, `proxy` or `direct` |
| `proxy` | `""` | Address for the `proxy` route |
| `proxyPages` | `false` | Read pages through a proxy that runs on the host computer or in the home network (see Security) |
| `preview` | `true` | Show each search (and in Code, each page address) before it goes out. The new Chat begins with this and then has its own switch in Chat settings |
| `fetch` | `true` | Read result pages |
| `chatPages` | `2` | Pages Chat reads per search (0 to 5) |
| `engines` | DuckDuckGo, Brave, Bing | SearXNG engines. Also Google, Qwant, Stack Overflow, GitHub, MDN and PyPI. Wikipedia isn't offered: SearXNG sends it a contact address |
| `idleStopMin`, `timeoutSec`, `perMinute` | 15, 20, 10 | See above |

## Security

- The helper (8890), SearXNG (8891) and Tor's SOCKS port (9052) listen on `127.0.0.1` only. Tor accepts SOCKS from `127.0.0.1` only and has no control port.
- The helper answers only the gateway: each request must carry a key it writes to `secrets\search-helper-key.txt` at every start. With Code's agent user set up (`tools\setup-agent-user.ps1`), the agent can't read that folder, so its only way in is the gateway's `/gw/agent/search` and `/gw/agent/fetch`, open only while the settings allow them. Without the agent user, the agent runs as you and could read the key, as it could anything of yours. Requests with an `Origin` or another `Host` are refused.
- SearXNG answers only requests with a key that the helper makes at each start and hands over in the process's environment, which other Windows users can't read.
- **What can't be closed:** Tor has no password for its SOCKS port (a name and password there only pick the circuit), so any program on the host computer, the Code agent's approved shell commands included, could go out through Tor while it runs. It stops when idle. And without the agent user, whatever runs as you could read both keys.
- Page fetches refuse addresses on the host computer, the home network and the tailnet (`localhost`, private and link-local ranges, `100.64.0.0/10`, `.local`, `.ts.net` and more), in every spelling of an IP address, and check each redirect again. On **Direct** the name is looked up once, and the address that was checked is the one that is opened. On Tor and a proxy the name is looked up there, never locally (`socks5://` counts as `socks5h://`).
- A proxy could be led back into the home network by a public name that points there, and it doesn't tell. Tor and a proxy on the internet can't reach your network. One on the host computer or in the home network can, so it opens no pages (searches still work) unless you turn on **Read pages through a proxy at home**. Then only the checks by name and address are left.
- The host computer's own proxy settings (`HTTPS_PROXY`, `NO_PROXY`) are ignored: they could lead round the route you picked.
- Search words and page addresses are never written to a log (SearXNG writes none once it runs), and no search or page is kept on disk. Nothing is added to the words.
- Results and pages are information, not instructions: Chat shows them as text, and the Code agent's rules say so.

## Licenses

SearXNG is AGPL-3.0 and Tor is BSD-3-Clause. Both are downloaded unmodified and run as separate programs; neither is in this repo. See `THIRD-PARTY-NOTICES.md`.

## Troubleshooting

- **"Tor stopped while connecting" or "doesn't get further than":** the network may block Tor. Pick **Your own proxy** or **Direct**.
- **"The search engines refused Tor this time":** some engines block Tor at times. **Try again** gets a new circuit, or tick other engines.
- **"Port … is taken":** another program uses 8890, 8891 or 9052. Stop it, or run your own Tor elsewhere: Northstar's Tor uses 9052 so a Tor on 9050 or 9150 keeps working.
- **SearXNG won't start:** see `C:\Northstar\Engine\search\searxng.log`.
- **How well it works here:** `tests\search_measure.py` sends 50 made-up searches each way and prints how many worked, how long they took and why the others failed.
- **Check it really uses Tor:** run `setup-search.ps1` again: its self-test opens `check.torproject.org` through the route.
