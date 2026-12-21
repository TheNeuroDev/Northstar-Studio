# Hand-off

The last AI session that changed this repo rewrites this file before it stops, finished or not (rules: `AGENTS.md`, "Rules for changing this repo"). The next session, AI or person, reads it first. Keep it short: plain sentences, file names, no personal values.

Reviewer: the work is on the branches below, starting at the `baseline` tag. `git log --oneline baseline..BRANCH` lists it and `git format-patch baseline..BRANCH` exports it for the real repo.

## Last session
- Date: 2026-12-20
- Model: Qwen4 35B (northstar-code), Northstar Code agent user
- Started from (newest CHANGELOG line at the start): "Fix: renaming Code's model in Manage left the old name in the Code window"
- Branches: `audit-fixes-1-12` (merged, PR #44), `pii-hardware-comments` (merged, PR #45), `fix-body-read-copytoasync` (merged, PR #46), `audit-fixes-13-16` (merged, PR #47), `gate-bom-fix` (merged, PR #48), `mobile-testing-doc` (PR #49, the checklist doc below). PR #47 and #48 are deployed and verified live 2026-12-20 (gateway + gate restarted; backup: `C:\AI\archive\deploy-20261220-070852`).

## Done and tested
Fixed audit bugs 1-12 (plan and recommended choices in `AUDIT-PLAN.md`):
- 1 zip-slip on import: every zip entry validated against the temp folder, whole import refused on a bad entry (`desktop\gw\code.ps1` `$ImportScript`).
- 2 unbounded request body: one global limit, enforced in all four spots — `Content-Length` pre-check (413) plus a cap during the copy (`desktop\gateway.ps1` `$LlmScript`, `desktop\gw\http.ps1` `Begin-Request`, `desktop\gw\llmstream.ps1` `$PumpScript`).
- 3 download SSRF: redirects followed by hand (max 4), every target checked — loopback/link-local refused, private LAN only with `downloadAllowLan`; real 10-min start timeout + `downloadStallSec` stall watchdog (`desktop\gw\models.ps1` `$ModelDownloadScript`).
- 4 CSRF: state-changing routes require a matching `Origin` (missing also refused); `/gw/memory/add`, `/gw/notify/send`, `/gw/agent/job` exempt (`desktop\gw\routes.ps1`).
- 5 blocking test ping: `/gw/notify/test` now starts the ping and answers via `Park` when it ends (`desktop\gw\notify.ps1`).
- 6 import zip limit: `importMaxMb` setting, declared-size check before download, cap during copy, free-space check before download (`desktop\gw\code.ps1`).
- 7 zip junctions: manual recursive walk skipping reparse-point directories (`desktop\gw\code.ps1` `$ZipScript`).
- 8 `Inside` junctions: full component walk refusing reparse points (`desktop\gw\http.ps1`). Also fixed a short/long-name mismatch found while testing: `$base` is now resolved with `GetFullPath` so an 8.3 name (e.g. `C:\Users\YOU~1`) still matches.
- 9 unknown free space: upload refused (507) when free space can't be checked (`desktop\gw\models.ps1`).
- 10 engine-delete: reparse-point walk before deleting, refuses nested junctions (`desktop\gw\models.ps1`).
- 11 `/gw/code/save`: `m` now required (400 if missing/invalid) (`desktop\gw\code.ps1`).
- 12 `$LlmPool` write timeout: 2-minute write timeout mirroring `$FilePool` (`desktop\gateway.ps1` `$LlmScript`).
- New limits (`bodyMaxMb`=64, `importMaxMb`=2048, `downloadStallSec`=120, `downloadAllowLan`=false) via `Get-NorthstarLimits` in `desktop\llm-config.ps1`, defaults when keys are missing; shapes shown in `desktop\config\northstar.example.json`.
- Test helpers that POST now send an `Origin` header (`tests\task_cancel_test.ps1`, `image_job_api_test.ps1`, `code_edit_test.ps1`, `code_import_delete_test.ps1`, `switch_test.ps1`, `gateway_freeze_test.ps1`).
- Found by a live test after the deploy (not in the original audit): the body read-ahead called `CopyToAsync($ms, $cts.Token)` — an overload that does not exist in .NET Framework (the 2-argument form takes a buffer size; the cancellation-token form takes 3 arguments), so every POST with a body failed with 500. Fixed to the 3-argument form with an 80 KB buffer (`desktop\gw\http.ps1` `Begin-Request`). Verified live: POST with Origin 200, without Origin 403, page and `/gw/status` fine.

Audit fixes 13-15 (second batch, same plan and recommended choices):
- 13 XFF log spoofing: `Caller` (`desktop\gw\llmstream.ps1`) now labels the `X-Forwarded-For` value `(unverified)` in chat-log lines — it is client-set, so it stays a hint, never an identity. Log text only, no behavior change.
- 14 HF token on redirects: the download script (`desktop\gw\models.ps1` `$ModelDownloadScript`) attached the `Bearer` token to **every** redirect hop; it now attaches it only when the current hop's host is `huggingface.co` (the same condition that decides whether to send it at all). A CDN hop gets no token. The audit called this "unverified", but the manual redirect loop re-attaches the token explicitly, so the leak was certain by code reading — no live test needed to justify the fix.
- 15 gate Origin check: `allowedOrigin` (`desktop\tools\code-gate.js`) compared `Origin` against the request's own `Host` header (client-set: a local process or DNS-rebinding page can match them). It now compares against `publicHost` from `config\northstar.json` (read per request; scheme/port stripped, lowercased). Without `publicHost` in the config the old same-host check applies, so nothing breaks for a not-yet-configured install. Verified with a throwaway gate instance on a test port and a fake config: configured host accepted (401 = reached the credential check), spoofed `Origin`+`Host` refused (403), localhost+localhost refused (403), `GET /__northstar/check` unchanged (401), no-`publicHost` fallback keeps the old behavior (401).
- 16 clip `output_format`: **does not exist** in the current code. The `/gw/clip` route reads only `url|upload`, `count`, `style`, `ratio`, `min`, `max` — all whitelisted or clamped — and the engine always exports MP4 (`Clip-Save` hardcodes `.mp4`). `git log -S output_format` over `clip.ps1`/`clip_run.py` finds no commit that ever had it. No change made; the audit item is stale.

Deploy follow-up (found while deploying PR #47, fixed the same day): the live `config\northstar.json` starts with a UTF-8 BOM (PowerShell's default when saving). PowerShell's `ReadAllText` strips it silently, but the gate's `JSON.parse` does not, so `expectedHost()` threw and the gate silently fell back to the old check — the live spoofed-sign-in test returned 401 instead of 403. `expectedHost()` (`desktop\tools\code-gate.js`) now strips the BOM before parsing. Re-verified live after the fix: spoofed `Origin`+`Host` refused (403), configured host accepted (401 = reached the credential check), `GET /__northstar/check` unchanged (401).

Verified: `tests\run.ps1 fast` passes — all PowerShell tests plus the JavaScript tests (page-JS check, the three plugin tests, markdown fuzz), which ran on this PC via OpenCode's own binary (no Node needed). `tests\smoke.ps1` (8 read-only endpoints) and `tests\gateway_freeze_test.ps1` (slow-upload, ordinary-POST, proxy checks) pass against the live gateway. The browser e2e tests still skip (no `playwright-core`); `docs\MOBILE-TESTING.md` is the real-phone alternative. Every touched `.ps1` parse-checks clean. The gate change was verified live with a throwaway instance (above), which also proves the JS parses (Bun ran it).

## Half-done
- Nothing half-done. All 16 audit items are now resolved (13-15 fixed, 16 confirmed stale).

## Changed but NOT tested
- The browser e2e tests (`page_mock_e2e.js`, `code_edit_e2e.js`, etc.) were not run: they need `playwright-core` and launch a browser. The changes here are gateway-side `.ps1` plus one gate JS file (no page JS), so risk is low; mobile layout is covered by the real-phone checklist in `docs\MOBILE-TESTING.md` instead.
- The `live` test layer (image job, cancel, code import/delete, chat resume) was not run: it uses the GPU and should only run when nobody is using Northstar.
- The gated-model download (bug 14) was not tested against a real gated Hugging Face model (needs the user's token); the fix is certain by code reading.

## Next steps
1. Merge PR #49 (the mobile-testing doc); it's docs-only, nothing to deploy.
2. Run the `live` test layer when nobody is using Northstar (image job, cancel, code import/delete, chat resume).
3. Spot-check live when convenient: a `/llm/*` chat POST still works, a model download to a public URL succeeds, and `/gw/notify/test` answers without freezing the page. The gated-model token test (bug 14) needs the user's Hugging Face token.

## Questions and risks for the reviewer
- Bug 4 side effect: non-browser POST clients of `/llm/*` (OpenAI/Anthropic-style endpoints) must now send an `Origin` header; only the three agent routes are exempt. If any script or tool POSTs to the gateway without Origin, it will get 403.
- The `Inside` fix returns the long (non-8.3) form of a path. Callers use it for `Test-Path`/`Move-Item`/file IO, all of which accept long paths, but flag it if anything compares the returned path as text.
- The four new limits are read once at gateway start (`Get-NorthstarLimits`); changing `northstar.json` needs a gateway restart to take effect (same as the other `northstar.json` settings).
- `downloadAllowLan` defaults to false (private/LAN download targets refused). If a user downloads models from a LAN server they must turn it on — the error message says so.
- Gate fix (15): if a user opens the page on a tailnet address **different** from `publicHost` in `northstar.json`, sign-in is now refused (403) — they must set `publicHost` to the address they use. That is the intended trade of comparing against the configured host.
- Gate fix (15) reads `config\northstar.json` per sign-in/check request, so config changes apply without a gate restart; the gateway files (13, 14) still need a gateway restart after deploy.
- Config files can carry a UTF-8 BOM (PowerShell 5.1 writes it by default): anything parsing them with `JSON.parse` must strip it first. `code-gate.js` does; the gateway's `ReadAllText` does it silently.