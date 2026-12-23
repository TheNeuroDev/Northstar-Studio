# Hand-off

The last AI session that changed this repo rewrites this file before it stops, finished or not (rules: `AGENTS.md`, "Rules for changing this repo"). The next session, AI or person, reads it first. Keep it short: plain sentences, file names, no personal values.

## Last session
- Date: 2026-12-23
- Branch: `audit-verify-optimize`, from `main`. Draft PR, not deployed.

## Done and tested
- Page tests in Chromium: streaming redraws (`tests\chat_stream_e2e.js`: 101 before, 15 now, for 100 tokens), and the existing page tests that run without a desktop.
- Page caching (`Send-Page`, `Send-Asset` in `desktop\gw\http.ps1`) answered correctly in PowerShell 7.

## Windows PowerShell 5.1
- `tests\audit_guards_test.ps1` and the fast layer ran on Windows PowerShell 5.1: two test-only failures, both tests corrected since (see the PR for the re-run). The zip's file-link case needs admin or Developer Mode and was not run.
- `Engine-Running` in `desktop\gw\engines.ps1`: voice and music by port, the process query only while one is loading.

## Next steps
1. Re-run `tests\notify_test.ps1` and `tests\audit_guards_test.ps1 -Net` on the host PC.
2. Review, merge, deploy. Then check that a chat, a Code save and a Studio job still work from a phone (the Origin rule is stricter).
3. Still open from the session before: the live check of the loop breaker with a job in several parts, and the model picker batch.

## Questions and risks for the reviewer
- `studio_landing_e2e.js` "desktop: Close goes back to the start page" fails in Chromium on `main` too.
- A model download host name is looked up once for the check and again for the download, so a hostile DNS server could answer differently the second time.
- A project folder that is itself a link is still opened (some people link projects in on purpose); links inside a project are refused.
