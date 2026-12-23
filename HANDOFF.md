# Hand-off

The last AI session that changed this repo rewrites this file before it stops, finished or not (rules: `AGENTS.md`, "Rules for changing this repo"). The next session, AI or person, reads it first. Keep it short: plain sentences, file names, no personal values.

## Last session
- Date: 2026-12-23
- Branch: `code-fresh-summaries`, from `main`. Draft PR, not deployed.

## Done and tested
Code summarizes a full chat when it is full, not ahead of time, so the summary keeps up with the latest work.
- **Setting** `freshsummary` (on by default): `llm-config.ps1`, `gw\code.ps1`, Code > Settings on the page. `Sync-OpenCodeConfig` in `desktop\mode.ps1` writes it as `compaction.background` in `opencode.json`.
- Tests: `tests\code_rules_test.ps1`, `tests\page_mock_e2e.js`.

## Changed but NOT tested
- A real compaction with the setting on. OpenCode 2.5.1's own code reads the setting, but no chat has been compacted with it yet.

## Next steps
1. Review, merge, deploy, then Restart workspace in Code > Settings.
2. Live check: in the first chat that is compacted, the summary, or the newest messages OpenCode keeps next to it, must show the edits made right before it, and none of them as still to do. If not, take the setting out again.

## Still open from the sessions before
- Audit re-check (PR 56, merged): re-run `tests\audit_guards_test.ps1 -Net` on the host PC. After the deploy, check that a chat, a Code save and a Studio job still work from a phone (the Origin rule is stricter).
- Loop breaker: the live check with a job in several parts. Model picker batch: the chat switcher is in its own draft PR, the other parts are not started.

## Questions and risks for the reviewer
- Each compaction now pauses the chat while the summary is written (about a minute on the PC this was measured on).
- This removes only the re-reading caused by an out-of-date summary, about a quarter of it in the recorded stuck run. Code read before a compaction is still lost; smaller jobs are the way around that.
- `studio_landing_e2e.js` "desktop: Close goes back to the start page" was seen failing in Chromium on `main`; it passes in Edge on Windows.
- A model download host name is looked up once for the check and again for the download, so a hostile DNS server could answer differently the second time.
- A project folder that is itself a link is still opened (some people link projects in on purpose); links inside a project are refused.
