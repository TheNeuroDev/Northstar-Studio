# One command per test layer (see AGENTS.md "Tests").
#   powershell -ExecutionPolicy Bypass -File tests\run.ps1 fast    # no desktop, no GPU, about 10 minutes. deploy.ps1 runs this.
#   powershell -ExecutionPolicy Bypass -File tests\run.ps1 smoke   # live site, no GPU, under a minute
#   powershell -ExecutionPolicy Bypass -File tests\run.ps1 live    # live site WITH the GPU, 10-20 minutes; only when nobody is using Northstar
# Node tests need playwright-core: cd %TEMP%\northstar-e2e && npm i playwright-core (uses the installed Microsoft Edge).
# With jsdom, typescript and bun beside it, nothing is skipped but 3D Models (CadQuery).
# A test that can't run here exits with 3: it counts as skipped, is listed at the end, and fails the run on GitHub, where
# everything it needs is installed.
# They run on Node, Bun, or on the desktop with OpenCode's binary as Bun (no Node needed there).
param([ValidateSet('fast', 'smoke', 'live')][string]$Layer = 'fast')
$ErrorActionPreference = 'Continue'
$Repo = Split-Path -Parent $PSScriptRoot
$fails = New-Object System.Collections.ArrayList; $skips = New-Object System.Collections.ArrayList
function Done($name, [int]$code, $since) {
    Write-Host ("== {0} {1} ({2}s)" -f $(if ($code -eq 0) { 'ok  ' } elseif ($code -eq 3) { 'SKIP' } else { 'FAIL' }), $name, [int]((Get-Date) - $since).TotalSeconds)
    if ($code -eq 3) { [void]$skips.Add($name) } elseif ($code) { [void]$fails.Add($name) }
}
function Step($name, [scriptblock]$run) { Write-Host "== $name"; $t = Get-Date; & $run; Done $name $LASTEXITCODE $t }
function Skip($name, $why) { Write-Host "== SKIP $name`: $why"; [void]$skips.Add("$name ($why)") }
# Page tests, several at a time (two on GitHub, whose machines draw without a graphics card): each has its own browser and its own fake gateway. $list: 'what it checks|file.js', ...
function Pages([string[]]$list, [int]$at = [Math]::Max(1, [Math]::Min($(if ($env:GITHUB_ACTIONS) { 2 } else { 3 }), [Environment]::ProcessorCount - 1))) {
    $todo = New-Object System.Collections.Queue (, $list); $on = New-Object System.Collections.ArrayList; $dir = Join-Path $env:TEMP "ns-pages-$PID"; New-Item -ItemType Directory -Force $dir | Out-Null
    while ($todo.Count -or $on.Count) {
        while ($todo.Count -and $on.Count -lt $at) {
            $name, $file = ([string]$todo.Dequeue()) -split '\|'; $out = Join-Path $dir $file
            $p = Start-Process $node -ArgumentList "`"$(Join-Path $PSScriptRoot $file)`"" -RedirectStandardOutput "$out.txt" -RedirectStandardError "$out.err.txt" -NoNewWindow -PassThru; $null = $p.Handle
            [void]$on.Add(@{ p = $p; name = "$name ($file)"; out = $out; t = Get-Date })
        }
        foreach ($j in @($on | Where-Object { $_.p.HasExited -or ((Get-Date) - $_.t).TotalMinutes -gt 10 })) {
            $late = -not $j.p.HasExited; if ($late) { cmd /c "taskkill /PID $($j.p.Id) /T /F >nul 2>&1" } else { $j.p.WaitForExit() }
            Write-Host "== $($j.name)"; Get-Content -LiteralPath "$($j.out).txt", "$($j.out).err.txt" -Encoding UTF8 -ErrorAction SilentlyContinue | ForEach-Object { Write-Host $_ }
            if ($late) { Write-Host 'stopped after 10 minutes' }; Done $j.name $(if ($late) { 1 } else { $j.p.ExitCode }) $j.t; $on.Remove($j)
        }
        Start-Sleep -Milliseconds 200
    }
    Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
}
$node = & (Join-Path $PSScriptRoot 'find_node.ps1')   # Node, Bun, or the Bun inside Code's gate program
$hasPw = [bool]($env:NODE_PATH -and (Test-Path (Join-Path $env:NODE_PATH 'playwright-core')))
$hasNode = [bool]$node
if ($node) { Set-Alias node $node -Scope Script }
$ps = { param($f, [string[]]$a) & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot $f) @a }

if ($Layer -eq 'fast') {
    Step 'PowerShell parses' {
        $bad = 0
        foreach ($f in Get-ChildItem (Join-Path $Repo 'desktop'), (Join-Path $Repo 'scripts'), $PSScriptRoot -Recurse -File -Filter *.ps1) {
            $e = $null; [void][System.Management.Automation.Language.Parser]::ParseFile($f.FullName, [ref]$null, [ref]$e)
            # Without a byte-order mark Windows PowerShell reads a script in the PC's own code page: on Chinese or Korean Windows one special character can swallow the quote after it.
            $b = [IO.File]::ReadAllBytes($f.FullName); $n = 1; if ($b.Length -gt 2 -and $b[0] -ne 0xEF) { foreach ($x in $b) { if ($x -eq 10) { $n++ } elseif ($x -gt 127) { $bad++; Write-Host "  $($f.Name) line $n`: only plain letters in a .ps1 (write [char]0x2026, not the character)"; break } } }
            if ($e) { $bad++; $e | ForEach-Object { Write-Host "  $($f.Name) line $($_.Extent.StartLineNumber): $($_.Message)" } }
        }
        $global:LASTEXITCODE = [int]($bad -gt 0)
    }
    Step 'archive delete + Undo + trash prune (gallery_trash_test.ps1)' { & $ps 'gallery_trash_test.ps1' }
    Step 'Code add-ons: address checks + OpenCode config (code_mcp_test.ps1)' { & $ps 'code_mcp_test.ps1' }
    Step 'Code skills: name checks, save/read/delete, built-in listing (code_skills_test.ps1)' { & $ps 'code_skills_test.ps1' }
    Step 'Code house rules + plugins follow their switches (code_rules_test.ps1)' { & $ps 'code_rules_test.ps1' }
    Step 'Code starts only with a wall that held (agent_wall_state_test.ps1)' { & $ps 'agent_wall_state_test.ps1' }
    Step 'The gateway''s log names no project, file or words of yours (gateway_log_test.ps1)' { & $ps 'gateway_log_test.ps1' }
    Step 'Phone pings: settings, quiet hours, what is sent (notify_test.ps1)' { & $ps 'notify_test.ps1' }
    Step 'only our own engines are counted or ended (own_program_test.ps1)' { & $ps 'own_program_test.ps1' }
    Step 'the sign-in is on: nothing answers in the front door''s place, no way back to the gateway alone (login_door_test.ps1)' { & $ps 'login_door_test.ps1' }
    Step 'readiness checks never wait on a closed port (engine_ready_test.ps1)' { & $ps 'engine_ready_test.ps1' }
    Step 'Talk: which voice speaks, Kokoro fallback when your voice is off, busy or fails (talk_voice_test.ps1)' { & $ps 'talk_voice_test.ps1' }
    Step 'vision projectors: recognition, list flag, auto-attach (models_vision_test.ps1)' { & $ps 'models_vision_test.ps1' }
    Step 'model rename re-points Chat and Code, also with no vision file (models_rename_test.ps1)' { & $ps 'models_rename_test.ps1' }
    Step 'electricity price file: one price, old two-price files added up, on/off and what to count (energy_rate_test.ps1)' { & $ps 'energy_rate_test.ps1' }
    Step 'The music engine keeps no song and no words once the song is in Studio (music_leftovers_test.ps1)' { & $ps 'music_leftovers_test.ps1' }
    Step 'the real gateway.ps1 starts, empty and configured (gateway_start_test.ps1)' { & $ps 'gateway_start_test.ps1' }
    Step 'welcome screen settings, first model, switch after download, uninstall route (setup_test.ps1)' { & $ps 'setup_test.ps1' }
    Step 'phone and laptop access: Tailscale status, links, saved tailnet name, who may start a step (remote_test.ps1)' { & $ps 'remote_test.ps1' }
    Step 'Studio model picks: Image, Edit, Upscale and Video on canned search answers, what a pick writes to models.json (picker_test.ps1)' { & $ps 'picker_test.ps1' }
    Step 'A model picked in setup runs on a fresh install: profile, engine start, load (image_start_test.ps1)' { & $ps 'image_start_test.ps1' }
    Step 'A model is switched on however long its download takes (long_download_test.ps1)' { & $ps 'long_download_test.ps1' }
    Step 'Music and Voice picks: their engine''s own models, planner and language, what a pick writes, install route (picker_audio_test.ps1)' { & $ps 'picker_audio_test.ps1' }
    Step 'what the page may count on from any gateway, checked on the real one: files, guards, status, chats, memory, Code files, settings (contract_test.ps1)' { & $ps 'contract_test.ps1' @("$node" | Where-Object { $_ }) }
    Step 'Code: a project is deleted and renamed while Code has it loaded, stays while the agent works, says who holds it (code_delete_test.ps1)' { & $ps 'code_delete_test.ps1' }
    Step 'The measuring kit sees Northstar''s own programs from a window without administrator rights (northstar_processes_test.ps1)' { & $ps 'northstar_processes_test.ps1' }
    Step 'one-step installer: engine picker, skip names, plan mode; uninstaller from a copy (install_test.ps1)' { & $ps 'install_test.ps1' }
    Step 'uninstaller: only what is on the list is deleted, what is yours is moved out, OpenCode''s own settings stay, the window''s words (uninstall_test.ps1)' { & $ps 'uninstall_test.ps1' }
    Step 'the copy to the second computer: no keys, no programs, Code''s chats whole (backup_host_test.ps1)' { & $ps 'backup_host_test.ps1' }
    Step 'what is still being installed: state, waiting, cut off, try again (install_parts_test.ps1)' { & $ps 'install_parts_test.ps1' }
    Step 'a computer that used Magnitude goes on with llama.cpp (from_magnitude_test.ps1)' { & $ps 'from_magnitude_test.ps1' }
    Step 'hand-off: nothing left behind, note and changelog required (handoff_test.ps1)' { & $ps 'handoff_test.ps1' }
    Step 'your data: what the scripts and the front door agree on (data_files_test.ps1)' { & $ps 'data_files_test.ps1' }
    Step 'The logs hold none of your words, also when something goes wrong (logs_private_test.ps1)' { & $ps 'logs_private_test.ps1' }
    Step 'guards + page caching: origin, body limit, links, download targets, hashed files (audit_guards_test.ps1)' { & $ps 'audit_guards_test.ps1' }
    # Voice Control's bridge is standard library only (3.11+ for its test); the Microsoft Store's Python will do if it really runs.
    $vcPy = foreach ($c in @(Get-Command python -All -ErrorAction SilentlyContinue)) { if ((& $c.Source -c 'import tomllib; print(1)' 2>$null) -eq '1') { $c.Source; break } }
    Step 'Voice Control: the key, what it opens, computers checking in, on the real gateway (voice_control_test.ps1)' { & $ps 'voice_control_test.ps1' @("$vcPy" | Where-Object { $_ }) }
    if ($vcPy) { Step 'Voice Control bridge: settings, dry runs, stops on a locked screen (voice_bridge_test.py)' { & $vcPy (Join-Path $PSScriptRoot 'voice_bridge_test.py') } }
    else { Skip 'voice_bridge_test.py' 'no Python 3.11 or newer' }
    if ($vcPy) { Step 'A Clip job leaves no word of the video on the disk, however it ends (clip_private_test.py)' { & $vcPy (Join-Path $PSScriptRoot 'clip_private_test.py') } }
    else { Skip 'clip_private_test.py' 'no Python 3.11 or newer' }
    $cadPy = if ($env:NORTHSTAR_CAD_PY) { $env:NORTHSTAR_CAD_PY } else { Join-Path $(try { (. (Join-Path $Repo 'scripts\northstar-config.ps1')).desktopRoot } catch { 'C:\Northstar\Engine' }) 'cad\.venv\Scripts\python.exe' }
    if (Test-Path -LiteralPath $cadPy) { Step 'Model: CAD build, script check, fix loop, time limit, cancel (cad_test.py)' { & $cadPy (Join-Path $PSScriptRoot 'cad_test.py') } }
    else { Skip 'cad_test.py' 'the 3D Models engine is not installed (tools\setup-cad.ps1), or NORTHSTAR_CAD_PY' }
    # Mesh models: the runner is standard library only, so CadQuery's Python or any Python 3.8+ on PATH runs its test.
    $meshPy = if (Test-Path -LiteralPath $cadPy) { $cadPy } else { (Get-Command python -ErrorAction SilentlyContinue | Where-Object { $_.Source -notlike '*WindowsApps*' } | Select-Object -First 1).Source }
    if ($meshPy) {
        $env:NORTHSTAR_TEST_PY = $meshPy
        Step '3D Models mesh runner: adapter, convert, Z-up, size, failures, cancel (mesh_test.py)' { & $meshPy (Join-Path $PSScriptRoot 'mesh_test.py') }
        Step '3D Models CAD progress line: each step with its try and seconds, writing limit, thinking off (cad_progress_test.py)' { & $meshPy (Join-Path $PSScriptRoot 'cad_progress_test.py') }
        Step '3D Models mesh models in the gateway: config, refusals, GPU freed first, saved, cancel (mesh_gateway_test.ps1)' { & $ps 'mesh_gateway_test.ps1' }
        Step 'Voice server loads the picked Chatterbox model, language, fallbacks (voice_server_pick_test.py)' { & $meshPy (Join-Path $PSScriptRoot 'voice_server_pick_test.py') }
    }
    else { Skip 'mesh_test.py, cad_progress_test.py, mesh_gateway_test.ps1, voice_server_pick_test.py, cad_mesh_e2e.js' 'no Python (install the 3D Models engine or Python 3.8+)' }
    # Private web search's helper: its own venv when installed (page fetches are then tested too), else any Python.
    $searchPy = Join-Path $(try { (. (Join-Path $Repo 'scripts\northstar-config.ps1')).desktopRoot } catch { 'C:\Northstar\Engine' }) 'search\.venv\Scripts\python.exe'
    if (-not (Test-Path -LiteralPath $searchPy)) { $searchPy = $meshPy }
    if ($searchPy) { Step 'Private web search helper: settings, blocked addresses, page text, key, limits (search_helper_test.py)' { & $searchPy (Join-Path $PSScriptRoot 'search_helper_test.py') } }
    else { Skip 'search_helper_test.py' 'no Python' }
    Step 'Private web search settings: off and Tor by default, bad values fall back (search_settings_test.ps1)' { & $ps 'search_settings_test.ps1' }
    Step 'A running job is never stopped by itself: another engine waits, only force takes the GPU (gpu_busy_test.ps1)' { & $ps 'gpu_busy_test.ps1' }
    if ($hasNode) {
        Step 'page JavaScript check' { & node (Join-Path $Repo 'scripts\check-js.js') (Join-Path $Repo 'desktop') }
        Step 'Code loop breaker: refuses re-reads, stops a stuck run (loop_plugin_test.js)' { & node (Join-Path $PSScriptRoot 'loop_plugin_test.js') }
        Step 'Code remember tool saves to shared memory (memory_plugin_test.js)' { & node (Join-Path $PSScriptRoot 'memory_plugin_test.js') }
        Step 'Code notify tool sends a phone ping (notify_plugin_test.js)' { & node (Join-Path $PSScriptRoot 'notify_plugin_test.js') }
        Step 'Code private web_search and web_fetch tools (search_plugin_test.js)' { & node (Join-Path $PSScriptRoot 'search_plugin_test.js') }
        Step 'Code shows the model its own tools and the add-ons'' ones, a too big add-on is searched instead (tools_plugin_test.js)' { & node (Join-Path $PSScriptRoot 'tools_plugin_test.js') }
        Step 'Private web search page: settings, globe button, preview, results (search_page_test.js)' { & node (Join-Path $PSScriptRoot 'search_page_test.js') }
        Step 'Code studio_job tool files a Studio job (studio_plugin_test.js)' { & node (Join-Path $PSScriptRoot 'studio_plugin_test.js') }
        Step 'Code at this PC without Tailscale: gate sign-in, cookie, other local pages refused, tailnet unchanged (code_gate_local_test.js)' { & node (Join-Path $PSScriptRoot 'code_gate_local_test.js') }
        Step 'What the page tells the log of an error: its kind, never its words (error_kind_test.js)' { & node (Join-Path $PSScriptRoot 'error_kind_test.js') }
        Step 'markdown renderer fuzz (md_fuzz.js)' { & node (Join-Path $PSScriptRoot 'md_fuzz.js') }
        Step 'Model picks: setup''s three picks, speed words, never a helper file (fit_picks_test.js)' { & node (Join-Path $PSScriptRoot 'fit_picks_test.js') }
        Step 'Model suggestions: an honest label, the size, censored or not, downloads with Pause and Go on (model_picks_test.js)' { & node (Join-Path $PSScriptRoot 'model_picks_test.js') }
        Step 'The Settings page''s list of models: which files are one model, what it is for, what goes with it (manage_group_test.js)' { & node (Join-Path $PSScriptRoot 'manage_group_test.js') }
        Step 'A bug report holds no folder, file, project or name of yours (clean_test.js)' { & node (Join-Path $PSScriptRoot 'clean_test.js') }
        Step 'Settings calls things by their names, on the page and in the program (manage_words_test.js)' { & node (Join-Path $PSScriptRoot 'manage_words_test.js') }
        Step 'The recovery code lands in nothing that this device keeps (manage_safe_test.js)' { & node (Join-Path $PSScriptRoot 'manage_safe_test.js') }
        Step 'Model ranking: newer and faster beats bigger, reasons, Studio by speed and detail (rank_test.js)' { & node (Join-Path $PSScriptRoot 'rank_test.js') }
        Step 'The sign-in page, and what every page does while the sign-in is on (login_page_test.js)' { & node (Join-Path $PSScriptRoot 'login_page_test.js') }
        Step 'QR codes match a reference encoder (qr_test.js)' { & node (Join-Path $PSScriptRoot 'qr_test.js') }
        Step 'Talk: hold to talk, spoken sentence by sentence, interrupt, errors, mic off on close (talk_logic_test.js)' { & node (Join-Path $PSScriptRoot 'talk_logic_test.js') }
        Step 'Chat attachments: what goes to which model, text from files and PDFs (chat_attach_test.js)' { & node (Join-Path $PSScriptRoot 'chat_attach_test.js') }
        Step 'Chat microphone types what you say (dictate_logic_test.js)' { & node (Join-Path $PSScriptRoot 'dictate_logic_test.js') }
        Step 'Notifications on this device: shown, counted also later, a press opens the right section (push_worker_test.js)' { & node (Join-Path $PSScriptRoot 'push_worker_test.js') }
        Step 'Phone tab bar stays put while iOS rubber-bands the page (tabbar_pin_test.js)' { & node (Join-Path $PSScriptRoot 'tabbar_pin_test.js') }
        $pages = @(
            'page with a fake gateway, desktop + phone|page_mock_e2e.js',
            'phones: the page''s bars and gaps stay small, three iPhone sizes|phone_space_e2e.js',
            'opening the page on a slow connection: your color and a loading star, never an empty page, desktop + phone|page_start_e2e.js',
            'a streaming answer redraws a few times a second, desktop + phone|chat_stream_e2e.js',
            'Studio GPU notice fits the media window, desktop + phone|gpu_notice_fit_e2e.js',
            'the engine room''s waiting list: sends at once, nothing is dropped or made twice, Run now, desktop + phone|queue_e2e.js',
            'small repairs: high contrast, sheets stay open, dead buttons, pings, arrow keys, no connection, GPU notice, desktop + phone|page_repairs_e2e.js',
            'the new frame: switch, sections, Back, news and fifty cut lines, Activity, messages, keyboard, sizes, 70% for the chat|frame_e2e.js',
            'setup in the new look: every screen in both network modes, stopped and gone on, refusals, another device, desktop + phone|setup_new_e2e.js',
            'the new Settings: what takes the room on your disks, is Northstar all right, which engines are here|manage_here_e2e.js',
            'Settings in the new frame: features, models, downloads, Add a model, desktop + half a window + phone|manage_models_e2e.js',
            'Settings > Updates: only after a press, two labels, one by one and all, a broken one that came back, the quiet dot, desktop + phone|manage_updates_e2e.js',
            'Settings: power and cost in any currency, remote access step by step to the phone, desktop + phone|manage_power_e2e.js',
            'Settings, Backup: the recovery code saved and typed back, a backup, what is in it, Auto Backup, restoring, the code nowhere afterwards, desktop + phone|manage_safe_e2e.js',
            'Settings > App lock: on and off, passkeys, devices, locking by itself, files, desktop + phone|manage_login_e2e.js',
            'Settings: Logs: what went wrong in plain words, its folder, a text for a bug report without a name of yours, desktop + phone|manage_logs_e2e.js',
            'Settings: Phone notifications: signing up, a test, notification types, the delivery test and its result, desktop + phone|manage_pings_e2e.js',
            'Settings, Transfer to another PC: export with its choices and password, import with the look, a stop and the way on, desktop + phone|manage_move_e2e.js',
            'Settings: Uninstall Northstar says what goes and what stays, needs a second press, follows its window, desktop + phone|manage_uninstall_e2e.js',
            'A new job waits for the running one, with Run now instead, desktop + phone|gpu_wait_e2e.js',
            'Studio opens on its start page, desktop + phone|studio_landing_e2e.js',
            'Studio with no model, one or several, per mode, Edit switch|model_states_e2e.js',
            'Video tab follows its model: fps, frames, Quality, starting image, desktop + phone|video_tab_e2e.js',
            'Add voice read-aloud script: swap, edit, hide, on screen while recording, desktop + phone|voice_script_e2e.js',
            'Studio top bar: mode tabs never run into the pills, phone to wide desktop|topbar_fit_e2e.js',
            'Studio welcome: every mode names its model and its line fits the canvas|studio_hero_e2e.js',
            'Studio: every tab says whether its own model is loaded, example prompts and Random show whole|studio_status_e2e.js',
            'Gallery viewer: page behind stays still, whole picture with details under it|viewer_scroll_e2e.js',
            'Studio card titles and labels stay on one line in a narrow composer|studio_titles_e2e.js',
            'Layouts: phone, tablet (half-screen window), desktop, and the Size setting|tablet_layout_e2e.js',
            'Code Preview > Edit: change a text file in place, refuses stale saves, desktop + phone|code_edit_e2e.js',
            'Code settings: the window stays put, Private web search says when Code isn''t private yet, opened from the start page without a project, desktop + phone|code_settings_e2e.js',
            'Models & files sheet: grouping, In use tags, use, rename, delete, download, upload, llmfit picks, Uninstall Northstar, desktop + phone|models_e2e.js',
            'Model suggestions on a 6 GB laptop: something for every kind, sizes, labels, a download that goes on, desktop + phone|model_picks_e2e.js',
            'Welcome screen: first start, checks, model, settings, skip, run again, desktop + phone|setup_e2e.js',
            'Power & cost sheet: one price, work only or all the time, off switch, desktop + phone|cost_e2e.js',
            'Studio progress pill stays on screen, desktop + phones|hud_fit_e2e.js',
            'Code loading screen + gate compression, desktop + phone|code_loading_e2e.js',
            'Code opens at http://127.0.0.1 without Tailscale, real ports and cookies; other local pages refused|code_local_e2e.js',
            'Code start page shows its welcome, desktop + phones|code_welcome_e2e.js',
            'Code > Voice Control: chips, key, setup, pop-up on phones and tablets|voice_control_e2e.js',
            'Chat typing stays fast in long chats, message box + Latest on phones|chat_typing_e2e.js',
            'Studio Model tab: make, 3D view, dimensions, Rebuild, gallery viewer, desktop + phone|cad_e2e.js',
            'Studio 3D Models viewer: views, measure, section cut, open STL/OBJ/3MF/GLB/STEP, desktop + phone|cad_viewer_e2e.js',
            'Chat and Code open before their model, Code''s chooser switches models, desktop + phone|load_bar_e2e.js',
            'Chat model switcher: list, mid-chat switch, desktop + phone|chat_model_pick_e2e.js',
            'Every error screen on a phone: says what is wrong, no script errors|error_shots.js'
        )
        if ($meshPy) { $pages += 'Studio 3D Models with a mesh model: picker, picture, size, GPU busy, result, Make again, Make 3D, desktop + phone|cad_mesh_e2e.js' }
        # These two measure time, so nothing else runs beside them.
        if ($hasPw) {
            Pages $pages; Pages @('the new Settings as one page: opens within 300 ms, rests, Back, news never moves what you press, keyboard only, less motion, every size|manage_page_e2e.js')
            Step 'The measuring kit measures what it says (measure_test.js)' { & node (Join-Path $PSScriptRoot 'measure_test.js') }
        } else { Skip "$($pages.Count + 2) page tests" 'playwright-core not found, see the top of this file' }
    } else { Skip 'every Node and page test' 'no Node, Bun or OpenCode program' }
}
if ($Layer -eq 'smoke') {
    Step 'smoke (read-only endpoints)' { & $ps 'smoke.ps1' }
    $cfg = . (Join-Path $Repo 'scripts\northstar-config.ps1')
    if ($cfg.desktopLocal) { Step 'gateway freeze test (on this PC, the host)' { & $ps 'gateway_freeze_test.ps1' } }
    if ($cfg.desktopLocal) {
        $spy = Join-Path $cfg.desktopRoot 'audio\speech\.venv\Scripts\python.exe'
        if (Test-Path $spy) { Step "Talk's speech server with the real models: Kokoro speaks, Parakeet hears it, CPU only (speech_server_test.py)" { & $spy (Join-Path $PSScriptRoot 'speech_server_test.py') $cfg.desktopRoot } }
    }
    else { Step 'gateway freeze test (on the host, over ssh)' {
        $h = $cfg.desktopSsh
        & C:\Windows\System32\OpenSSH\scp.exe -q -o BatchMode=yes (Join-Path $PSScriptRoot 'gateway_freeze_test.ps1') "${h}:$($cfg.desktopRoot -replace '\\', '/')/archive/gateway_freeze_test.ps1"
        & C:\Windows\System32\OpenSSH\ssh.exe -o BatchMode=yes $h "powershell -NoProfile -ExecutionPolicy Bypass -File $($cfg.desktopRoot)\archive\gateway_freeze_test.ps1"
    } }
}
if ($Layer -eq 'live') {
    Step 'image job through the proxy (image_job_api_test.ps1)' { & $ps 'image_job_api_test.ps1' }
    Step 'cancel voice + music (task_cancel_test.ps1)' { & $ps 'task_cancel_test.ps1' }
    Step 'Talk fits and how fast it is: VRAM, speech, speech-to-text, Chat beside the voice (talk_measure.ps1)' { & $ps 'talk_measure.ps1' }
    Step 'Code import + delete for good (code_import_delete_test.ps1)' { & $ps 'code_import_delete_test.ps1' }
    if ($hasPw) {
        if (-not $env:NORTHSTAR_URL) { $env:NORTHSTAR_URL = (. (Join-Path $Repo 'scripts\northstar-config.ps1')).publicUrl.TrimEnd('/') + '/' }
        Step 'chat answers survive a dropped connection (chat_resume_e2e.js)' { & node (Join-Path $PSScriptRoot 'chat_resume_e2e.js') }
    }
    Write-Host '== Not run by this script (run by hand when that area changes): e2e.js (all Studio modes through the UI),'
    Write-Host '   chat_e2e.js, clip_*_e2e.js, clip_cancel_test.ps1, code_*_e2e.js, switch_test.ps1'
}
if ($skips.Count) { Write-Host "SKIPPED, so not checked: $($skips -join '; ')" }
if ($skips.Count -and $env:GITHUB_ACTIONS) { [void]$fails.Add('tests were skipped, and on GitHub none may be') }
if ($fails.Count) { Write-Host "FAILED: $($fails -join '; ')"; exit 1 }
Write-Host "all $Layer tests ok$(if ($skips.Count) { ", $($skips.Count) skipped" })"
