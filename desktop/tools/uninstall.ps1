# Removes Northstar from this PC. Run in an administrator PowerShell:
#   powershell -ExecutionPolicy Bypass -File C:\Northstar\Engine\tools\uninstall.ps1        shows what it would remove, then asks
#   ... -Yes                                                                   removes Northstar without asking, KEEPS your files
#   ... -Yes -DeleteModels                                                     also deletes the models you downloaded
#   ... -Yes -DeleteMyFiles                                                    also deletes your files (see below), permanently
#   ... -Plan                                                                  only shows the plan, changes nothing
# Run without -Yes from a script (no console to ask in) it only shows the plan.
# Removes: Northstar's scheduled tasks ("Northstar ..."), its processes, its tailscale serve entries (only those that
# point at Northstar's ports), its firewall rules, the NorthstarAgent user with its profile, rights and every folder
# permission it was given, what Northstar wrote into OpenCode's settings (%ProgramData%\opencode and the user's own; what
# somebody else put there stays), what Northstar put in the engine folder (programs, settings, secrets, logs) and an older
# setup's C:\AI link, the install files in %LOCALAPPDATA%\Northstar\Setup (get.ps1 puts them there), the profile of Northstar's own window in ...\Northstar\Window, the test kit in %TEMP%
# and the launcher's Desktop/Start menu shortcuts.
# "Your files" = what Studio made, Chats, the store in Data, Code projects, and from the engine folder the voices you
# cloned, your own Code skills and agent profile, Code's chat history and the models. -DeleteMyFiles deletes only what Northstar knows to be
# its own: in Studio the files that the gallery's lists name, in Chats and Data the files that Northstar writes there, and what is in the
# engine folder. Everything else in those folders stays and is named at the end, and so do the Code projects: Northstar keeps no list of which
# it made. A folder goes only when it is empty. Without -DeleteMyFiles all of that
# stays, with normal Windows permissions again; what lies in the engine folder is moved out of it first, to folders that end
# in -kept beside Studio. Not touched: programs Northstar didn't install (Tailscale, NVIDIA driver, Python, Bun), anything in
# or beside the engine folder that isn't on Northstar's own list ($Ours), and the repo itself.
# Every delete goes through Remove-Ours: only what is on the list ($Allowed), never what is held ($Hold), and of a link only
# the link. An empty folder goes with Remove-Empty, which can't delete anything that is in one.
# Safe to run again if it stopped half way: at its first step it writes down in the registry where Northstar is, for the next run, and
# takes that note away last (Save-Note). It works without the engine folder too. Log: %TEMP%\northstar-uninstall-*.log
# -Root <engine folder>: where Northstar is, for a copy of this script run from outside it (the page's Uninstall button
# runs one from %TEMP%, so this script is not inside the folder it deletes). Default: this script's.
# -State <file>: how it goes, one JSON object a line, for the window that shows it (tools\uninstall-window.ps1) and the page:
#   { plan: [{key, text}] }   { step: key, is: "now"|"done"|"part" }   { end: "good"|"part"|"no", kept: [{name, path}], left: [{what, why, path}], home, log }
# -For <account>: from Uninstall.cmd, who asked. Only used when no gateway task says whose Northstar this is.
# Double-click Uninstall.cmd in the repo to run it as administrator.
param([switch]$Yes, [switch]$DeleteMyFiles, [switch]$DeleteModels, [switch]$Plan, [string]$Root, [string]$For, [string]$State)
$ErrorActionPreference = 'Continue'
$Utf8 = New-Object Text.UTF8Encoding $false
$Allowed = New-Object System.Collections.ArrayList   # what may be deleted: whole paths, each with all that is in it
$Hold = New-Object System.Collections.ArrayList      # what may never be deleted, nor a folder it is in, as long as it is there
$Fixed = New-Object System.Collections.ArrayList     # of those, Windows' own folders and the account's (Pictures, Documents, ...): they also stay empty, and keep their rights
$Kept = New-Object System.Collections.ArrayList      # what stays, for the last words: { name, path }
$Left = New-Object System.Collections.ArrayList      # what could not be removed: { what, why, path, step }
$Now = ''

# What Northstar itself puts at the top of its engine folder. Anything else there is somebody's own and stays where it is
# (mesh\ too: 3D models you set up yourself). engine-room\src\manage\uninstall.rs has the same list, and a test holds them together.
$Ours = 'llama.cpp', 'llama.cpp-vulkan', 'sd', 'sd-vulkan', 'audio', 'clip', 'cad', 'search', 'tools', 'models', 'image-models', 'gw', 'web', 'config', 'secrets', 'logs', 'archive', 'agent', 'energy', 'skills', 'code-home', 'dl', 'install', 'manage', 'before', 'gateway.ps1', 'mode.ps1', 'llm-config.ps1', 'VERSION', 'files.json', 'THIRD-PARTY-NOTICES.md', 'DEPLOYED.txt', 'deploy.lock', 'northstar.ico', 'uninstalling.txt'
function Test-Ours([string]$name) {
    if ($Ours -contains $name) { return $true }
    # An update keeps the version before beside the new one (engine-room\src\manage\swap.rs, scripts\engine-room.ps1).
    foreach ($p in $Ours) { if ($p -notin 'models', 'image-models' -and $name -match "^$([regex]::Escape($p))\.(new-.+|was|before|bad\d*)$") { return $true } }
    return ($name -match '^northstar(-try|\.old-\d+)?\.exe(\.(new-.+|was|before|bad\d*))?$')
}
function Say([string]$t) { Write-Host $t }
function Tell($o) { if ($State) { try { [IO.File]::AppendAllText($State, (($o | ConvertTo-Json -Compress -Depth 6) + "`n"), $Utf8) } catch { Say "note: could not write to ${State}: $($_.Exception.Message)" } } }
function Begin([string]$k) { $script:Now = $k; Tell ([ordered]@{ step = $k; is = 'now' }) }
function Finish([string]$k) { Tell ([ordered]@{ step = $k; is = $(if (@($Left | Where-Object { $_.step -eq $k }).Count) { 'part' } else { 'done' }) }) }
function Leave-Behind([string]$what, [string]$why, [string]$path = '') { [void]$Left.Add([ordered]@{ what = $what; why = $why; path = $path; step = $Now }); Say "NOT removed: $what ($why)" }
function Note-Kept([string]$name, [string]$path) { if (-not @($Kept | Where-Object { $_.path -eq $path }).Count) { [void]$Kept.Add([ordered]@{ name = $name; path = $path }) } }

