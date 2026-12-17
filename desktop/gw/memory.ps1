# Memory shared by Chat and Code: notes to keep across chats. Stored on the host PC in <Chats>\memory.json.
# Chat adds them to every answer's system prompt (memPrompt in web/chat.js); Code gets them in its house rules
# (mode.ps1 Sync-AgentRules, rewritten after every change here).
#   GET  /gw/memory                       {enabled, auto, items: [{id, text, at, from}]}
#   POST /gw/memory/add     {text}        -> {item, enabled, auto, items}   (an identical note is not added twice)
#   POST /gw/memory/delete  {ids}         -> {enabled, auto, items}
#   POST /gw/memory/enabled {on}          -> ...   (off = keep the notes, don't use them)
#   POST /gw/memory/auto    {on}          -> ...   (on = the models save notes by themselves; Code's agent may call
#                                                  /gw/memory/add only while this and 'enabled' are on, see gateway.ps1)
# Dot-sourced by gateway.ps1; uses its $Chats, $Json, $Utf8, Send-Json, Read-Json, Log.

$MemoryFile = "$Chats\memory.json"
$MemoryMaxItems = 200      # hard limits, checked here (not only in the page)
$MemoryMaxChars = 1000

function Memory-Load {
    $d = $null
    if (Test-Path -LiteralPath $MemoryFile) { try { $d = $Json.DeserializeObject([IO.File]::ReadAllText($MemoryFile, $Utf8)) } catch { Log "memory: unreadable $MemoryFile ($($_.Exception.Message))" } }
    $items = New-Object System.Collections.ArrayList
    $enabled = $true; $auto = $true
    if ($d) {
        if ($d.ContainsKey('enabled')) { $enabled = [bool]$d['enabled'] }
        if ($d.ContainsKey('auto')) { $auto = [bool]$d['auto'] }
        foreach ($it in @($d['items'])) {
            if ($it -and $it['id'] -and $it['text']) { [void]$items.Add([ordered]@{ id = [string]$it['id']; text = [string]$it['text']; at = [long]$it['at']; from = [string]$it['from'] }) }
        }
    }
    return @{ enabled = $enabled; auto = $auto; items = $items }
}
function Memory-Save($mem) {
    # Write to a temp file, then swap it in: a crash mid-write can't leave a half-written memory file.
    # [NullString]::Value, not $null: PowerShell turns $null into "" for a string argument, and Replace rejects "" as a backup path.
    $tmp = "$MemoryFile.tmp"
    [IO.File]::WriteAllText($tmp, $Json.Serialize([ordered]@{ enabled = [bool]$mem.enabled; auto = [bool]$mem.auto; items = $mem.items.ToArray() }), $Utf8)
    if (Test-Path -LiteralPath $MemoryFile) { [IO.File]::Replace($tmp, $MemoryFile, [NullString]::Value) } else { [IO.File]::Move($tmp, $MemoryFile) }
    # Code's agent reads memory from its house rules: rewrite them (OpenCode picks the file up from the next message).
    Start-Process -FilePath 'powershell.exe' -WindowStyle Hidden -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "$Root\mode.ps1", 'rules') | Out-Null
}
function Memory-Out($mem, $extra) {
    $o = [ordered]@{ enabled = [bool]$mem.enabled; auto = [bool]$mem.auto; items = $mem.items.ToArray() }
    if ($extra) { foreach ($k in $extra.Keys) { $o[$k] = $extra[$k] } }
    return $o
}

# The one request Code's agent (its own Windows user) may make: saving a note while the user lets the models do that.
function Test-AgentMemoryAdd($m, $path) {
    if ($m -ne 'POST' -or $path -ne '/gw/memory/add') { return $false }
    $mem = Memory-Load
    return ($mem.enabled -and $mem.auto)
}

function Handle-Memory($ctx, $m, $path, $fromAgent) {
    if ($path -ne '/gw/memory' -and $path -notlike '/gw/memory/*') { return $false }
    if ($m -eq 'GET' -and $path -eq '/gw/memory') { Send-Json $ctx 200 (Memory-Out (Memory-Load) $null); return $true }
    if ($m -ne 'POST') { Send-Json $ctx 405 @{ error = 'method' }; return $true }
    $data = Read-Json $ctx
    $mem = Memory-Load
    switch ($path) {
        '/gw/memory/add' {
            $text = ([string]$data['text']).Trim() -replace '\s+', ' '
            if (-not $text) { Send-Json $ctx 400 @{ error = 'Nothing to remember.' }; return $true }
            if ($text.Length -gt $MemoryMaxChars) { Send-Json $ctx 400 @{ error = "A memory can be at most $MemoryMaxChars characters." }; return $true }
            foreach ($it in $mem.items) { if ([string]::Equals($it.text, $text, [StringComparison]::OrdinalIgnoreCase)) { Send-Json $ctx 200 (Memory-Out $mem @{ item = $it }); return $true } }
            if ($mem.items.Count -ge $MemoryMaxItems) { Send-Json $ctx 400 @{ error = "Memory is full ($MemoryMaxItems notes). Delete some first." }; return $true }
            $from = if ($fromAgent) { 'code' } else { ([string]$data['from']) -replace '[^a-z]', '' }
            # The agent's tool marks its notes; with the agent running as the user (no wall), this is the switch's check.
            if ($from -eq 'code' -and -not ($mem.enabled -and $mem.auto)) { Send-Json $ctx 403 @{ error = 'Saving memories automatically is off.' }; return $true }
            $item = [ordered]@{ id = 'm_' + [Guid]::NewGuid().ToString('N').Substring(0, 12); text = $text; at = [long]([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()); from = $from }
            [void]$mem.items.Add($item)
            Memory-Save $mem
            Send-Json $ctx 200 (Memory-Out $mem @{ item = $item }); return $true
        }
        '/gw/memory/delete' {
            $ids = @{}; foreach ($i in @($data['ids'])) { $ids[[string]$i] = $true }
            for ($k = $mem.items.Count - 1; $k -ge 0; $k--) { if ($ids.ContainsKey([string]$mem.items[$k].id)) { $mem.items.RemoveAt($k) } }
            Memory-Save $mem
            Send-Json $ctx 200 (Memory-Out $mem $null); return $true
        }
        '/gw/memory/enabled' {
            $mem.enabled = [bool]$data['on']
            Memory-Save $mem
            Send-Json $ctx 200 (Memory-Out $mem $null); return $true
        }
        '/gw/memory/auto' {
            $mem.auto = [bool]$data['on']
            Memory-Save $mem
            Send-Json $ctx 200 (Memory-Out $mem $null); return $true
        }
    }
    Send-Json $ctx 404 @{ error = 'not found' }; return $true
}
