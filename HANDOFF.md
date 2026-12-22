# Hand-off

The last AI session that changed this repo rewrites this file before it stops, finished or not (rules: `AGENTS.md`, "Rules for changing this repo"). The next session, AI or person, reads it first. Keep it short: plain sentences, file names, no personal values.

Reviewer: the work is on the branch below, starting at `origin/main`. `git log --oneline main..BRANCH` lists it.

## Last session
- Date: 2026-12-21
- Model: Qwen4 35B (northstar-code), Northstar Code agent user
- Started from (newest CHANGELOG line at the start): "Docs: added `docs/MOBILE-TESTING.md`"
- Branch: `ui-batch-dec21` (this batch). Not pushed yet — waiting on the user's OK.

## Done and tested
A batch of user-reported UI/UX items. All page + gateway changes; `tests\run.ps1 fast` passes (incl. the new `code_skills_test.ps1`); every touched `.ps1` parse-checks clean; page-JS check ok (18 files).
- **Skills in Code > Settings** (the one new feature): a Skills block lists every skill (built-ins read-only, the user's own editable) with an inline editor. Backend helpers `Test-SkillName`/`Get-SkillDesc`/`Get-Skills`/`Set-Skill`/`Remove-Skill`/`Get-SkillText` in `desktop\llm-config.ps1` (next to `$AgentSkillsDir`); `skills` added to `Code-SettingsOut`, `skill_save`/`skill_delete` POST fields and `GET /gw/code/skill?name=` in `desktop\gw\code.ps1`; page in `desktop\web\code.js` (`renderAgent` skills loop + `openSkillEdit`) and `index.html`/`select.css`. `tests\code_skills_test.ps1` covers name checks, save/read/delete, built-in listing and overrides (25 checks). `docs\CODE.md` line on skills updated; `gateway.ps1` + `code.ps1` header comments updated.
- **One smart Download button** (viewer, Gallery, clip list): `dlSmart`/`deviceSharesFiles` in `desktop\web\archive.js` — phones fetch with progress then open the share sheet ("tap again" fallback on `NotAllowedError`); desktop keeps the plain `<a download>` so large files never load into memory. Share buttons removed from viewer + clip list; `shareItem`/`IC.share` deleted; dead `.clip-share` CSS removed. `tests\clip_link_e2e.js` updated.
- **Gallery grid order**: row-major (left-to-right per row) instead of column-major — `desktop\web\base.css`.
- **Creativity slider**: fill up to the handle (`--p`) + a note of the default — `desktop\web\chat.js`, `index.html`.
- **"Archive" → "Gallery"** in every user-visible label (rail, tabs, buttons); internal ids (`#archive`, `.archive`, `IC.archive`, `railArch`) unchanged — page + `tests\models_e2e.js`.
- **Model-rename prefill**: the rename box prefills the clean base name; a split GGUF's `-00001-of-00002` suffix is kept and explained (llama.cpp needs it) — `desktop\web\models.js`.

## Reported, no code change (with reasons)
- **Studio hero descriptions** (item 6): already exist for all six modes (`HERO` in `desktop\web\core.js`). Nothing to do.
- **Plugins editable in Code settings** (item 8, second half): all four Northstar plugins are already switched by existing user settings (explain/studio in Code settings, memory in Chat > Memory, notify elsewhere), and the policy denies non-Northstar plugins, so there is nothing new to expose. Told the user this instead of building redundant UI.
- **Chat/composer dead space** (item 1) and **oversized text box blocking chat+send** (item 11): the UI described ("What can I help with?" composer with "128k ctx / Think / Voice mode / Memory / New chat / Settings" buttons) is in neither the repo nor `origin/main`; the current composer is capped (`#chatInput` `max-height: 260px` desktop / `140px` phone, scrolls inside). Likely a stale cached page — suggested a hard refresh; if it persists, need a description of what is actually seen (the user cannot attach screenshots here).
- **OpenCode "open in new tab" cuts off the message box** (item 7): the new tab is OpenCode's own web app; Northstar's only interference there is the gate hiding OpenCode's titlebar (`header[data-slot="titlebar-v2"]` in `desktop\tools\code-gate.js`), which gives more room, not less. No Northstar-side cause found; needs reproduction details (device/browser) or an upstream OpenCode report.
- **OpenCode must accept all image types** (side note): Northstar's own chat already accepts every browser-decodable image (`accept="image/*"` + a `type.startsWith('image/')` filter, converted to JPEG client-side). OpenCode's own attachment UI is OpenCode-internal. Nothing for Northstar to change.

## Half-done
- Nothing half-done in code. The batch is complete except the reported items above, which need the user's input (reproduction details) before any fix.

## Changed but NOT tested
- The browser e2e tests (`page_mock_e2e.js`, `code_edit_e2e.js`, etc.) were not run: they need `playwright-core` and launch a browser (the user's standing choice: no headless-browser e2e on this PC). The page changes here are covered by the fast JS name-check and the deterministic PowerShell tests; mobile layout is the real-phone checklist in `docs\MOBILE-TESTING.md`.
- The `live` test layer (image job, cancel, code import/delete, chat resume) was not run: it uses the GPU and should only run when nobody is using Northstar.
- The Skills block was verified by its unit test and the page-JS check, but not clicked through in a real browser (no browser e2e here). Quick manual test: Code > Settings > Skills > New, type a name + text, Save, then Restart workspace and ask the agent to use it.

## Next steps
1. Push the branch and open the PR (waiting on the user's OK; show `git status` + changed files first — the repo is public).
2. After merge + deploy: restart the gateway (the `code.ps1`/`llm-config.ps1` changes need it; page-only files do not).
3. Run the `live` test layer when nobody is using Northstar.
4. If the user can describe the dead-space / oversized-box / new-tab-cutoff symptoms (device + browser), revisit items 1, 7, 11.

## Questions and risks for the reviewer
- The Skills block writes `config\skills\<name>\SKILL.md` directly (like the MCP key files). Name is validated as a safe folder name (`^[A-Za-z0-9][A-Za-z0-9_-]{0,59}$`), never a path, so no traversal. A skill with a built-in's name overrides the built-in (intended).
- `skill_save` writes the file before `Save-CodeSettings`; if the settings save fails the skill file stays on disk (same pattern as the MCP key). Harmless: the skill is independent of the settings JSON.
- The smart Download uses `navigator.share`/`fetch`; on desktop it is the plain anchor (no memory change). Browsers only allow `navigator.share` right after a user tap, hence the "tap again" second step on phones.
- Bug-4 side effect still stands: non-browser POST clients of state-changing routes must send an `Origin` header (exempt: `/gw/memory/add`, `/gw/notify/send`, `/gw/agent/job`). The new `skill_save`/`skill_delete` go through `POST /gw/code/settings`, so they inherit that check.
- Config files can carry a UTF-8 BOM: anything parsing them with `JSON.parse` must strip it first.