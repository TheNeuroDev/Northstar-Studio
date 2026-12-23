# Hand-off

The last AI session that changed this repo rewrites this file before it stops, finished or not (rules: `AGENTS.md`, "Rules for changing this repo"). The next session, AI or person, reads it first. Keep it short: plain sentences, file names, no personal values.

## Last session
- Date: 2026-12-22
- Branch: `code-agent-loop-breaker`, from `main`. Draft PR, not deployed.

## Done and tested
Fix for the Code agent looping on jobs bigger than its context (it read every file, the chat was compacted, it read them again, and never edited).
- **Loop breaker**: `desktop\tools\northstar-loop.js`, installed by `Sync-OcPlugins` in `desktop\mode.ps1`. Test: `tests\loop_plugin_test.js`.
- **Split big jobs** and new reading rules: `Sync-AgentRules` in `desktop\mode.ps1`. Test: `tests\code_rules_test.ps1`.
- **Settings**: `bigjobs`, `loopguard`, `loop_reads`, `loop_compactions` in `llm-config.ps1`, `gw\code.ps1`, Code > Settings on the page.
- **Pings**: `gw\notify.ps1` no longer says "finished" while a chat waits for its subagent. Test: `tests\notify_test.ps1`.

## Changed but NOT tested
- The plugin inside a running OpenCode. The system config's policy lets only installed plugins run, so it can load only after a deploy. The hook names and event fields were read from the installed OpenCode 2.5.1.
- Whether a local model follows the new "Jobs with several parts" rule.
- `tests\page_mock_e2e.js` has new checks but needs `playwright-core`. The new settings were tried by hand on the page with fake data (save, bad number, off, phone width).

## Next steps
1. Review, merge, deploy, then Restart workspace in Code > Settings.
2. Live check: give Code a job with several parts. Expect `NORTHSTAR-PLAN.md`, one subagent at a time, and an edit in every part.
3. Not started: the model picker batch (chat model switcher, vision file for Chat, all models in OpenCode's picker, Chat and Code tabs before the model loads). It is a good job for that live check.

## Questions and risks for the reviewer
- A Studio job filed by a main chat that is waiting for its subagent would unload the model under the subagent. The rules say to end the turn after starting a subagent, so this should be rare.
- Research that re-reads the same files for a long time without writing anything can trip the loop breaker. Limits and switch are in Code > Settings.
