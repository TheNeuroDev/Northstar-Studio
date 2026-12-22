# Hand-off

The last AI session that changed this repo rewrites this file before it stops, finished or not (rules: `AGENTS.md`, "Rules for changing this repo"). The next session, AI or person, reads it first. Keep it short: plain sentences, file names, no personal values.

Reviewer: the work is on the branch below, stacked on `ui-batch-dec21` (PR #50, still open). `git log --oneline ui-batch-dec21..vision-fix` lists it.

## Last session
- Date: 2026-12-22
- Model: northstar-code (local LLM), Northstar Code agent user
- Started from (newest CHANGELOG line at the start): "Code > Settings has a **Skills** block"
- Branch: `vision-fix` (this batch). Not pushed yet — waiting on the user's OK.

## Done and tested
Fix for the vision-projector bug: the projector showed as "unused" in Models & files, and sending an image in Code failed with "Image input is not supported". Root cause: a projector was only recognised by the name `*mmproj*`, so a differently-named projector (e.g. one ending "(Vision)") was never attached, and the Code model never told OpenCode it was text-only. `tests\run.ps1 fast` passes (incl. the new `models_vision_test.ps1`, 15 checks); every touched `.ps1` parse-checks clean; page-JS check ok.
- **One vision check**: new `Test-VisionFile` in `desktop\gw\models.ps1` — a file is a projector if its name is `*mmproj*` **or** its GGUF header architecture is `clip`. Used by `Model-List` (the vision flag), the `/gw/models/use` handler, and both Code model routes in `desktop\gw\routes.ps1` (projectors excluded from the model lists).
- **Auto-attach**: `Set-LlmModel` (`desktop\gw\models.ps1`) now scans every `*.gguf` beside the chosen model, skips the model file itself and any non-vision file, and attaches the vision file sharing the longest name prefix (>= 16 characters). Before, only `*mmproj*`-named files were considered, so a "(Vision)"-named projector was never attached.
- **Image-input feedback**: `Sync-OpenCodeConfig` (`desktop\mode.ps1`) writes `capabilities.input` on the `northstar-code` model entry: `['text']` when the Code model has no `mmproj`, `['text','image']` when it does. OpenCode gates image input on this, so a text-only model now answers "this model does not support image input" instead of passing the image to llama-server, which failed cryptically.
- **"can see images" badge**: `desktop\web\models.js` + `models.css` — a model group that has both a vision file and a non-vision file gets a violet badge.
- **Tests**: `tests\models_vision_test.ps1` (new; registered in `tests\run.ps1` fast layer) covers recognition by name/arch, rejecting non-projectors, the `Model-List` flag, and `Set-LlmModel` auto-attach + no cross-attach. `tests\models_e2e.js` gains the badge assertions.

## Half-done
- Nothing half-done in code. The batch is complete.

## Changed but NOT tested
- The `capabilities.input` change in `desktop\mode.ps1` has no automated test: `mode.ps1` takes a mandatory CLI parameter and dispatches on dot-source, so `Sync-OpenCodeConfig` can't be unit-tested. It parse-checks and was source-reviewed; it needs the live check below.
- Browser e2e (`models_e2e.js`) was not run: it needs `playwright-core` and a browser (the user's standing choice: no headless-browser e2e on this PC). The badge logic is covered by the fast JS name-check.
- The `live` GPU layer was not run: it uses the GPU and should only run when nobody is using Northstar.
- End-to-end vision (does attaching the projector actually let a model see images?) was not verified on this PC — see Next steps.

## Next steps
1. Push the branch and open the PR (waiting on the user's OK; show `git status` + changed files first — the repo is public). This branch is stacked on `ui-batch-dec21` (PR #50, open): either wait for #50 to merge and rebase onto `main`, or open it as a stacked PR against #50's branch. Ask the user which.
2. After merge + deploy: restart the gateway (the `models.ps1`/`routes.ps1`/`mode.ps1` changes need it; page-only files do not). Then regenerate `opencode.json` (`mode.ps1 ocsync`, or Restart workspace in Code > Settings) so `capabilities.input` takes effect.
3. Live check: in Models & files, set Code to a model that has a vision projector (Use attaches it), Restart workspace, then send an image in Code — it should work. With a model that has no projector, Code should say "this model does not support image input" instead of erroring.
4. Run the `live` test layer when nobody is using Northstar.

## Questions and risks for the reviewer
- The auto-attach heuristic (longest shared name prefix, >= 16 characters) could attach a projector from a differently-named model if the names share a long prefix. It never attaches the model file itself and never cross-attaches on a short prefix. `mmproj` can always be set by hand in the config.
- Whether one projector works with several different models of the same GGUF architecture is not guaranteed (same architecture + size usually means the same embedding space, but nothing asserts it). The naming heuristic will not cross-attach a projector to a model that does not share a 16-character prefix.
- `capabilities.input: ['text']` makes OpenCode refuse images for that model (intended: clear feedback instead of a cryptic llama-server error). A user who loads a projector must have `mmproj` set in the config for images to pass; `Set-LlmModel` sets it automatically when it finds one.