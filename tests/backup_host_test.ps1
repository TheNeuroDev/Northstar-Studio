# The copy to a second computer (scripts\extras\backup-host.ps1): what its listing takes along from a made-up Northstar, and what
# it makes of it. No other computer, nothing is fetched.   powershell -File tests\backup_host_test.ps1
$ErrorActionPreference = 'Stop'
$script:bad = 0
function Say($ok, $what, $got = '') { if ($ok) { "  ok   $what" } else { "  FAIL $what   $got"; $script:bad++ } }
$repo = Split-Path -Parent $PSScriptRoot; $file = "$repo\scripts\extras\backup-host.ps1"; $u8 = New-Object Text.UTF8Encoding $false
$ast = [Management.Automation.Language.Parser]::ParseFile($file, [ref]$null, [ref]$null)
foreach ($n in 'Read-List', 'Get-Changes') { . ([scriptblock]::Create($ast.Find({ param($x) $x -is [Management.Automation.Language.FunctionDefinitionAst] -and $x.Name -eq $n }.GetNewClosure(), $true).Extent.Text)) }
$listing = [regex]::Match([IO.File]::ReadAllText($file), "(?s)\`$remote = @'\r?\n(.*?)\r?\n'@").Groups[1].Value
$tmp = Join-Path $env:TEMP "ns-copy-$([guid]::NewGuid().ToString('N').Substring(0, 8))"; $src = "$tmp\Northstar"; $me = "$tmp\me"
function Put($rel, $text = 'x', $at = $src) { $f = Join-Path $at $rel; New-Item -ItemType Directory -Force (Split-Path $f) | Out-Null; [IO.File]::WriteAllText($f, $text, $u8) }
function Look {   # runs the listing as the other computer would, with a made-up user folder
    $enc = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($listing.Replace('__SRC__', $src)))
    $was = $env:USERPROFILE; $env:USERPROFILE = $me; $ErrorActionPreference = 'Continue'   # as the script itself
    try { $o = (& powershell -NoProfile -EncodedCommand $enc 2>$null) -join '' } finally { $env:USERPROFILE = $was }
    return (Read-List ([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($o))))
}
try {
    $yes = 'Studio\2026\a.png', 'Chats\c_1.json', 'Data\copies\day.db', 'Code\demo\main.py', 'Engine\VERSION', 'Engine\config\northstar.json', 'Engine\config\skills\mine\SKILL.md', 'Engine\config\agent-profile.md', 'Engine\energy\ledger.json', 'Engine\audio\voices\mine.wav', 'Engine\mesh\own\northstar_mesh.py', 'Engine\agent\home\data\opencode\opencode.db', 'Engine\agent\home\data\opencode\storage\session\s.json'
    $no = 'Engine\agent\run.json', 'Engine\agent\home\data\opencode\auth.json', 'Engine\agent\home\data\opencode\log\x.log', 'Engine\secrets\github-token.txt', 'Engine\clip\.venv\x.py', 'Engine\clip\app.py', 'Engine\cad\.venv\x.py', 'Engine\search\tor\state', 'Engine\search\.venv\x.py', 'Engine\tools\python\python.exe', 'Engine\llama.cpp\llama-server.exe', 'Engine\models\a.gguf', 'Engine\mesh\own\.venv\x.py', 'Engine\mesh\own\weights.safetensors', 'Engine\new-part\big.dll',
        'Code\demo\.venv\Lib\x.py', 'Code\demo\__pycache__\x.pyc', 'Code\demo\.env', 'Code\demo\.env.local', 'Code\demo\secrets\k.txt', 'Data\northstar.db', 'Data\northstar.db-wal', 'Data\in-use'
    foreach ($f in $yes + $no) { Put $f }
    Put '.local\share\opencode\opencode.db' 'db' $me; Put '.local\share\opencode\auth.json' 'key' $me
    $l = Look; $have = @($l.now.Keys)
    $miss = @($yes | Where-Object { $have -notcontains $_ }); Say (-not $miss.Count) 'what nobody can download again comes along' ($miss -join ', ')
    $keys = @($no | Where-Object { $_ -match 'run\.json|auth\.json|secrets|\.env' -and $have -contains $_ }); Say (-not $keys.Count) 'no file with keys or passwords in it (review problem 45)' ($keys -join ', ')
    $more = @($no | Where-Object { $have -contains $_ }); Say (-not $more.Count) 'no programs, Python environments or models, also of parts that come later (review problems 80 and 376)' ($more -join ', ')
    Say ($have -contains 'Code-chats\opencode.db' -and $have -notcontains 'Code-chats\auth.json' -and $l.from -eq "$me\.local\share\opencode") 'Code''s chats come along on a computer without the agent''s own account (review problem 376)' "$($l.from) $($have -join ', ')"
    Say (-not $l.busy.Count) 'nothing is open' ($l.busy -join ', ')
    $old = @{}; foreach ($k in $have) { $old[$k] = $l.now[$k] }; $cur = "$tmp\current"; foreach ($k in $have) { Put $k 'x' $cur }
    $c = Get-Changes $l $old $cur; Say (-not $c.changed.Count -and -not $c.deleted.Count) 'the same again: nothing to fetch' ($c.changed -join ', ')

    # Code is running: its database is open, and changes while it is copied.
    $db = "$src\Engine\agent\home\data\opencode\opencode.db"; $h = [IO.File]::Open($db, 'Open', 'ReadWrite', 'ReadWrite')
    try {
        $w = New-Object IO.StreamWriter $h; $w.Write('something new'); $w.Flush()
        $l = Look; Say ($l.busy.Count -eq 1 -and @($l.now.Keys) -notcontains 'Engine\agent\home\data\opencode\opencode.db') 'an open database is not copied' ($l.busy -join ', ')
        $c = Get-Changes $l $old $cur; Say (-not $c.changed.Count -and -not $c.deleted.Count -and $l.now['Engine\agent\home\data\opencode\opencode.db'] -eq $old['Engine\agent\home\data\opencode\opencode.db']) 'and its last whole copy stays' "$($c.changed -join ', ') / $($c.deleted -join ', ')"
    } finally { $h.Dispose() }
    Remove-Item "$src\Studio\2026\a.png"; $l = Look; $c = Get-Changes $l $old $cur
    Say ("$($c.deleted)" -eq 'Studio\2026\a.png' -and "$($c.changed)" -eq 'Engine\agent\home\data\opencode\opencode.db') 'closed again it is fetched, and what was deleted there is noticed' "$($c.changed -join ', ') / $($c.deleted -join ', ')"
    $long = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($listing)).Length; Say ($long -lt 7900) 'the listing fits on a command line of the other computer' $long
} finally { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }
if ($bad) { "$bad failed"; exit 1 }
'all ok'