# ---- Deleting, and nothing but what is on the list ----
# A whole path with its drive, or ''. "\Engine" is what is left of a path when a variable in it was empty: never a path.
function Get-Full([string]$p) { if ($p -notmatch '^[A-Za-z]:[\\/]') { return '' }; try { return [IO.Path]::GetFullPath($p).TrimEnd('\', '/') } catch { return '' } }
function Get-Up([string]$p) { try { return [string][IO.Path]::GetDirectoryName($p.TrimEnd('\', '/')) } catch { return '' } }   # Split-Path fails for a drive that isn't plugged in
function Test-In([string]$p, [string]$dir) { return ($dir -and ($p -eq $dir -or $p.StartsWith("$dir\", [StringComparison]::OrdinalIgnoreCase))) }
function Test-Here([string]$p) { if (-not $p) { return $false }; try { [void][IO.File]::GetAttributes($p); return $true } catch { return $false } }   # also a link that leads nowhere
function Test-Folder([string]$p) { try { return [bool]([IO.File]::GetAttributes($p) -band [IO.FileAttributes]::Directory) } catch { return $false } }
function Test-Link([string]$p) { $i = Get-Item -LiteralPath $p -Force -ErrorAction SilentlyContinue; return [bool]($i -and @('Junction', 'SymbolicLink') -contains [string]$i.LinkType) }
function Test-DriveRoot($p) { $p = [string]$p; -not $p -or [IO.Path]::GetPathRoot($p).TrimEnd('\', '/') -eq $p.TrimEnd('\', '/') }
function Allow([string]$p) { $f = Get-Full $p; if ($f -and -not (Test-DriveRoot $f)) { [void]$Allowed.Add($f) } }
function Hold-On([string]$p) { $f = Get-Full $p; if ($f) { [void]$Hold.Add($f) } }
# Why this may not be deleted, or ''.
function Get-No([string]$p) {
    $f = Get-Full $p
    if (-not $f -or (Test-DriveRoot $f)) { return 'that is not a whole path' }
    $top = [string](@($Allowed | Where-Object { Test-In $f $_ }) | Sort-Object Length | Select-Object -First 1)
    if (-not $top) { return 'it is not on the list of what Northstar made' }
    foreach ($h in $Hold) { if ((Test-In $h $f) -and (Test-Here $h)) { return "$h is yours and still in it" } }
    for ($up = Split-Path $f; $up.Length -gt $top.Length; $up = Split-Path $up) { if (Test-Link $up) { return "it is behind a link ($up)" } }
    if ($f -ne $top -and (Test-Link $top)) { return "it is behind a link ($top)" }
    return ''
}
function Remove-Ours([string]$p, [switch]$Quiet) {
    $f = Get-Full $p
    if (-not (Test-Here $f)) { return }
    $no = Get-No $p
    if ($no) { Leave-Behind $f "it was left alone: $no" $f; return }
    $dir = Test-Folder $f; $link = Test-Link $f
    foreach ($ms in 0, 500, 1500, 3000) {   # a program that has just ended, or a virus scanner, holds a file for a moment
        if ($ms) { Start-Sleep -Milliseconds $ms }
        try {
            if ($link -and $dir) { [IO.Directory]::Delete($f, $false) }   # the link; what it leads to stays
            elseif (-not $dir) { if (-not $link) { [IO.File]::SetAttributes($f, [IO.FileAttributes]::Normal) }; [IO.File]::Delete($f) }
            elseif ($f -match '[%^&!]') { [IO.Directory]::Delete($f, $true) }   # cmd reads these signs its own way
            else {   # rmdir takes links in it away as links; the second form reaches paths longer than 260 letters
                & "$env:SystemRoot\System32\cmd.exe" /d /c rmdir /s /q "`"$f`"" 2>$null | Out-Null
                if (Test-Here $f) { & "$env:SystemRoot\System32\cmd.exe" /d /c rmdir /s /q "`"\\?\$f`"" 2>$null | Out-Null }
            }
        } catch {}
        if (-not (Test-Here $f)) { if (-not $Quiet) { Say "removed $f" }; return }
    }
    $x = Get-Stuck $f
    Leave-Behind $x.path $x.why $x.path
}
# The first file in it that would not go, and why, in plain words.
function Get-Stuck([string]$f) {
    $one = if (Test-Folder $f) { [string](Get-ChildItem -LiteralPath $f -Recurse -Force -File -ErrorAction SilentlyContinue | Select-Object -First 1).FullName } else { $f }
    if (-not $one) { return @{ path = $f; why = 'a program still has this folder open' } }
    try { $s = [IO.File]::Open($one, 'Open', 'ReadWrite', 'None'); $s.Close(); return @{ path = $one; why = 'Windows would not delete it' } }
    catch [UnauthorizedAccessException] { return @{ path = $one; why = 'Windows does not let this account delete it' } }
    catch { return @{ path = $one; why = 'another program is still using it' } }
}
function Remove-Empty([string]$p) { $f = Get-Full $p; if ($f -and (Test-Folder $f) -and -not (Test-Link $f) -and -not (Test-DriveRoot $f) -and $Fixed -notcontains $f) { try { [IO.Directory]::Delete($f, $false); Say "removed the empty folder $f" } catch {} } }

# ---- -DeleteMyFiles: what Northstar knows to be its own ----
# A path in the gallery's list, whole. '' for one that would lead out of the folder.
function Get-Inside([string]$dir, [string]$rel) {
    if (-not $rel -or $rel -match '[<>:"|?*\x00-\x1f]' -or @($rel -split '[\\/]' | Where-Object { -not $_ -or $_ -match '^\.+$|[. ]$' }).Count) { return '' }
    return "$dir\$($rel -replace '/', '\')"
}
# Every file in it, and every link as one. What a link leads to is not in it.
function Get-Files([string]$dir) {
    foreach ($x in @(Get-ChildItem -LiteralPath $dir -Force -ErrorAction SilentlyContinue)) { if ($x.PSIsContainer -and -not (Test-Link $x.FullName)) { Get-Files $x.FullName } else { $x.FullName } }
}
# Studio: the pictures, videos and songs that the gallery's lists name, with their small pictures and parts, also those in its trash. A line
# that can't be read names nothing.
function Get-GalleryFiles([string]$dir) {
    foreach ($n in 'gallery.jsonl', 'gallery-new.jsonl', 'deleted.jsonl') {
        $lines = @(); try { $lines = [IO.File]::ReadAllLines("$dir\$n") } catch {}
        foreach ($l in $lines) {
            $e = $null; try { $e = $Ser.DeserializeObject($l) } catch {}; if ($e -isnot [Collections.IDictionary]) { continue }
            if ($n -eq 'deleted.jsonl') { foreach ($m in @($e['moved'])) { if ($m -is [Collections.IDictionary]) { $f = [string]$m['trash']; if ($f) { Get-Inside $dir ".trash/$f" } } }; $e = $e['entry']; if ($e -isnot [Collections.IDictionary]) { continue } }
            foreach ($r in @($e['file'], $e['thumb'], $e['mesh']) + @(if ($e['files'] -is [Collections.IDictionary]) { $e['files'].Values })) { if ($r -is [string]) { Get-Inside $dir $r } }
        }
    }
}
# The names of the files that Northstar itself writes, from the top of each folder (engine-room\src\data; .half and .tmp: cut off in the middle).
$StoreNames = @{
    studio = '^(gallery|gallery-new|deleted)\.jsonl(\.[\w.-]+)?$'
    chats = '^(\.trash\\)?c_[A-Za-z0-9]{6,40}\.json(\.[\d-]+\.half)?$|^memory\.json(\.tmp|\.[\d-]+\.half)?$'
    data = '^northstar(-newer-\d+|\.damaged-\d+)?\.(db|db-wal|db-shm|half)$|^(backups\\)?northstar\.key(\.[\d-]+\.half)?$|^(in-use|key-in-use|ledger\.json)$|^backups\\northstar-[\d-]+\.(db|half)$|^attachments\\[0-9a-f]{2}\\[0-9a-f]{64}(\.[\w.-]+)?$|^unreadable\\[0-9a-f/]{6,}-[\w.-]+$|^reports\\import-\d+\.txt$|^before\\\d{10,}(-way-back)?\\(Chats|Studio|config|cloned voices)\\|^from-a-copy\\'
}
# A chat's file says its own name, and the notes' file has its switches: a file that only has such a name is somebody's own.
function Test-ChatFile([string]$f) {
    $n = Split-Path $f -Leaf; if ($n -match '\.(half|tmp)$') { return $true }
    try { $t = [IO.File]::ReadAllText($f) } catch { return $false }
    if ($n -eq 'memory.json') { return ($t -match '"items"\s*:' -and $t -match '"enabled"\s*:') }
    return ($t -match "`"id`"\s*:\s*`"$([IO.Path]::GetFileNameWithoutExtension($n))`"")
}
function Get-OwnFiles([string]$kind, [string]$dir) {
    $known = New-Object 'System.Collections.Generic.HashSet[string]' ([StringComparer]::OrdinalIgnoreCase)
    if ($kind -eq 'studio') { foreach ($f in @(Get-GalleryFiles $dir)) { if ($f) { [void]$known.Add($f) } } }
    foreach ($f in @(Get-Files $dir)) { if ($known.Contains($f)) { $f } elseif ($StoreNames[$kind] -and $f.Substring($dir.Length + 1) -match $StoreNames[$kind] -and -not (Test-Link $f) -and ($kind -ne 'chats' -or (Test-ChatFile $f))) { $f } }
}
function Remove-EmptyIn([string]$dir) { foreach ($x in @(Get-ChildItem -LiteralPath $dir -Directory -Force -ErrorAction SilentlyContinue)) { if (-not (Test-Link $x.FullName)) { Remove-EmptyIn $x.FullName } }; Remove-Empty $dir }
function Remove-Known([string]$kind, [string]$dir, [string]$name) {
    if (-not (Test-Folder $dir)) { return }
    if (Test-Link $dir) { Note-Kept "$name, in a folder that Northstar only had a link to" ([string]@((Get-Item -LiteralPath $dir -Force).Target)[0]); Allow $dir; Remove-Ours $dir; return }
    Allow $dir; $n = 0
    # The gallery's lists go last, and only when all that they name is gone: a run that stopped, or a picture in use, needs them the next time.
    $own = @(Get-OwnFiles $kind $dir); $lists = @(if ($kind -eq 'studio') { $own | Where-Object { $_.Substring($dir.Length + 1) -match $StoreNames.studio } })
    foreach ($f in @($own | Where-Object { $lists -notcontains $_ })) { Remove-Ours $f -Quiet; if (-not (Test-Here $f)) { $n++ } }
    if ($n -eq $own.Count - $lists.Count) { foreach ($f in $lists) { Remove-Ours $f -Quiet; $n++ } }
    Say "files removed from ${dir}: $n"
    Remove-EmptyIn $dir
}
# What is still in it, unless it was named already. $but: others of these folders, when one lies in another.
function Show-Rest([string]$kind, [string]$dir, [string]$name, [string[]]$but) {
    if (-not (Test-Folder $dir) -or (Test-Link $dir)) { return }
    $but = @($but | Where-Object { $_ -ne $dir -and (Test-In $_ $dir) })
    $rest = @(Get-Files $dir | Where-Object { $f = $_; -not ($kind -eq 'studio' -and $f.Substring($dir.Length + 1) -match $StoreNames.studio) -and -not @($Left | Where-Object { $_.path -eq $f }).Count -and -not @($but | Where-Object { Test-In $f $_ }).Count })
    if (-not $rest.Count) { return }
    Note-Kept "$($rest.Count) $(if ($rest.Count -eq 1) { 'file' } else { 'files' }) in the $name folder that Northstar did not create" $dir
    foreach ($f in @($rest | Select-Object -First 50)) { Say "kept, not created by Northstar: $f" }
    if ($rest.Count -gt 50) { Say "and $($rest.Count - 50) more in $dir" }
}

# ---- What is yours, out of the engine folder ----
function Get-FreeName([string]$to) {
    if (-not (Test-Here $to)) { return $to }
    $end = [IO.Path]::GetExtension($to); $start = $to.Substring(0, $to.Length - $end.Length)
    for ($i = 2; ; $i++) { $t = "$start ($i)$end"; if (-not (Test-Here $t)) { return $t } }
}
function Move-One([string]$from, [string]$to) {
    $why = ''
    foreach ($ms in 0, 500, 1500, 3000) {
        if ($ms) { Start-Sleep -Milliseconds $ms }
        try { if (Test-Folder $from) { [IO.Directory]::Move($from, $to) } else { [IO.File]::Move($from, $to) }; return '' } catch { $why = $_.Exception.GetBaseException().Message }
    }
    return $why
}
# Moves it beside Studio, never over something that is there from an earlier time. What can't be moved stays where it is,
# and because it is held, so does the folder around it. $name '': it goes with something that has a name already.
function Keep-It([string]$from, [string]$to, [string]$name) {
    if (-not (Test-Here $from)) { return }
    $why = ''
    try {
        $dir = Test-Folder $from
        if ($dir -and -not (Test-Link $from) -and -not @(Get-ChildItem -LiteralPath $from -Force -ErrorAction Stop).Count) { Remove-Empty $from; return }
        $up = Split-Path $to; if (-not (Test-Here $up)) { [void][IO.Directory]::CreateDirectory($up) }
        if ($dir -and (Test-Folder $to) -and -not (Test-Link $from)) {   # there is one from an earlier time: what is in this one goes in too
            foreach ($x in @(Get-ChildItem -LiteralPath $from -Force -ErrorAction Stop)) { $w = Move-One $x.FullName (Get-FreeName (Join-Path $to $x.Name)); if ($w) { $why = $w } }
            if (-not $why) { Remove-Empty $from }
        } else { $to = Get-FreeName $to; $why = Move-One $from $to }
    } catch { $why = $_.Exception.GetBaseException().Message }
    if ($why) { Leave-Behind $from "it is yours and could not be moved out: $why" $from; return }
    Say "kept: $to"
    if ($name) { Note-Kept $name $to }
}

# ---- OpenCode's settings: Northstar's part of them goes, the rest is somebody's own ----
# The settings without what Northstar wrote, or $null when nothing of it is left. $j: the file as it was read.
function Get-OcRest($j, [string]$dir) {
    $drop = { param($o, $k) if ($o.PSObject.Properties[$k]) { $o.PSObject.Properties.Remove($k) } }
    $made = [bool]@($j.instructions | Where-Object { [string]$_ -like '*\northstar-rules.md' }).Count   # mode.ps1 wrote this file
    foreach ($k in 'providers', 'provider') { if ($j.$k) { & $drop $j.$k 'northstar'; if (-not @($j.$k.PSObject.Properties).Count) { & $drop $j $k } } }
    foreach ($k in 'model', 'small_model') { if ([string]$j.$k -like 'northstar/*') { & $drop $j $k } }
    if ($made) {
        foreach ($n in @($j.policies | Where-Object { $_.action -eq 'mcp.use' -and $_.effect -eq 'allow' } | ForEach-Object { [string]$_.resource })) { if ($n -and $j.mcp -and $j.mcp.servers) { & $drop $j.mcp.servers $n } }
        if ($j.mcp -and -not @($j.mcp.servers.PSObject.Properties).Count) { & $drop $j 'mcp' }
        foreach ($k in 'instructions', 'skills') {
            $rest = @($j.$k | Where-Object { $_ -and [string]$_ -notlike '*\northstar-rules.md' -and -not ($k -eq 'skills' -and (Test-In ([string]$_) "$dir\skills")) })
            if ($rest.Count) { $j.$k = $rest } else { & $drop $j $k }
        }
        foreach ($k in 'update', 'share', 'automations', 'experimental', 'compaction', 'permissions', 'policies', 'websearch') { & $drop $j $k }
    }
    if (-not @($j.PSObject.Properties | Where-Object { $_.Name -ne '$schema' }).Count) { return $null }
    return $j
}
# Is Northstar in this settings file?
function Test-OcOurs([string]$text) { return ($text -match '"northstar"\s*:' -or $text -match 'northstar-rules\.md') }
function Clear-OpenCode([string]$dir, [string[]]$skills) {
    if (-not (Test-Folder $dir)) { return }
    $names = @($skills)
    foreach ($n in 'opencode.json', 'opencode.jsonc') {
        $f = "$dir\$n"; if (-not (Test-Here $f)) { continue }
        try {
            $text = [IO.File]::ReadAllText($f)
            if (-not (Test-OcOurs $text)) { continue }
            $j = $text | ConvertFrom-Json
            $names += @($j.skills | Where-Object { $_ -and (Test-In ([string]$_) "$dir\skills") } | ForEach-Object { Split-Path ([string]$_) -Leaf })
            $rest = Get-OcRest $j $dir
            if ($rest) { [IO.File]::WriteAllText($f, ($rest | ConvertTo-Json -Depth 20), $Utf8); Say "took Northstar's part out of $f" } else { Allow $f; Remove-Ours $f }
        } catch { Leave-Behind $f "it could not be read, so Northstar's part is still in it: $($_.Exception.GetBaseException().Message)" $f; continue }
        # The copy from before Northstar's last change. Yours, from before Northstar: it is what counts again.
        if (Test-Here "$f.bak") { if (Test-OcOurs ([IO.File]::ReadAllText("$f.bak"))) { Allow "$f.bak"; Remove-Ours "$f.bak" } elseif (-not (Test-Here $f) -and -not (Move-One "$f.bak" $f)) { Say "put back $f, as it was before Northstar" } }
    }
    $l = @('northstar-rules.md', 'northstar-loop.json', 'northstar-tools.json' | ForEach-Object { "$dir\$_" }) + @(Get-ChildItem -LiteralPath "$dir\plugins" -Filter 'northstar-*.js' -File -ErrorAction SilentlyContinue | ForEach-Object { $_.FullName })
    if ((Test-Here "$dir\AGENTS.md") -and (Select-String -LiteralPath "$dir\AGENTS.md" -Pattern '^# Northstar Code rules' -Quiet)) { $l += "$dir\AGENTS.md" }
    foreach ($n in @($names | Where-Object { $_ -match '^[\w.-]+$' -and $_ -notmatch '^\.+$' } | Select-Object -Unique)) { $l += "$dir\skills\$n\SKILL.md" }   # Northstar's copies; the originals are kept
    foreach ($f in $l) { Allow $f; Remove-Ours $f }
    foreach ($n in $names) { if ($n) { Remove-Empty "$dir\skills\$n" } }
    foreach ($d in "$dir\skills", "$dir\plugins", $dir) { Remove-Empty $d }
    if (Test-Folder $dir) { Note-Kept 'Your own settings for OpenCode' $dir }
}

# ---- The agent's account: its entries in the lists of who may open what ----
function Test-AgentEntry([string]$d, [string]$sid) {
    try { return [bool]@((Get-Acl -LiteralPath $d -ErrorAction Stop).GetAccessRules($true, $false, [Security.Principal.SecurityIdentifier]) | Where-Object { $_.IdentityReference.Value -eq $sid }).Count } catch { return $false }
}
function Clear-Agent([string]$d, [string]$sid) {
    if (-not (Test-AgentEntry $d $sid)) { return }
    $acl = Get-Acl -LiteralPath $d
    # A drive's top folder has no parent, yet some computers mark its entries "inherited", and icacls would drop those all.
    if ((Test-DriveRoot $d) -and @($acl.Access | Where-Object { $_.IsInherited }).Count) {
        try { $acl.SetAccessRuleProtection($true, $true); $acl.PurgeAccessRules((New-Object Security.Principal.SecurityIdentifier($sid))); [IO.Directory]::SetAccessControl($d, $acl) } catch { Say "note: $d`: $($_.Exception.GetBaseException().Message)" }
    } else {
        Run-Long "taking the rule for Code's user off $d" 'icacls.exe' "$(Quote $d) /remove *$sid /C /Q"
        # icacls may refuse the number of an account that is gone (after a removal that stopped half way): then without it.
        if (Test-AgentEntry $d $sid) { try { $acl.PurgeAccessRules((New-Object Security.Principal.SecurityIdentifier($sid))); if (Test-Folder $d) { [IO.Directory]::SetAccessControl($d, $acl) } else { [IO.File]::SetAccessControl($d, $acl) } } catch { Say "note: $d`: $($_.Exception.GetBaseException().Message)" } }
    }
    if (Test-AgentEntry $d $sid) { Leave-Behind "a rule on $d for the account of Code's agent" 'Windows would not change it; it does nothing any more, because that account is gone' '' } else { Say "removed the agent's rule on $d" }
}
# ---- The rights that the set-up had changed ----
# Has the set-up (setup-agent-user.ps1, install.ps1) locked this folder? Then it takes no rule from the folder above, and its own rules are
# full rights for Windows, the administrators and Northstar's owner, with or without the agent's. Any other rules are somebody's own.
function Test-Locked([string]$d, [string]$owner, [string]$agent = '') {
    if (-not $owner -or (Test-DriveRoot (Get-Full $d)) -or $Fixed -contains (Get-Full $d)) { return $false }
    try {
        $acl = Get-Acl -LiteralPath $d -ErrorAction Stop; if (-not $acl.AreAccessRulesProtected) { return $false }
        $need = 'S-1-5-18', 'S-1-5-32-544', $owner; $have = @()
        foreach ($r in $acl.GetAccessRules($true, $false, [Security.Principal.SecurityIdentifier])) {
            $s = $r.IdentityReference.Value; if ($agent -and $s -eq $agent) { continue }
            if ($need -notcontains $s -or $r.AccessControlType -ne 'Allow' -or $r.FileSystemRights -ne 'FullControl') { return $false }
            $have += $s
        }
        return (-not @($need | Where-Object { $have -notcontains $_ }).Count)
    } catch { return $false }
}
# The folder takes its rules from the one above again, and so does what is in it. A file with a rule of its own keeps that.
function Open-Locked([string]$d) { Run-Long "restoring the usual permissions of $d" 'icacls.exe' "$(Quote $d) /reset /C /Q"; & icacls.exe $d /inheritance:e /Q 2>$null | Out-Null }
# The same for what was moved out of the locked engine folder, file by file. A link in it leads to somebody's own folder: left alone.
function Test-LinkIn([string]$d) { foreach ($x in @(Get-ChildItem -LiteralPath $d -Directory -Force -ErrorAction SilentlyContinue)) { if ((Test-Link $x.FullName) -or (Test-LinkIn $x.FullName)) { return $true } }; return $false }
function Open-Moved([string]$d) {
    if (-not (Test-Here $d) -or (Test-Link $d)) { return }
    if (-not (Test-Folder $d) -or -not (Test-LinkIn $d)) { Run-Long "restoring the usual permissions of $d" 'icacls.exe' "$(Quote $d) /reset /T /C /Q"; return }
    & icacls.exe $d /reset /C /Q 2>$null | Out-Null
    foreach ($x in @(Get-ChildItem -LiteralPath $d -Force -ErrorAction SilentlyContinue)) { Open-Moved $x.FullName }
}

# Everywhere the set-up can have written one: the list it kept, and in any case the top of every drive with the folders there.
# (Without the engine folder that list is gone, and the entries used to stay for good.)
function Get-AgentPlaces($sb, [string[]]$more) {
    $l = @($more)
    if ($sb) { $l += @($sb['denied']) + @($sb['refused']) + @($sb['seen']) + @($sb['granted'] | ForEach-Object { if ($_) { $_['path'] } }) }
    foreach ($v in @(Get-CimInstance Win32_LogicalDisk -Filter 'DriveType=2 OR DriveType=3' -ErrorAction SilentlyContinue | Where-Object { $_.FileSystem -in 'NTFS', 'ReFS' })) {
        $l += "$($v.DeviceID)\"; $l += @(Get-ChildItem -LiteralPath "$($v.DeviceID)\" -Directory -Force -ErrorAction SilentlyContinue | Where-Object { -not $_.LinkType } | ForEach-Object { $_.FullName })
    }
    $l += "$env:SystemDrive\Users\Public"
    # Written whole: "D:\." is the top of a drive too, and Clear-Agent has to see that it is.
    $l = @($l | ForEach-Object { $f = Get-Full ([string]$_); if (-not $f) { if ([string]$_ -like '\\*') { [string]$_ } } elseif (Test-DriveRoot $f) { "$f\" } else { $f } })
    return @($l | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -Unique)
}

# ---- What Northstar's files say, and the helpers ----
# This runs with an administrator's rights, and in a plain folder on a drive every account of the PC may change what lies there. So
# Northstar's folder is only read, as data, and nothing in it is run. The helpers stand in here; their other copies are in llm-config.ps1,
# person.ps1 and agent-lsa.ps1, and tests\uninstall_test.ps1 holds the last two together with these.
Add-Type -AssemblyName System.Web.Extensions
$Ser = New-Object System.Web.Script.Serialization.JavaScriptSerializer; $Ser.MaxJsonLength = [int]::MaxValue
$AgentUser = 'NorthstarAgent'
# A JSON object as a table. $null: no such file, or it can't be read as one.
function Read-Table([string]$f) { try { $d = $Ser.DeserializeObject([IO.File]::ReadAllText($f)); if ($d -is [Collections.IDictionary]) { return $d } } catch {}; return $null }
# ---- The note of a removal that has begun: HKLM\SOFTWARE\Northstar\Uninstall, a value for each engine folder ----
# The task that says where Northstar is goes early, and paths.json goes with the engine folder. Only an administrator can write there.
# { engine, real: where it leads when that is a link, paths, agent: what agent-sandbox.json said }.
$NoteIn = 'LocalMachine'; $NoteKey = 'SOFTWARE\Northstar\Uninstall'
function Open-Base { return [Microsoft.Win32.RegistryKey]::OpenBaseKey([Microsoft.Win32.RegistryHive]$NoteIn, [Microsoft.Win32.RegistryView]::Registry64) }
function Get-Notes {
    $b = Open-Base
    try { $k = $b.OpenSubKey($NoteKey); if ($k) { foreach ($n in $k.GetValueNames()) { $d = $null; try { $d = $Ser.DeserializeObject([string]$k.GetValue($n)) } catch {}; if ($d -is [Collections.IDictionary] -and (Get-Full ([string]$d['engine']))) { $d } }; $k.Close() } } catch {} finally { $b.Close() }
}
function Save-Note([string]$engine, [string]$real, $paths, $agent) {
    $b = Open-Base
    try { $k = $b.CreateSubKey($NoteKey); $k.SetValue($engine.ToLowerInvariant(), [string](@{ engine = $engine; real = $real; paths = $paths; agent = $agent } | ConvertTo-Json -Compress -Depth 6)); $k.Close() }
    catch { Say "note: could not write down that this removal has begun: $($_.Exception.GetBaseException().Message)" } finally { $b.Close() }
}
function Clear-Note([string]$engine) {
    $b = Open-Base
    try {
        $k = $b.OpenSubKey($NoteKey, $true); if (-not $k) { return }
        $k.DeleteValue($engine.ToLowerInvariant(), $false); $n = $k.ValueCount; $k.Close()
        if (-not $n) { $b.DeleteSubKey($NoteKey, $false); $k = $b.OpenSubKey((Split-Path $NoteKey)); if ($k) { $n = $k.ValueCount + $k.SubKeyCount; $k.Close(); if (-not $n) { $b.DeleteSubKey((Split-Path $NoteKey), $false) } } }
    } catch { Say "note: $($_.Exception.GetBaseException().Message)" } finally { $b.Close() }
}
# Where yours are: config\paths.json, else what the note of a removal that stopped half way says, else the usual places beside the engine
# folder (in Northstar, when that one is at the top of a drive). engine-room\src\settings.rs has the same rule. $null: the file is there and
# can't be read, so nobody knows where they are; the usual places could be those of another Northstar.
function Get-Places([string]$root, $note) {
    $up = Get-Up $root; if (-not $up -or (Test-DriveRoot $up)) { $up = "$([IO.Path]::GetPathRoot($root))Northstar" }
    $p = [ordered]@{ code = "$up\Code"; studio = "$up\Studio"; chats = "$up\Chats" }
    $f = "$root\config\paths.json"; $d = Read-Table $f
    if (-not $d) { if (Test-Here $f) { return $null }; if ($note -and $note['paths'] -is [Collections.IDictionary]) { $d = $note['paths'] } }
    if ($d) { foreach ($k in 'code', 'studio', 'chats', 'data') { if ($d.ContainsKey($k) -and ([string]$d[$k]).Trim()) { $p[$k] = ([string]$d[$k]).Trim() } } }
    if (-not $p.Contains('data')) { $up = Get-Up $p.chats; $p.data = if ($up) { "$($up.TrimEnd('\'))\$(if (Test-DriveRoot $up) { 'Northstar Data' } else { 'Data' })" } else { '' } }
    return $p
}
# Northstar's own programs of that name: out of its folder, or the llama-server that its settings name or that it started. One with the same
# name from anywhere else is somebody else's.
function Get-OwnProcess([string]$name) {
    $exes = @(); $started = 0
    if ($eng -and $name -eq 'llama-server') {
        foreach ($r in 'chat', 'code', 'freefall') { $d = Read-Table "$eng\config\$r-model.json"; if ($d -and $d.ContainsKey('server')) { $x = Get-Full ([string]$d['server']); if ($x) { $exes += $x } } }
        $d = Read-Table "$eng\logs\llm-state.json"; if ($d -and $d.ContainsKey('pid')) { [void][int]::TryParse([string]$d['pid'], [ref]$started) }
    }
    return @(Get-Process $name -ErrorAction SilentlyContinue | Where-Object { $p = $_.Path; -not $p -or $_.Id -eq $started -or $exes -contains $p -or @($under | Where-Object { Test-In $p $_.TrimEnd('\') }).Count })
}
# From person.ps1, which says what it is for.
function Get-Person([string]$who) {
    $me = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    if (-not $who) {
        $here = @(Get-CimInstance Win32_Process -Filter "Name='explorer.exe' AND SessionId=$((Get-Process -Id $PID).SessionId)" -ErrorAction SilentlyContinue |
            ForEach-Object { (Invoke-CimMethod -InputObject $_ -MethodName GetOwnerSid -ErrorAction SilentlyContinue).Sid } | Where-Object { $_ } | Select-Object -Unique)
        $who = if ($here.Count -eq 1) { $here[0] } else { $me }
    }
    $sid = if ($who -match '^S-1-[\d-]+$') { $who } else { (New-Object Security.Principal.NTAccount($who)).Translate([Security.Principal.SecurityIdentifier]).Value }
    if ($sid -eq $me) {
        return @{ sid = $sid; name = "$env:USERDOMAIN\$env:USERNAME"; me = $true; profile = $env:USERPROFILE; local = $env:LOCALAPPDATA; roaming = $env:APPDATA; desktop = [Environment]::GetFolderPath('Desktop') }
    }
    $p = [string](Get-ItemProperty -LiteralPath "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList\$sid" -ErrorAction Stop).ProfileImagePath
    # Their Desktop can be somewhere else (OneDrive). Read as it is stored: Windows would fill in this account's folder.
    $k = [Microsoft.Win32.Registry]::Users.OpenSubKey("$sid\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders")
    $d = if ($k) { [string]$k.GetValue('Desktop', '', 'DoNotExpandEnvironmentNames') -replace '^%USERPROFILE%', $p.Replace('$', '$$') }
    if (-not $d -or $d -match '%') { $d = "$p\Desktop" }
    return @{ sid = $sid; name = (New-Object Security.Principal.SecurityIdentifier($sid)).Translate([Security.Principal.NTAccount]).Value; me = $false
        profile = $p; local = "$p\AppData\Local"; roaming = "$p\AppData\Roaming"; desktop = $d }
}
# From agent-lsa.ps1: takes a Windows user right away again.
function Add-Lsa {
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Security.Principal;
public static class NsLsa {
    [StructLayout(LayoutKind.Sequential)] struct LSA_UNICODE_STRING { public ushort Length, MaximumLength; public IntPtr Buffer; }
    [StructLayout(LayoutKind.Sequential)] struct LSA_OBJECT_ATTRIBUTES { public int Length; public IntPtr RootDirectory, ObjectName; public uint Attributes; public IntPtr SecurityDescriptor, SecurityQualityOfService; }
    [DllImport("advapi32.dll")] static extern uint LsaOpenPolicy(IntPtr system, ref LSA_OBJECT_ATTRIBUTES attr, uint access, out IntPtr handle);
    [DllImport("advapi32.dll")] static extern uint LsaAddAccountRights(IntPtr h, byte[] sid, LSA_UNICODE_STRING[] rights, uint count);
    [DllImport("advapi32.dll")] static extern uint LsaRemoveAccountRights(IntPtr h, byte[] sid, bool all, LSA_UNICODE_STRING[] rights, uint count);
    [DllImport("advapi32.dll")] static extern uint LsaClose(IntPtr h);
    [DllImport("advapi32.dll")] static extern int LsaNtStatusToWinError(uint status);
    static LSA_UNICODE_STRING Str(string s) { var u = new LSA_UNICODE_STRING(); u.Buffer = Marshal.StringToHGlobalUni(s); u.Length = (ushort)(s.Length * 2); u.MaximumLength = (ushort)(u.Length + 2); return u; }
    public static int Set(string sid, string right, bool add) {
        var a = new LSA_OBJECT_ATTRIBUTES(); IntPtr h;
        uint st = LsaOpenPolicy(IntPtr.Zero, ref a, 0x00000800 | 0x00000010 /* LOOKUP_NAMES | CREATE_ACCOUNT */, out h);
        if (st != 0) return LsaNtStatusToWinError(st);
        try {
            var s = new SecurityIdentifier(sid); byte[] b = new byte[s.BinaryLength]; s.GetBinaryForm(b, 0);
            var r = new[] { Str(right) };
            st = add ? LsaAddAccountRights(h, b, r, 1) : LsaRemoveAccountRights(h, b, false, r, 1);
            Marshal.FreeHGlobal(r[0].Buffer);
            return st == 0 ? 0 : LsaNtStatusToWinError(st);
        } finally { LsaClose(h); }
    }
}
'@
}

# Runs a program that can take minutes. A line says what it does, and while it runs the seconds count up under it.
$live = $Host.Name -eq 'ConsoleHost' -and -not [Console]::IsOutputRedirected
function Run-Long([string]$text, [string]$exe, [string]$arguments) {   # $exe: one of Windows' own, by its whole path, so that none of that name in the folder this runs in is taken
    Write-Output "$text..."
    $p = Start-Process "$env:SystemRoot\System32\$exe" $arguments -WindowStyle Hidden -PassThru; $w = [Diagnostics.Stopwatch]::StartNew()
    while (-not $p.WaitForExit(500)) { if ($live) { [Console]::Write("`r  $([int]$w.Elapsed.TotalSeconds) s ") } }
    if ($live) { [Console]::Write("`r$(' ' * 20)`r") }
}
function Quote($p) { if ($p -match '\s') { "`"$($p.TrimEnd('\'))`"" } else { $p } }   # a drive's top, D:\, has no space: a quote behind its \ would not end there

if ($MyInvocation.InvocationName -eq '.') { return }   # dot-sourced by tests\uninstall_test.ps1: functions only
Set-Location -LiteralPath $env:TEMP   # a shell sitting inside the engine folder would stop it from being deleted

# Where things are. From the engine's own settings when they are still there, otherwise the documented defaults.
# The installed engine folder when this script doesn't run from inside it: the folder the "Northstar Gateway" task
# starts gateway.ps1 from (install.ps1 -Folder can put it anywhere), else the one that a removal which stopped half way has
# written down, else an older setup's C:\AI (Northstar's files,
# or its link to C:\Northstar\Engine), else the default C:\Northstar\Engine.
function Find-Engine {
    $arg = [string](@((Get-ScheduledTask -TaskName 'Northstar Gateway' -ErrorAction SilentlyContinue).Actions) | Select-Object -First 1).Arguments
    if ($arg -match '-File\s+"?([A-Za-z]:\\[^"]*?)\\gateway\.ps1') { return $Matches[1] }
    if ($notes.Count) { return [string]$notes[0]['engine'] }
    $ai = Get-Item -LiteralPath 'C:\AI' -ErrorAction SilentlyContinue
    if ($ai -and ((Test-Path -LiteralPath 'C:\AI\gateway.ps1') -or ([string]@($ai.Target)[0]).TrimEnd('\') -eq 'C:\Northstar\Engine')) { return 'C:\AI' }
    return 'C:\Northstar\Engine'
}
$notes = @(Get-Notes)
$told = [bool]$Root   # then that one and no other, also when it is half gone already
if (-not $Root) {
    $Root = Split-Path -Parent $PSScriptRoot
    # Run from the repo (Uninstall.cmd), or a copy of it alone: the folder above this script is not the installed engine, so find that instead.
    if ((Test-Path -LiteralPath (Join-Path (Split-Path -Parent $Root) 'Install.cmd')) -or -not @('gateway.ps1', 'uninstalling.txt' | Where-Object { Test-Path -LiteralPath "$Root\$_" }).Count) { $Root = Find-Engine }
}
$NorthstarRoot = $Root.TrimEnd('\')
# Has a removal of this one begun? Then what it wrote down counts where the files are gone already; with the gateway still there nothing is.
$note = @($notes | Where-Object { [string]$_['engine'] -eq $NorthstarRoot -and ((Test-Path -LiteralPath "$NorthstarRoot\uninstalling.txt") -or -not (Test-Path -LiteralPath "$NorthstarRoot\gateway.ps1")) })[0]
$paths = Get-Places $NorthstarRoot $note
if (-not $paths) {
    $why = "$NorthstarRoot\config\paths.json can't be read, so the location of your files is unknown. Nothing was changed. Correct that file, then run the uninstaller again."
    Tell ([ordered]@{ end = 'no'; why = $why }); Write-Output $why; exit 1
}
$sb = Read-Table "$NorthstarRoot\config\agent-sandbox.json"; if (-not $sb -and $note) { $sb = $note['agent'] }; if ($sb -and -not ($sb.ContainsKey('sid') -and $sb['sid'])) { $sb = $null }   # the agent's account, and where it has rules
$engItem = Get-Item -LiteralPath $NorthstarRoot -ErrorAction SilentlyContinue
$eng = $null; $link = $null
if ($engItem) { $t = $engItem.Target; if ($t) { $eng = @($t)[0]; $link = $engItem.FullName } else { $eng = $engItem.FullName } }
elseif ($note -and (Test-Folder ([string]$note['real']))) { $eng = [string]$note['real'] }
elseif (-not $told -and (Test-Path -LiteralPath 'C:\Northstar\Engine')) { $eng = 'C:\Northstar\Engine' }
$eng = Get-Full ([string]$eng); $odd = ''
# Is that Northstar's? Its gateway is in it, or a removal has begun there. Any other folder is left alone.
if ($eng -and -not (Test-Path -LiteralPath "$eng\gateway.ps1") -and -not (Test-Path -LiteralPath "$eng\uninstalling.txt")) {
    $rest = [bool]@(Get-ChildItem -LiteralPath $eng -Force -ErrorAction SilentlyContinue | Where-Object { Test-Ours $_.Name }).Count
    if ($rest -and -not $note) { Write-Output "note: $eng has no gateway.ps1, so it doesn't look like Northstar's engine folder and is left alone"; $odd = $eng }
    if (-not $rest -or -not $note) { $eng = ''; $link = $null }
}
$at = if ($eng) { $eng } elseif ($note) { $x = Get-Full ([string]$note['real']); if ($x) { $x } else { $NorthstarRoot } } else { '' }   # where it is, or was
# The folder that holds the engine, Studio, Chats and Code: the engine folder's parent, else Studio's. Never a drive root:
# a plain C:\AI folder (not a link to C:\Northstar\Engine) has C:\ as its parent, and the steps below reset permissions
# on this folder (and delete it when it is empty). $null when both are at a drive root.
$studio = Get-Full $paths.studio
$home2 = @($(if ($at) { Get-Up $at }), $(if ($studio) { Get-Up $studio })) | Where-Object { -not (Test-DriveRoot $_) } | Select-Object -First 1
$keep = if ($at -and (Test-DriveRoot (Get-Up $at))) { "$([IO.Path]::GetPathRoot($at))Northstar" } elseif ($home2) { $home2 } else { 'C:\Northstar' }   # the -kept folders go in here, on the engine's own drive
# Written whole first: "D:\." is the top of a drive too. A whole drive, or a place that is not on one (a network folder), is left alone:
# nothing in it is deleted and no right of it is changed.
$mine = @(@($paths.studio, $paths.chats, $paths.data, $paths.code) | ForEach-Object { Get-Full $_ } | Where-Object { $_ -and -not (Test-DriveRoot $_) } | Select-Object -Unique)
$alone = @($paths.Values | Where-Object { $_ -and $mine -notcontains (Get-Full $_) })
$tasks = @(Get-ScheduledTask -ErrorAction SilentlyContinue | Where-Object { $_.TaskName -like 'Northstar*' })
$fw = @(Get-NetFirewallRule -DisplayName 'Northstar*' -ErrorAction SilentlyContinue)
# Northstar belongs to the account its task runs as. An administrator can be removing it for someone else (their password
# typed in after Uninstall.cmd asked): then that account's folders count, not the administrator's.
$who = @{ sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value; me = $true; profile = $env:USERPROFILE; local = $env:LOCALAPPDATA; roaming = $env:APPDATA; desktop = [Environment]::GetFolderPath('Desktop') }
$own = [string]($tasks | Where-Object { $_.TaskName -eq 'Northstar Gateway' } | Select-Object -First 1).Principal.UserId; if (-not $own) { $own = $For }
if ($own) { try { $who = Get-Person $own } catch { Write-Output "note: no folders found for $own, so this account's are used" } }
$ocCfg = Join-Path $who.profile '.config\opencode'
# OpenCode 2's system settings. OpenCode only reads them from %ProgramData%\opencode (that is why they can't live in
# the Northstar folder) and Northstar locks the folder to administrators so no project can override them.
$ocSys = "$env:ProgramData\opencode"
function Test-OcHas([string]$d) {   # did Northstar write here?
    return ((Test-Path -LiteralPath "$d\northstar-rules.md") -or [bool]@(Get-ChildItem -LiteralPath "$d\plugins" -Filter 'northstar-*.js' -ErrorAction SilentlyContinue).Count -or
        ((Test-Path -LiteralPath "$d\AGENTS.md") -and [bool](Select-String -LiteralPath "$d\AGENTS.md" -Pattern '^# Northstar Code rules' -Quiet)) -or
        [bool]@("$d\opencode.json", "$d\opencode.jsonc" | Where-Object { (Test-Path -LiteralPath $_) -and (Select-String -LiteralPath $_ -Pattern '"northstar"\s*:' -Quiet) }).Count)   # for a file that isn't there Select-String writes an error, whatever -ErrorAction says
}
$ocDirs = @(@($ocCfg, $ocSys) | Where-Object { Test-OcHas $_ })
$setup = "$($who.local)\Northstar\Setup"   # what the install line downloaded (get.ps1)
$window = "$($who.local)\Northstar\Window"   # the profile of Northstar's own window: its cache and its sign-in on this PC. No browser uses it
$e2e = Join-Path $env:TEMP 'northstar-e2e'   # the page tests' browser kit (tests\run.ps1)
$ocData = Join-Path $who.profile '.local\share\opencode'   # Code's chat history when the agent runs as you, together with that of an OpenCode of your own: never deleted
# The voice engine (Chatterbox) downloaded its model into the user's Hugging Face cache, which other programs share. It is
# Northstar's download when its voice engine is here; it goes with the models.
$hf = if ($env:HF_HOME -and $who.me) { "$env:HF_HOME\hub" } else { Join-Path $who.profile '.cache\huggingface\hub' }
$hfOurs = @(Get-ChildItem -LiteralPath $hf -Directory -Filter 'models--ResembleAI--chatterbox*' -ErrorAction SilentlyContinue | ForEach-Object { $_.FullName })
$hfKnown = [bool]($eng -and (Test-Path -LiteralPath "$eng\audio\voice"))
# Desktop / Start menu shortcuts into Northstar: the launcher's (they start NorthstarLauncher.pyw), the installer's
# (Explorer opening the page at 127.0.0.1:1240) and any that point
# into the engine folder. Shortcuts to your files stay, unless the files are deleted (checked at the end).
$sh = New-Object -ComObject WScript.Shell
$lnkDirs = $who.desktop, [Environment]::GetFolderPath('CommonDesktopDirectory'), "$($who.roaming)\Microsoft\Windows\Start Menu\Programs", "$env:ProgramData\Microsoft\Windows\Start Menu\Programs"
function Get-NsLinks([string[]]$into) {
    @(foreach ($d in $lnkDirs) { Get-ChildItem -LiteralPath $d -Filter *.lnk -ErrorAction SilentlyContinue | Where-Object {
        $l = $sh.CreateShortcut($_.FullName); $tp = [string]$l.TargetPath
        $l.Arguments -like '*NorthstarLauncher.pyw*' -or ($l.TargetPath -like '*\explorer.exe' -and $l.Arguments -like '*127.0.0.1:1240*') -or @($into | Where-Object { $_ -and ($tp -eq $_ -or $tp -like "$_\*") }).Count } })
}
$lnks = Get-NsLinks @($eng, $NorthstarRoot)
$ts = "${env:ProgramFiles}\Tailscale\tailscale.exe"
$tsStatus = if (Test-Path $ts) { (& $ts serve status 2>$null | Out-String) } else { '' }
$serve = @(); if ($tsStatus -match '127\.0\.0\.1:1240') { $serve += 443 }; if ($tsStatus -match '127\.0\.0\.1:4097|127\.0\.0\.1:4096') { $serve += 8443 }
$agentExists = [bool](Get-LocalUser $AgentUser -ErrorAction SilentlyContinue)
$others = @(if ($eng) { Get-ChildItem -LiteralPath $eng -Force -ErrorAction SilentlyContinue | Where-Object { -not (Test-Ours $_.Name) } | ForEach-Object { $_.FullName } })
if ($DeleteMyFiles) { $DeleteModels = $true }
# Nothing says "removed" that was never found: no folder of Northstar's, and no note of one. What it had set up in Windows can be there all the same.
$found = [bool]($eng -or $note)
$traces = [bool]($tasks.Count -or $fw.Count -or $agentExists -or $serve.Count -or $lnks.Count -or $ocDirs.Count -or (Test-Here $setup) -or (Test-Here $window))
$elsewhere = if ($told) { '' } else { ' If Northstar is installed in another folder, run the uninstaller with -Root and its Engine folder.' }
# What lies in the engine folder and is yours goes into $keep, under these names. (A removal that stopped half way has moved it already.)
$KeptNames = [ordered]@{ 'voices-kept' = 'The voices you cloned'; 'code-skills-kept' = 'Your own Code skills'; 'agent-profile-kept.md' = 'Your profile for Code''s agent'; 'code-chats-kept' = 'Your chats with Code'; 'models-kept' = 'Your models' }
# From, to (in $keep).
$move = @(if ($eng) {
    @("$eng\audio\voices", 'voices-kept'),
    @("$eng\config\skills", 'code-skills-kept'),
    @("$eng\config\agent-profile.md", 'agent-profile-kept.md'),
    @("$eng\agent\home\data\opencode", 'code-chats-kept')
})
$moveModels = @(if ($eng) {
    @("$eng\models", 'models-kept'),
    @("$eng\image-models", 'models-kept\image-models'),
    @("$eng\audio\ace-step\checkpoints", 'models-kept\music'),
    @("$eng\audio\voice\models", 'models-kept\voice')
})

function Show($label, $items) { Write-Output ("  {0,-17} {1}" -f $label, $(if (@($items | Where-Object { $_ }).Count) { (@($items | Where-Object { $_ }) -join ', ') } else { 'none' })) }
Write-Output 'Northstar uninstall: plan'
Show 'scheduled tasks' ($tasks.TaskName)
Show 'agent user' $(if ($agentExists) { "$AgentUser (+ its profile, rights$(if ($sb) { ", $(@($sb['denied']).Count) folder denies, $(@($sb['granted']).Count) extra folders" }))" })
Show 'tailscale serve' ($serve | ForEach-Object { "https port $_" })
Show 'firewall rules' ($fw.DisplayName)
Show 'engine folder' (@($eng | Where-Object { $_ -and (Test-Path -LiteralPath $_) }) + @($link | Where-Object { $_ } | ForEach-Object { "the link $_" }))
Show 'OpenCode config' @($ocDirs | ForEach-Object { "Northstar's part of $_" })
Show 'its own window' (@($window) | Where-Object { Test-Path -LiteralPath $_ })
Show 'install files' (@($setup) | Where-Object { Test-Path -LiteralPath $_ })
Show 'test kit' (@($e2e) | Where-Object { Test-Path -LiteralPath $_ })
Show 'shortcuts' ($lnks.FullName)
if ($others.Count) { Show 'left where it is' $others }
if ($alone.Count) { Show 'left alone' @($alone | ForEach-Object { "$_ (a whole drive, or not on a drive of this PC)" }) }
$stays = @(if ($DeleteMyFiles) { $paths.code } else { $mine; $move | Where-Object { Test-Path -LiteralPath $_[0] } | ForEach-Object { "$keep\$($_[1])" } }) + @(if (-not $DeleteModels) { "models in $keep\models-kept"; $hfOurs } elseif (-not $hfKnown) { $hfOurs }) + @($ocData | Where-Object { Test-Path -LiteralPath $_ })
if ($DeleteMyFiles) { Write-Output "  YOUR FILES, DELETED PERMANENTLY: what the gallery lists in $($paths.studio), chats and memory in $($paths.chats), the store in $($paths.data), models, cloned voices, Code skills and profile, Code chat history. Other files in those folders are kept." }
elseif ($DeleteModels) { Write-Output '  YOUR MODELS ARE DELETED PERMANENTLY' }
Write-Output "  your files are KEPT: $(if ($stays.Count) { $stays -join ', ' } else { 'none' })"

if (-not $found) { Write-Output "No Northstar folder was found on this PC.$elsewhere" }

if ($Plan) { Write-Output 'Nothing changed (plan only).'; exit 0 }
if (-not ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    Tell ([ordered]@{ end = 'no'; why = 'Uninstalling requires administrator permission. Nothing was changed.' })
    Write-Output 'Nothing changed. Removing needs an administrator PowerShell (the plan above does not).'; exit 1
}
if (-not $Yes) {
    if (-not [Environment]::UserInteractive -or [Console]::IsInputRedirected) { Write-Output 'Nothing changed. Run again with -Yes to remove it.'; exit 0 }
    if ((Read-Host 'Type REMOVE to uninstall Northstar (anything else cancels)') -cne 'REMOVE') { Write-Output 'Cancelled. Nothing changed.'; exit 0 }
    if (-not $DeleteMyFiles -and (Read-Host 'Also delete your files permanently (gallery, chats, memory, models, cloned voices, Code skills and Code chats)? Code projects and files that Northstar did not create are kept. Type DELETE, or press Enter to keep everything') -ceq 'DELETE') { $DeleteMyFiles = $true; $DeleteModels = $true }
}
Write-Output 'Removing Northstar. This can take minutes: it is done when it says so here. Stopped before that? Run it again.'
$log = Join-Path $env:TEMP "northstar-uninstall-$(Get-Date -Format yyyyMMdd-HHmmss).log"
Start-Transcript -LiteralPath $log | Out-Null

# What must never go, whatever a setting says: Windows' own folders, the accounts', and yours.
foreach ($d in @($env:SystemRoot, $env:ProgramFiles, ${env:ProgramFiles(x86)}, $env:ProgramData, "$env:SystemDrive\Users", $env:PUBLIC, $env:USERPROFILE, $env:LOCALAPPDATA, $env:APPDATA, $env:TEMP, $who.profile, $who.local, $who.roaming, $who.desktop, $ocData) + @('MyDocuments', 'MyPictures', 'MyMusic', 'MyVideos', 'DesktopDirectory' | ForEach-Object { [Environment]::GetFolderPath($_) })) { Hold-On $d; $f = Get-Full $d; if ($f) { [void]$Fixed.Add($f) } }
foreach ($d in $others) { Hold-On $d }
if (-not $DeleteMyFiles) { foreach ($d in $mine) { Hold-On $d }; foreach ($x in $move) { Hold-On $x[0] } }
if (-not $DeleteModels) { foreach ($x in $moveModels) { Hold-On $x[0] }; foreach ($d in $hfOurs) { Hold-On $d } }

$hasAgent = $agentExists -or $sb
$steps = @(
    @('stop', 'Stopping Northstar and its engines'),
    @('start', 'Removing the start with Windows, shortcuts and remote access'),
    @('keep', 'Moving your files out of the program folder'),
    @('files', 'Deleting the program, engines and settings'),
    @('models', 'Deleting your models'),
    @('mine', 'Deleting your files'),
    @('agent', 'Removing the Windows account of Code''s agent (can take several minutes)'),
    @('look', 'Checking for remaining items')
) | Where-Object { switch ($_[0]) { 'keep' { -not $DeleteMyFiles } 'models' { [bool]$DeleteModels } 'mine' { [bool]$DeleteMyFiles } 'agent' { $hasAgent } default { $true } } }
if ($found) { Save-Note $NorthstarRoot $at $paths $sb }
Tell ([ordered]@{ plan = @($steps | ForEach-Object { [ordered]@{ key = $_[0]; text = $_[1] } }) })

# Stop everything first, so no file is held open.
Begin 'stop'
foreach ($x in $tasks) { Stop-ScheduledTask -TaskName $x.TaskName -ErrorAction SilentlyContinue }
$under = @($eng, $NorthstarRoot) | Where-Object { $_ }
foreach ($n in 'opencode', 'llama-server', 'sd-server') { Get-OwnProcess $n | Stop-Process -Force -ErrorAction SilentlyContinue }
Get-Process northstar-gate -ErrorAction SilentlyContinue | Stop-Process -Force
Get-CimInstance Win32_Process -Filter "Name='python.exe' OR Name='pythonw.exe' OR Name='uv.exe' OR Name='powershell.exe' OR Name='ffmpeg.exe' OR Name='curl.exe' OR Name='bun.exe' OR Name='northstar.exe' OR Name='northstar-try.exe'" |
    Where-Object { $p = $_; $p.ProcessId -ne $PID -and $p.CommandLine -notlike '*northstar-uninstall-run-*' -and @($under | Where-Object { $p.ExecutablePath -like "$_\*" -or $p.CommandLine -like "*$_\*" }).Count } |
    ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue; Write-Output "stopped $($_.Name) $($_.ProcessId)" }
# The pages of its own window are drawn by Windows' WebView2: only those with that profile are Northstar's.
Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object { ([string]$_.CommandLine).IndexOf($window, [StringComparison]::OrdinalIgnoreCase) -ge 0 } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
Finish 'stop'

Begin 'start'
foreach ($x in $tasks) { Unregister-ScheduledTask -TaskName $x.TaskName -Confirm:$false -ErrorAction SilentlyContinue; Write-Output "removed task $($x.TaskName)" }
& netsh http delete urlacl url=http://+:1240/ 2>$null | Out-Null   # tools\setup-no-admin.ps1's reservation, if any
foreach ($port in $serve) { & $ts serve "--https=$port" off 2>$null | Out-Null; Write-Output "removed tailscale serve :$port" }
foreach ($r in $fw) { Remove-NetFirewallRule -Name $r.Name; Write-Output "removed firewall rule $($r.DisplayName)" }
foreach ($x in $lnks) { Allow $x.FullName; Remove-Ours $x.FullName }
Finish 'start'

# Northstar's own skills and copies of yours are in OpenCode's folders: their names, before the originals move.
$skills = @(if ($eng) { Get-ChildItem -LiteralPath "$eng\skills" -Filter '*.md' -File -ErrorAction SilentlyContinue | ForEach-Object { $_.BaseName }; Get-ChildItem -LiteralPath "$eng\config\skills" -Directory -ErrorAction SilentlyContinue | ForEach-Object { $_.Name } })
if (-not $DeleteMyFiles) {
    Begin 'keep'
    foreach ($x in $move) { Keep-It $x[0] "$keep\$($x[1])" $KeptNames[$x[1]] }
    if ($eng -and (Test-Folder "$eng\mesh") -and (Test-Here "$eng\config\mesh-models.json")) { Keep-It "$eng\config\mesh-models.json" "$eng\mesh\mesh-models.json" '' }   # how your own 3D models are set up: with them
    if (-not $DeleteModels) {
        foreach ($x in $moveModels) { Keep-It $x[0] "$keep\$($x[1])" '' }
        if (Test-Folder "$keep\models-kept") { Note-Kept 'Your models' "$keep\models-kept" }
        foreach ($d in $hfOurs) { Note-Kept 'The model of the Voice feature, in a folder that other AI programs share' $d }
    }
    Finish 'keep'
}

# Files. The engine folder goes piece by piece: what isn't Northstar's stays in it, and only an empty folder is removed itself.
Begin 'files'
foreach ($d in $ocDirs) { Clear-OpenCode $d $skills }
if ((Test-Path -LiteralPath $ocSys) -and $ocDirs -contains $ocSys) { & icacls.exe $ocSys /reset /T /C /Q 2>$null | Out-Null }   # not Northstar's any more: normal rights again
foreach ($d in $e2e, $setup, $window) { Allow $d; Remove-Ours $d }
Remove-Empty (Split-Path $setup)
if ($link) { Allow $link; if (Test-Link $link) { Remove-Ours $link } }
if ($eng) {
    Write-Output "deleting $eng..."
    $models = @($moveModels | ForEach-Object { $_[0] }) + "$eng\uninstalling.txt"
    try { [IO.File]::WriteAllText("$eng\uninstalling.txt", 'Northstar is being removed from this folder. If this is still here, something was in use: run the uninstaller again.') } catch {}
    foreach ($x in @(Get-ChildItem -LiteralPath $eng -Force -ErrorAction SilentlyContinue | Where-Object { (Test-Ours $_.Name) -and $models -notcontains $_.FullName })) { Allow $x.FullName; Remove-Ours $x.FullName }
}
Finish 'files'
if ($DeleteModels) {
    Begin 'models'
    foreach ($d in @("$eng\models", "$eng\image-models") + @(if ($hfKnown) { $hfOurs })) {
        if (-not $eng -or -not (Test-Here $d)) { continue }
        if (Test-Link $d) { Note-Kept 'Your models, in a folder of your own that Northstar only had a link to' ([string]@((Get-Item -LiteralPath $d -Force).Target)[0]) }
        Allow $d; Remove-Ours $d
    }
    if (-not $hfKnown) { foreach ($d in $hfOurs) { Note-Kept 'A voice model that other AI programs may use too' $d } }
    Finish 'models'
}
if ($DeleteMyFiles) {
    Begin 'mine'
    $three = @(foreach ($x in @('studio', 'Studio'), @('chats', 'Chats'), @('data', 'Data')) { $d = Get-Full $paths[$x[0]]; if ($mine -contains $d) { , @($x[0], $d, $x[1]) } })
    foreach ($x in $three) { Remove-Known $x[0] $x[1] $x[2] }
    foreach ($x in $three) { Show-Rest $x[0] $x[1] $x[2] $mine }
    Finish 'mine'
}
if ($eng) {
    if (-not @(Get-ChildItem -LiteralPath $eng -Force -ErrorAction SilentlyContinue | Where-Object { (Test-Ours $_.Name) -and $_.Name -ne 'uninstalling.txt' }).Count) { Allow "$eng\uninstalling.txt"; Remove-Ours "$eng\uninstalling.txt" }
    Remove-Empty $eng
}

# The agent user. Its entries first: without the account nothing says any more whose they are. Last of all, so that a removal
# that stopped half way still knows that there is one.
if ($hasAgent) {
    Begin 'agent'
    $u = Get-LocalUser $AgentUser -ErrorAction SilentlyContinue
    # Without the account its number comes from a file, which somebody may have changed: a number that belongs to an account is not the agent's.
    $sid = if ($u) { $u.SID.Value } else { [string]$sb['sid'] }
    if (-not $u -and $sid) { try { [void](New-Object Security.Principal.SecurityIdentifier($sid)).Translate([Security.Principal.NTAccount]); Write-Output "note: $sid belongs to another account, so its rules are left alone"; $sid = '' } catch {} }
    if ($sid -match '^S-1-5-21-[\d-]+$') { foreach ($d in (Get-AgentPlaces $sb (@($eng, $home2) + $mine + $alone))) { Clear-Agent $d $sid } }
    # What the set-up had locked gets the usual Windows permissions again, and nothing else does: a folder of Code or Studio can hold years of
    # other things with rules of their own.
    $owner = if ($sb -and $sb.ContainsKey('ownerSid') -and $sb['ownerSid']) { [string]$sb['ownerSid'] } else { [string]$who.sid }
    foreach ($d in @(@($home2) + $mine | Where-Object { $_ } | Select-Object -Unique)) { if ((Test-Folder $d) -and (Test-Locked $d $owner $sid)) { Open-Locked $d } }
    foreach ($n in $KeptNames.Keys) { Open-Moved "$keep\$n" }
    if ($u) {
        Add-Lsa; [void][NsLsa]::Set($sid, 'SeBatchLogonRight', $false)
        Get-CimInstance Win32_UserProfile | Where-Object SID -eq $sid | Remove-CimInstance -ErrorAction SilentlyContinue   # its profile folder
        Remove-LocalUser -SID $sid
        Write-Output "removed user $AgentUser"
    }
    Remove-ItemProperty -Path 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon\SpecialAccounts\UserList' -Name $AgentUser -ErrorAction SilentlyContinue
    Finish 'agent'
}

Begin 'look'
foreach ($d in $mine) { Remove-Empty $d }
if ($home2 -and (Split-Path $home2 -Leaf) -eq 'Northstar') { Remove-Empty $home2 }
# Shortcuts to your files, where those are gone.
if ($DeleteMyFiles) { foreach ($x in Get-NsLinks (@($home2) + $mine)) { if (-not (Test-Path -LiteralPath $sh.CreateShortcut($x.FullName).TargetPath)) { Allow $x.FullName; Remove-Ours $x.FullName } } }

# Check: anything still here is listed, so nothing is left behind silently.
foreach ($x in @(Get-ScheduledTask -ErrorAction SilentlyContinue | Where-Object { $_.TaskName -like 'Northstar*' })) { Leave-Behind "the task $($x.TaskName)" 'Windows would not remove it' }
if (Get-LocalUser $AgentUser -ErrorAction SilentlyContinue) { Leave-Behind "the Windows account $AgentUser" 'Windows would not remove it' }
foreach ($x in @(Get-NetFirewallRule -DisplayName 'Northstar*' -ErrorAction SilentlyContinue)) { Leave-Behind "the firewall rule $($x.DisplayName)" 'Windows would not remove it' }
if (Test-Path $ts) { $st = (& $ts serve status 2>$null | Out-String); if ($st -match '127\.0\.0\.1:(1240|4096|4097)') { Leave-Behind 'Northstar''s address in Tailscale' 'Tailscale would not remove it' } }
if ($odd) { Leave-Behind $odd 'it has no gateway.ps1, so it does not look like Northstar''s and was left alone' $odd }
$still = @($link, $setup, $window, $e2e) + @(if ($eng) { Get-ChildItem -LiteralPath $eng -Force -ErrorAction SilentlyContinue | Where-Object { (Test-Ours $_.Name) -and $_.Name -ne 'uninstalling.txt' } | ForEach-Object { $_.FullName } })
foreach ($p in $still) { if ($p -and (Test-Here $p) -and -not @($Left | Where-Object { $_.path -and (Test-In $_.path $p) }).Count) { Leave-Behind $p 'it is still there' $p } }
# What stays, by name and place.
foreach ($x in @($paths.studio, 'Pictures, videos, speech and music'), @($paths.chats, 'Your chats'), @($paths.data, 'The store behind your chats and gallery'), @($paths.code, 'Your Code projects'), @("$($paths.data)-try", 'A trial copy of your data'), @($ocData, 'Chats of OpenCode, the program behind Code, from your own account')) { if (Test-Folder $x[0]) { Note-Kept $x[1] $x[0] } }
foreach ($n in $KeptNames.Keys) { if (Test-Here "$keep\$n") { Note-Kept $KeptNames[$n] "$keep\$n" } }
if (-not $eng -and -not $odd -and (Test-Folder $NorthstarRoot)) { $others += $NorthstarRoot }   # what Northstar was in, with only somebody else's files left
foreach ($p in $others) { if (Test-Here $p) { Note-Kept 'Not created by Northstar' $p } }
Finish 'look'

if ($Left.Count) { Write-Output "NOT fully removed (a file may be in use; restart the PC and run this again): $(@($Left | ForEach-Object { "$($_.what) ($($_.why))" }) -join '; ')" }
elseif ($found) { Write-Output "Northstar is removed. Log: $log" }
elseif ($traces) { Write-Output "No Northstar folder was found on this PC. What Northstar had set up in Windows was removed.$elsewhere Log: $log" }
else { Write-Output "No Northstar was found on this PC, so nothing was removed.$elsewhere Log: $log" }
if ($Kept.Count) { Write-Output 'Still here, because it is yours:'; foreach ($x in $Kept) { Write-Output "  $($x.name): $($x.path)" } }
if ($Left.Count) { Write-Output "log: $log" }
if ($found -and -not $Left.Count) { Clear-Note $NorthstarRoot }   # last: until here a run that stops is carried on by the next
Tell ([ordered]@{ end = $(if ($Left.Count) { 'part' } else { 'good' }); found = $found; kept = @($Kept.ToArray()); left = @($Left.ToArray()); home = $(if ($home2 -and (Test-Path -LiteralPath $home2)) { [string]$home2 } else { '' }); log = $log })
Stop-Transcript | Out-Null
exit $(if ($Left.Count) { 1 } else { 0 })
