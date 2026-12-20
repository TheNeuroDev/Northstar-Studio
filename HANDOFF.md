# Hand-off

The last AI session that changed this repo rewrites this file before it stops, finished or not (rules: `AGENTS.md`, "Rules for changing this repo"). The next session, AI or person, reads it first. Keep it short: plain sentences, file names, no personal values.

Reviewer: the work is on the branches below, starting at the `baseline` tag. `git log --oneline baseline..BRANCH` lists it and `git format-patch baseline..BRANCH` exports it for the real repo.

## Last session
- Date: 2026-12-20
- Model: Qwen4 35B (northstar-code), Northstar Code agent user
- Started from (newest CHANGELOG line at the start): "Fix: renaming Code's model in Manage left the old name in the Code window"
- Branches: `audit-fixes-1-12` (merged, PR #44), `pii-hardware-comments` (merged, PR #45), `fix-body-read-copytoasync` (PR #46, the fix below). Deployed to `C:\AI` and the gateway restarted 2026-12-20 (backup: `C:\AI\archive\deploy-20261220-070852`).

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

Verified: `tests\run.ps1 fast` passes (all PowerShell tests; the Node e2e tests are skipped — see below). Every touched `.ps1` parse-checks clean.

## Half-done
- Nothing half-done. Bugs 13-16 are deferred by decision (14 needs a live verification test first).

## Changed but NOT tested
- The Node e2e tests (`page_mock_e2e.js`, `code_edit_e2e.js`, etc.) were skipped: the agent user can't reach a Node/Bun binary here. My changes are all gateway-side `.ps1` (no page JS), so risk is low, but the page-against-fake-gateway checks did not run.
- `tests\smoke.ps1` and the live tests were not run (they need a running gateway and, for some, the GPU).
- `scripts\check-before-push.ps1` now runs (git is installed) and passes on the fix branch.
- The gateway now runs the new code (deployed 2026-12-20, restarted): page, `/gw/status`, a POST with Origin (200) and without (403) verified live. The CopyToAsync bug above was found by exactly this live test — the remaining fixes are still only parse + unit tested.

## Next steps
1. Merge PR #46 (the CopyToAsync fix); the live gateway already runs it, so nothing else needs deploying.
2. Run `tests\run.ps1 fast` on a machine with Node (runs the skipped e2e tests) and `tests\smoke.ps1` against a running gateway.
3. Spot-check live: a `/llm/*` chat POST still works (the `$LlmScript` limit is now passed as an argument), a model download to a public URL succeeds, and `/gw/notify/test` answers without freezing the page.

## Questions and risks for the reviewer
- Bug 4 side effect: non-browser POST clients of `/llm/*` (OpenAI/Anthropic-style endpoints) must now send an `Origin` header; only the three agent routes are exempt. If any script or tool POSTs to the gateway without Origin, it will get 403.
- The `Inside` fix returns the long (non-8.3) form of a path. Callers use it for `Test-Path`/`Move-Item`/file IO, all of which accept long paths, but flag it if anything compares the returned path as text.
- The four new limits are read once at gateway start (`Get-NorthstarLimits`); changing `northstar.json` needs a gateway restart to take effect (same as the other `northstar.json` settings).
- `downloadAllowLan` defaults to false (private/LAN download targets refused). If a user downloads models from a LAN server they must turn it on — the error message says so.