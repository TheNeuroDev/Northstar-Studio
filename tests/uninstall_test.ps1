# The uninstaller's own functions (desktop\tools\uninstall.ps1) and its window's (uninstall-window.ps1), on made-up folders in %TEMP%.
# No administrator, nothing of Northstar is touched. A whole removal: tests\manage_uninstall_test.ps1, on GitHub only.
#   powershell -File tests\uninstall_test.ps1
$script:bad = 0
function Check($ok, $what, $got = '') { if ($ok) { "  ok   $what" } else { "  FAIL $what   $got"; $script:bad++ } }
$repo = Split-Path -Parent $PSScriptRoot; $file = "$repo\desktop\tools\uninstall.ps1"; $src = [IO.File]::ReadAllText($file)
. $file; . "$repo\desktop\tools\uninstall-window.ps1"; $ErrorActionPreference = 'Continue'   # as in the script itself
$tmp = Join-Path ([IO.Path]::GetFullPath($env:TEMP)) "ns-un-$([guid]::NewGuid().ToString('N').Substring(0, 8))"; $tmp = Get-Full $tmp; $eng = "$tmp\Northstar\Engine"
function Put($rel, $text = 'x') { $f = Join-Path $tmp $rel; New-Item -ItemType Directory -Force (Split-Path $f) | Out-Null; [IO.File]::WriteAllText($f, $text, $Utf8); return $f }
function Text($rel) { $f = Join-Path $tmp $rel; if (Test-Path -LiteralPath $f) { [IO.File]::ReadAllText($f) } else { '(not there)' } }
function Again { $Allowed.Clear(); $Hold.Clear(); $Kept.Clear(); $Left.Clear() }
function Junction($at, $to) { & cmd.exe /d /c mklink /J "`"$at`"" "`"$to`"" | Out-Null }
try {
    '== nothing but what is on the list'
    [void](Put 'Northstar\Engine\llama.cpp\a.dll'); [void](Put 'Northstar\Studio\mine.png'); [void](Put 'else\b.txt')
    Again; Remove-Ours "$eng\llama.cpp"; Check ((Test-Path "$eng\llama.cpp\a.dll") -and $Left.Count -eq 1) 'what is not on the list stays, and it says so' ($Left | ConvertTo-Json -Compress)
    Again; Allow "$eng\llama.cpp"; Remove-Ours "$eng\llama.cpp"; Check (-not (Test-Path "$eng\llama.cpp") -and -not $Left.Count) 'what is on it goes'
    foreach ($p in '', '\', '\Engine', 'Engine', '.', '..', 'C:', 'C:\', 'C:/', 'D:\.', "$($env:SystemDrive)\Windows\..", '\\server\share\x', '*', "$nothing\llama.cpp") {
        Again; Allow $p; Check (-not $Allowed.Count) "'$p' can't get on the list (an empty variable leaves such a path)" ($Allowed -join ', ')
    }
    Again; Allow "$eng\audio"; Remove-Ours "$eng\audio\..\..\Studio"; Check ((Text 'Northstar\Studio\mine.png') -eq 'x') 'a path that climbs out of it is another path'
    Again; Allow "$tmp\Northstar"; Hold-On "$tmp\Northstar\Studio"; Remove-Ours "$tmp\Northstar"; Check ((Text 'Northstar\Studio\mine.png') -eq 'x' -and $Left[0].why -match 'yours and still in it') 'a folder with something of yours in it stays, whatever the list says' ($Left | ConvertTo-Json -Compress)
    Again; Allow "$tmp\Northstar"; Hold-On "$tmp\Northstar\Stud"; Hold-On "$tmp\else"; Check ((Get-No "$tmp\Northstar") -eq '' -and (Get-No "$tmp\Northstar2") -ne '') 'a name that only begins the same is another one' (Get-No "$tmp\Northstar")

    '== links'
    [void](Put 'Northstar\Engine\sd\x.dll'); Junction "$eng\sd\out" "$tmp\else"; Junction "$eng\clip" "$tmp\else"; Junction "$tmp\far" "$tmp\else"
    Check ((Test-Link "$eng\clip") -and (Test-Link "$eng\sd\out") -and -not (Test-Link "$eng\sd")) 'links are known as links'
    Again; Allow "$eng\sd"; Allow "$eng\clip"; Allow "$tmp\far"; Remove-Ours "$eng\sd\out\b.txt"; Remove-Ours "$tmp\far\b.txt"; Check ((Text 'else\b.txt') -eq 'x' -and $Left.Count -eq 2) 'nothing is deleted behind a link' ($Left | ConvertTo-Json -Compress)
    $Left.Clear(); Remove-Ours "$eng\sd"; Remove-Ours "$eng\clip"; Check (-not (Test-Path "$eng\sd") -and -not (Test-Here "$eng\clip") -and (Text 'else\b.txt') -eq 'x' -and -not $Left.Count) 'a link goes as a link; what it leads to stays' ($Left | ConvertTo-Json -Compress)

    '== awkward files'
    $f = Put 'Northstar\Engine\cad\read only.txt'; [IO.File]::SetAttributes($f, 'ReadOnly'); [void](Put 'Northstar\Engine\cad\100% & more\[a] file.txt'); $f2 = Put 'Northstar\Engine\deploy.lock'; [IO.File]::SetAttributes($f2, 'ReadOnly, Hidden')
    $deep = "\\?\$eng\cad\$('d' * 100)\$('e' * 100)\$('f' * 100)"; & cmd.exe /d /c mkdir "`"$deep`"" 2>$null; & cmd.exe /d /c "echo x> `"$deep\x.txt`""
    Again; foreach ($n in 'cad', 'deploy.lock') { Allow "$eng\$n"; Remove-Ours "$eng\$n" }; Check (-not (Test-Path "$eng\cad") -and -not (Test-Path "$eng\deploy.lock") -and -not $Left.Count) 'read only, hidden, odd names, very long paths' ($Left | ConvertTo-Json -Compress)
    $f = Put 'Northstar\Engine\tools\uv\held.exe'; [void](Put 'Northstar\Engine\tools\other.txt'); $h = [IO.File]::Open($f, 'Open', 'Read', 'Read')
    try { Again; Allow "$eng\tools"; Remove-Ours "$eng\tools"; Check ($Left.Count -eq 1 -and $Left[0].path -eq $f -and $Left[0].why -match 'another program is still using it' -and -not (Test-Path "$eng\tools\other.txt")) 'a file in use: the rest goes, and it is named with the reason' ($Left | ConvertTo-Json -Compress) } finally { $h.Dispose() }
    Again; Remove-Empty "$eng\tools"; Check (Test-Path $f) 'only an empty folder goes with Remove-Empty'
    # One door: every delete in the script is in these two functions.
    $ast = [Management.Automation.Language.Parser]::ParseInput($src, [ref]$null, [ref]$null)
    $out = foreach ($x in $ast.FindAll({ param($x) $x -is [Management.Automation.Language.FunctionDefinitionAst] -and @('Remove-Ours', 'Remove-Empty') -contains $x.Name }, $true)) { $x.Extent.Text }
    $rest = $src; foreach ($t in $out) { $rest = $rest.Replace($t, '') }; $rest = ($rest -split "`n" | Where-Object { $_ -notmatch '^\s*#' }) -join "`n"
    Check (@($out).Count -eq 2 -and $rest -notmatch 'Remove-Item(?!Property)|rmdir|::Delete\(|\brd /s|\bdel ') 'every delete goes through Remove-Ours or Remove-Empty' ([regex]::Match($rest, '.*(Remove-Item(?!Property)|rmdir|::Delete\().*').Value)

    '== it reads Northstar''s folder and runs nothing in it (independent check, M4)'
    $run = @($ast.FindAll({ param($x) $x -is [Management.Automation.Language.CommandAst] -and $x.InvocationOperator -ne 'Unknown' -and $x.CommandElements[0].Extent.Text -notmatch '^(icacls\.exe|\$ts|netsh|\$drop|"\$env:SystemRoot\\System32\\cmd\.exe")$' }, $true) | ForEach-Object { $_.Extent.Text })
    Check (-not $run.Count) 'only Windows'' own programs and Tailscale are started, and no script' ($run -join ' | ')
    Check ($src -notmatch 'Import-Module|Invoke-Expression|\biex\b|\.ps1"?\s*\}' ) 'no other way to run one'
    $same = { param($other, $from) $t = [IO.File]::ReadAllText("$repo\desktop\tools\$other").Replace("`r`n", "`n"); $t = $t.Substring($t.IndexOf($from)).TrimEnd(); $src.Replace("`r`n", "`n").Contains($t) }
    Check ((& $same 'person.ps1' 'function Get-Person') -and (& $same 'agent-lsa.ps1' 'Add-Type -TypeDefinition')) 'its own copies of the helpers are the same as theirs'
    $w = Get-Person ''; Check ($w.sid -match '^S-1-5-' -and $w.profile) 'the helper works' ($w | ConvertTo-Json -Compress)

    '== where yours are (independent check, M1 and M3)'
    $r = "$tmp\p\Engine"; $p = Get-Places $r; Check ($p.code -eq "$tmp\p\Code" -and $p.studio -eq "$tmp\p\Studio" -and $p.chats -eq "$tmp\p\Chats" -and $p.data -eq "$tmp\p\Data") 'without paths.json: beside the engine folder, never another Northstar''s' ($p | ConvertTo-Json -Compress)
    $p = Get-Places 'Q:\AI'; Check ($p.code -eq 'Q:\Northstar\Code' -and $p.data -eq 'Q:\Northstar\Data') 'at the top of a drive: in Northstar there' ($p | ConvertTo-Json -Compress)
    [void](Put 'p\Engine\config\paths.json' '{"studio":" E:\\Pics ","chats":"F:\\Chats","code":""}'); $p = Get-Places $r; Check ($p.studio -eq 'E:\Pics' -and $p.data -eq 'F:\Northstar Data' -and $p.code -eq "$tmp\p\Code") 'with it: as it says' ($p | ConvertTo-Json -Compress)
    foreach ($t in '{ "code": "C:\\ns-end", broken', '', '[]', 'null', '"C:\\x"') { [void](Put 'p\Engine\config\paths.json' $t); Check ($null -eq (Get-Places $r @{ paths = @{ code = 'C:\x' } })) "it can't be read ($t): no guess" }
    [IO.File]::Delete("$r\config\paths.json"); $note = $Ser.DeserializeObject('{"engine":"x","paths":{"studio":"E:\\Pics","chats":"F:\\C","code":"G:\\C","data":"H:\\D"}}'); $p = Get-Places $r $note
    Check ($p.studio -eq 'E:\Pics' -and $p.data -eq 'H:\D' -and $p.code -eq 'G:\C') 'the file is gone half way: what was written down' ($p | ConvertTo-Json -Compress)
    $l = @(Get-AgentPlaces @{ denied = @("$env:SystemDrive\."); granted = @(@{ path = "$env:SystemDrive/" }); refused = @(); seen = @("$env:SystemDrive\x\..") } @("$tmp\p\..\p")); Check ($l -contains "$env:SystemDrive\" -and $l -contains "$tmp\p" -and -not @($l | Where-Object { $_ -match '\.$|/' }).Count) 'every way to write the top of a drive is the top of a drive' ($l -join ', ')

    '== only what the set-up has locked gets its usual rights again (independent check, M1)'
    $me = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value; $agentSid = 'S-1-5-21-1111111111-2222222222-3333333333-1098'
    function Ruled([string]$name, [string[]]$who, [switch]$Open) {
        $d = "$tmp\$name"; New-Item -ItemType Directory -Force $d | Out-Null; $a = New-Object Security.AccessControl.DirectorySecurity; if (-not $Open) { $a.SetAccessRuleProtection($true, $false) }
        foreach ($s in $who) { $sid, $type = $s -split '='; $a.AddAccessRule((New-Object Security.AccessControl.FileSystemAccessRule((New-Object Security.Principal.SecurityIdentifier($sid)), $(if ($type -eq 'read') { 'ReadAndExecute' } else { 'FullControl' }), 'ContainerInherit, ObjectInherit', 'None', $(if ($type -eq 'deny') { 'Deny' } else { 'Allow' })))) }
        [IO.Directory]::SetAccessControl($d, $a); return $d
    }
    $three = 'S-1-5-18', 'S-1-5-32-544', $me
    Check ((Test-Locked (Ruled 'l1' $three) $me) -and (Test-Locked (Ruled 'l2' ($three + "$agentSid=read")) $me $agentSid)) 'the set-up''s lock is known, with or without the agent''s rule'
    $no = @((Ruled 'n1' ($three + "$agentSid=read")), (Ruled 'n2' ($three + 'S-1-5-32-546=deny')), (Ruled 'n3' ($three + 'S-1-5-32-545=read')), (Ruled 'n4' @('S-1-5-18', $me)), (Ruled 'n5' $three -Open), "$env:SystemDrive\.", $env:SystemDrive, "$tmp\nowhere") | Where-Object { Test-Locked $_ $me }; Check (-not @($no).Count) 'rules of somebody''s own, and the top of a drive, are not it' ($no -join ', ')
    Again; $d = Ruled 'l3' $three; [void]$Fixed.Add($d); Check (-not (Test-Locked $d $me)) 'and never Windows'' or the account''s own folders'; Remove-Empty $d; Check (Test-Path $d) 'which stay when they are empty too'; $Fixed.Clear()
    $d = Ruled 'l4' $three; [IO.File]::WriteAllText("$d\own.txt", 'x'); $a = Get-Acl "$d\own.txt"; $a.AddAccessRule((New-Object Security.AccessControl.FileSystemAccessRule((New-Object Security.Principal.SecurityIdentifier('S-1-5-32-546')), 'Read', 'Deny'))); [IO.File]::SetAccessControl("$d\own.txt", $a)
    [void](Open-Locked $d); $a = Get-Acl $d; Check (-not $a.AreAccessRulesProtected -and -not @($a.Access | Where-Object { -not $_.IsInherited }).Count -and @((Get-Acl "$d\own.txt").Access | Where-Object { $_.AccessControlType -eq 'Deny' }).Count -eq 1) 'opened again it has the rules of the folder above, and a file in it keeps its own' (($a.Access | ForEach-Object { "$($_.IdentityReference) $($_.IsInherited)" }) -join ', ')

    '== "delete my files": what the lists know (independent check, M2)'
    $s = "$tmp\u\Studio"; foreach ($f in '2026-12\a.png', '2026-12\b.step', '2026-12\b.glb', '.thumbs\2026-12\a.png.jpg', '.trash\2026-12_old.png', '.trash\somebody.png', '2026-12\holiday.jpg', 'fresh.wav', 'my own.txt') { [void](Put "u\Studio\$f") }; Junction "$s\there" "$tmp\else"
    [void](Put 'u\Studio\gallery.jsonl' ('{"id":"1","file":"2026-12/a.png","thumb":".thumbs/2026-12/a.png.jpg"}' + "`r`nbroken {`r`n" + '{"id":"2","file":"2026-12/b.step","mesh":null,"files":{"glb":"2026-12/b.glb","step":"2026-12/b.step"}}' + "`r`n" + '{"id":"3","file":"../../else/b.txt","thumb":"C:/Windows/win.ini","mesh":"there/b.txt"}'))
    [void](Put 'u\Studio\gallery-new.jsonl' '{"id":"4","file":"fresh.wav"}'); [void](Put 'u\Studio\deleted.jsonl' '{"at":1,"entry":{"id":"5","file":"2026-12/old.png"},"moved":[{"rel":"2026-12/old.png","trash":"2026-12_old.png"},{"rel":"x","trash":"../my own.txt"}]}')
    Again; Remove-Known 'studio' $s 'Studio'; Show-Rest 'studio' $s 'Studio' @(); $l = @(Get-Files $s | ForEach-Object { $_.Substring($s.Length + 1) } | Sort-Object)
    Check (($l -join '|') -eq ((@('.trash\somebody.png', '2026-12\holiday.jpg', 'my own.txt', 'there') | Sort-Object) -join '|')) 'Studio: what the lists name goes, everything else stays, a link too' ($l -join ', ')
    Check ((Text 'else\b.txt') -eq 'x' -and -not $Left.Count -and -not (Test-Path "$s\.thumbs")) 'nothing outside it, nothing behind a link, and the empty folders are gone' ($Left | ConvertTo-Json -Compress)
    Check ($Kept.Count -eq 1 -and $Kept[0].path -eq $s -and $Kept[0].name -match '^4 files in the Studio folder that Northstar did not create') 'and the last words name what stayed' ($Kept | ConvertTo-Json -Compress)
    $f = Put 'u\Held\a.png'; [void](Put 'u\Held\b.png'); [void](Put 'u\Held\gallery.jsonl' ('{"file":"a.png"}' + "`n" + '{"file":"b.png"}')); $h = [IO.File]::Open($f, 'Open', 'Read', 'Read')
    try { Again; Remove-Known 'studio' "$tmp\u\Held" 'Studio'; Show-Rest 'studio' "$tmp\u\Held" 'Studio' @(); Check ($Left.Count -eq 1 -and $Left[0].path -eq $f -and -not $Kept.Count -and -not (Test-Path "$tmp\u\Held\b.png") -and (Test-Path "$tmp\u\Held\gallery.jsonl")) 'a picture in use: it is named, and the list that knows it stays for the next time' (($Left + $Kept) | ConvertTo-Json -Compress) } finally { $h.Dispose() }
    Again; Remove-Known 'studio' "$tmp\u\Held" 'Studio'; Check (-not (Test-Path "$tmp\u\Held") -and -not $Left.Count) 'and then both go'
    foreach ($f in @('c_made0001.json', '{"id":"c_made0001","messages":[]}'), @('c_letters.json', '{"to":"my aunt"}'), @('c_x.json', '{"id":"c_x"}'), @('memory.json', '{"enabled":true,"auto":true,"items":[]}'), @('.trash\c_gone0001.json', '{"messages":[],"id": "c_gone0001"}'), @('tax.json', '{}')) { [void](Put "u\Chats\$($f[0])" $f[1]) }
    Again; Remove-Known 'chats' "$tmp\u\Chats" 'Chats'; $l = @(Get-Files "$tmp\u\Chats" | ForEach-Object { Split-Path $_ -Leaf } | Sort-Object); Check (($l -join '|') -eq 'c_letters.json|c_x.json|tax.json') 'Chats: the chats and the notes' ($l -join ', ')
    $h = 'ab' + ('0' * 62); foreach ($f in 'northstar.db', 'northstar.db-wal', 'northstar.key', 'in-use', 'key-in-use', "attachments\ab\$h", 'backups\northstar-1767000000000.db', 'backups\northstar.key', 'northstar.damaged-1767000000000.db', 'northstar-newer-1767000000000.db', 'unreadable\0123456789ab-c_x.json', 'reports\import-1767000000000.txt', 'before\1767000000000\Chats\c_made0001.json', 'before\1767000000000-way-back\config\a.json') { [void](Put "u\Data\$f") }; $theirs = 'attachments\my.png', 'backups\phone.zip', 'before\old\a.txt', 'northstar map.pdf', 'notes.txt'; foreach ($f in $theirs) { [void](Put "u\Data\$f") }
    Again; Remove-Known 'data' "$tmp\u\Data" 'Data'; $l = @(Get-Files "$tmp\u\Data" | ForEach-Object { $_.Substring("$tmp\u\Data\".Length) } | Sort-Object); Check (($l -join '|') -eq (($theirs | Sort-Object) -join '|')) 'Data: the store''s own files' ($l -join ', ')
    [void](Put 'u\Chats2\c_made0001.json' '{"id":"c_made0001"}'); Again; Remove-Known 'chats' "$tmp\u\Chats2" 'Chats'; Show-Rest 'chats' "$tmp\u\Chats2" 'Chats' @(); Check (-not (Test-Path "$tmp\u\Chats2") -and -not $Kept.Count) 'with nothing else in it the folder is gone'

    '== the note of a removal that has begun (independent check, H4)'
    $NoteIn = 'CurrentUser'; $NoteKey = "SOFTWARE\ns-un-$(Get-Random)\Uninstall"; $p = [ordered]@{ code = 'C:\a b\Code'; studio = (Join-Path 'C:\a b' 'Studio'); chats = 'C:\a b\Chats'; data = 'C:\a b\Data' }
    Check (-not @(Get-Notes).Count) 'none at first'; Save-Note 'C:\a b\Engine' 'C:\a b\Engine' $p @{ sid = 'S-1-5-21-1'; denied = @('D:\'); granted = @(@{ path = 'E:\x'; write = $true }) }; Save-Note 'D:\Other\Engine' 'D:\Other\Engine' $p $null
    $n = @(Get-Notes | Where-Object { $_['engine'] -eq 'C:\a b\Engine' })[0]; Check (@(Get-Notes).Count -eq 2 -and $n['paths']['studio'] -eq 'C:\a b\Studio' -and $n['agent']['sid'] -eq 'S-1-5-21-1' -and @($n['agent']['granted'])[0]['path'] -eq 'E:\x' -and $n['agent'].ContainsKey('denied')) 'what was written down comes back whole, one for each folder' ($n | ConvertTo-Json -Compress -Depth 6)
    Clear-Note 'c:\A B\engine'; Check (@(Get-Notes).Count -eq 1) 'one is taken away'; Clear-Note 'D:\Other\Engine'; $k = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey((Split-Path $NoteKey)); Check (-not @(Get-Notes).Count -and -not $k) 'and with the last one the key is gone'

    '== what is yours is moved out (review problem 6)'
    [void](Put 'Northstar\Engine\audio\voices\me.wav' 'my voice'); [void](Put 'Northstar\Engine\config\skills\mine\SKILL.md' 'my skill'); [void](Put 'Northstar\Engine\config\agent-profile.md' 'about me')
    Again; foreach ($x in @('audio\voices', 'voices-kept'), @('config\skills', 'code-skills-kept'), @('config\agent-profile.md', 'agent-profile-kept.md')) { Hold-On "$eng\$($x[0])"; Keep-It "$eng\$($x[0])" "$tmp\Northstar\$($x[1])" "the $($x[1])" }
    Check ((Text 'Northstar\voices-kept\me.wav') -eq 'my voice' -and (Text 'Northstar\code-skills-kept\mine\SKILL.md') -eq 'my skill' -and (Text 'Northstar\agent-profile-kept.md') -eq 'about me' -and $Kept.Count -eq 3) 'cloned voices, your own Code skills and your profile, each named with its place' ($Kept | ConvertTo-Json -Compress)
    Allow "$eng\audio"; Remove-Ours "$eng\audio"; Check (-not (Test-Path "$eng\audio") -and -not $Left.Count) 'then the folder around them can go' ($Left | ConvertTo-Json -Compress)
    [void](Put 'Northstar\Engine\audio\voices\me.wav' 'a second one'); [void](Put 'Northstar\Engine\audio\voices\new.wav' 'new'); Again; Keep-It "$eng\audio\voices" "$tmp\Northstar\voices-kept" 'v'
    Check ((Text 'Northstar\voices-kept\me.wav') -eq 'my voice' -and (Text 'Northstar\voices-kept\me (2).wav') -eq 'a second one' -and (Text 'Northstar\voices-kept\new.wav') -eq 'new') 'nothing kept from an earlier time is written over' ((Get-ChildItem "$tmp\Northstar\voices-kept").Name -join ', ')
    New-Item -ItemType Directory -Force "$eng\audio\voices" | Out-Null; Again; Keep-It "$eng\audio\voices" "$tmp\Northstar\empty-kept" 'v'; Check (-not (Test-Path "$tmp\Northstar\empty-kept") -and -not $Kept.Count -and -not (Test-Path "$eng\audio\voices")) 'an empty folder isn''t kept'
    $f = Put 'Northstar\Engine\audio\voices\held.wav' 'held'; $h = [IO.File]::Open($f, 'Open', 'Read', 'Read')
    try { Again; Hold-On "$eng\audio\voices"; Keep-It "$eng\audio\voices" "$tmp\Northstar\stuck-kept" 'v'; Allow "$eng\audio"; Remove-Ours "$eng\audio"; Check ((Test-Path $f) -and $Left.Count -eq 2 -and $Left[0].why -match 'yours and could not be moved out' -and -not $Kept.Count) 'what can''t be moved stays, and the folder around it with it' ($Left | ConvertTo-Json -Compress) } finally { $h.Dispose() }

    '== OpenCode''s settings (review problem 366)'
    $rules = '["C:\\x\\opencode\\northstar-rules.md"]'; $dir = "$tmp\oc"; $d = $dir.Replace('\', '\\')
    $ours = "{`"`$schema`":`"https://opencode.ai/config.json`",`"update`":`"disable`",`"share`":`"disabled`",`"model`":`"northstar/a`",`"providers`":{`"northstar`":{`"name`":`"Northstar`"}},`"instructions`":$rules,`"skills`":[`"$d\\skills\\given`"],`"mcp`":{`"servers`":{`"github`":{`"url`":`"https://a.test`"}}},`"permissions`":[],`"policies`":[{`"action`":`"mcp.use`",`"resource`":`"*`",`"effect`":`"deny`"},{`"action`":`"mcp.use`",`"resource`":`"github`",`"effect`":`"allow`"}]}"
    foreach ($n in 'northstar-rules.md', 'northstar-loop.json', 'northstar-tools.json', 'plugins\northstar-loop.js', 'skills\given\SKILL.md', 'opencode.json.bak') { [void](Put "oc\$n" $ours) }; [void](Put 'oc\opencode.json' $ours)
    Again; Clear-OpenCode $dir @(); Check (-not (Test-Path $dir) -and -not $Left.Count) 'nothing but Northstar''s: the folder is gone' "$((Get-ChildItem $dir -Recurse -ErrorAction SilentlyContinue).FullName -join ', ') $($Left | ConvertTo-Json -Compress)"
    $mixed = $ours.Replace('"providers":{', '"theme":"mine","providers":{"local":{"name":"My own","settings":{"baseURL":"http://127.0.0.1:9/v1"}},').Replace('"servers":{', '"servers":{"notes":{"command":["npx","notes"]},').Replace('"instructions":[', '"instructions":["my-rules.md",').Replace('"skills":[', '"skills":["D:\\my skills\\one",')
    [void](Put 'oc\opencode.json' $mixed); foreach ($n in 'northstar-rules.md', 'plugins\northstar-loop.js', 'skills\given\SKILL.md') { [void](Put "oc\$n") }; $mine = 'agents\reviewer.md', 'commands\go.md', 'plugins\mine.js', 'skills\own\SKILL.md', 'AGENTS.md', 'my-rules.md'; foreach ($n in $mine) { [void](Put "oc\$n" "mine $n") }
    Again; Clear-OpenCode $dir @('given', '..', '', 'a\b'); $j = Text 'oc\opencode.json' | ConvertFrom-Json
    $gone = @($mine | Where-Object { (Text "oc\$_") -ne "mine $_" }); Check (-not $gone.Count) 'your own agents, commands, plugins, skills and rules stay' ($gone -join ', ')
    Check (-not (Test-Path "$dir\northstar-rules.md") -and -not (Test-Path "$dir\plugins\northstar-loop.js") -and -not (Test-Path "$dir\skills\given")) 'Northstar''s files between them are gone'
    Check ($j.theme -eq 'mine' -and $j.providers.local.settings.baseURL -eq 'http://127.0.0.1:9/v1' -and $j.mcp.servers.notes.command.Count -eq 2 -and "$($j.instructions)" -eq 'my-rules.md' -and "$($j.skills)" -eq 'D:\my skills\one') 'your settings in the shared file stay' (Text 'oc\opencode.json')
    Check ((Text 'oc\opencode.json') -notmatch 'northstar|github|policies|permissions|"share"') 'and none of Northstar''s is left in it' (Text 'oc\opencode.json')
    Check ($Kept.Count -eq 1 -and $Kept[0].path -eq $dir) 'the last words name that folder'
    Remove-Item $dir -Recurse -Force; [void](Put 'oc\opencode.json' $ours); [void](Put 'oc\opencode.json.bak' '{"theme":"from before"}'); Again; Clear-OpenCode $dir @(); Check ((Text 'oc\opencode.json') -eq '{"theme":"from before"}') 'settings from before Northstar are put back' (Text 'oc\opencode.json')
    [void](Put 'oc\opencode.json' '{"theme":"mine"}'); [void](Put 'oc\AGENTS.md' "# Northstar Code rules`nold"); Again; Clear-OpenCode $dir @(); Check ((Text 'oc\opencode.json') -eq '{"theme":"mine"}' -and -not (Test-Path "$dir\AGENTS.md")) 'a file without Northstar in it is not even written again'
    [void](Put 'oc\opencode.jsonc' "{ // mine`n `"northstar`": 1,,}"); Again; Clear-OpenCode $dir @(); Check ($Left.Count -eq 1 -and (Text 'oc\opencode.jsonc') -match ',,') 'one that can''t be read stays as it is, and it says so' ($Left | ConvertTo-Json -Compress)

    '== the agent''s rules on the drives without the list of them (review problem 210)'
    $l = @(Get-AgentPlaces $null @("$tmp\Northstar", '', $null, "$tmp\nowhere")); $top = @(Get-ChildItem "$env:SystemDrive\" -Directory -Force | Where-Object { -not $_.LinkType })[0].FullName
    Check ($l -contains "$env:SystemDrive\" -and $l -contains $top -and $l -contains "$env:SystemDrive\Users\Public" -and $l -contains "$tmp\Northstar" -and $l -notcontains "$tmp\nowhere") 'every drive, the folders at its top and Public are looked at' ($l -join ', ')
    $sid = 'S-1-5-21-1111111111-2222222222-3333333333-1099'; $d = "$tmp\ruled"; New-Item -ItemType Directory $d | Out-Null; $x = Get-Acl $d   # the account is gone, so icacls would not take its number
    $x.AddAccessRule((New-Object Security.AccessControl.FileSystemAccessRule((New-Object Security.Principal.SecurityIdentifier($sid)), 'FullControl', 'ContainerInherit, ObjectInherit', 'None', 'Deny'))); [IO.Directory]::SetAccessControl($d, $x)
    $was = (Get-Acl $d).Access.Count; Check (Test-AgentEntry $d $sid) 'a rule is found'; Again; Clear-Agent $d $sid; Check (-not (Test-AgentEntry $d $sid) -and (Get-Acl $d).Access.Count -eq $was - 1 -and -not $Left.Count) 'and taken away, the others stay' ($Left | ConvertTo-Json -Compress)

    '== the window'
    $r = Read-State "{`"plan`":[{`"key`":`"stop`",`"text`":`"It stops`"},{`"key`":`"files`",`"text`":`"Files`"}]}`n{`"step`":`"stop`",`"is`":`"done`"}`nnot json`n{`"step`":`"files`",`"is`":`"now`"}`n{`"end`":`"go"
    Check ($r.plan.Count -eq 2 -and $r.is['stop'] -eq 'done' -and $r.is['files'] -eq 'now' -and -not $r.end) 'it reads what is there so far; a half written line waits'
    $State = "$tmp\state.jsonl"; $Left.Clear(); $Kept.Clear(); [void](Note-Kept 'Your chats' 'C:\a b\Chats'); [void](Note-Kept 'Again' 'c:\A B\chats'); Begin 'files'; Leave-Behind 'C:\x' 'another program is still using it' 'C:\x'; Finish 'files'; Tell ([ordered]@{ end = 'part'; kept = @($Kept.ToArray()); left = @($Left.ToArray()); home = 'C:\a b'; log = 'l' })
    $r = Read-State (Read-Open $State); Check ($r.is['files'] -eq 'part' -and @($r.end.kept).Count -eq 1 -and @($r.end.left)[0].why -eq 'another program is still using it' -and $r.end.home -eq 'C:\a b') 'what the uninstaller writes is what the window reads' ([IO.File]::ReadAllText($State)); $State = ''
    foreach ($at in 'ask', 'no', 'run', 'good', 'part', 'stopped') { $w = Get-Words $at $r.end $false ''; if (-not $w.title -or -not $w.text -or "$($w.title) $($w.text)" -cmatch 'REMOVE|plan|\.ps1') { Check $false "words for $at" "$($w.title) $($w.text)" } }
    Check ((Get-Words 'good' $r.end $false '').title -eq 'Northstar is uninstalled') 'it ends with "Northstar is uninstalled" (review problem 364)'
    Check ((Get-Words 'good' ('{"end":"good","found":false,"kept":[]}' | ConvertFrom-Json) $false '').title -eq 'No Northstar was found') 'but not when there was none (independent check, H4)'
    Check ((Get-Left 8 $false) -eq 'Uninstalling starts in 8 seconds. Your files and models are kept.' -and (Get-Left 1 $true) -match 'in 1 second\. Models are deleted permanently' -and (Get-Words 'wait' $null $true '').title) 'it counts down, and says what goes (independent check, M5)'
    Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase
    $x = [regex]::Match([IO.File]::ReadAllText("$repo\desktop\tools\uninstall-window.ps1"), "(?s)\`$xaml = @'\r?\n(.*?)\r?\n'@").Groups[1].Value
    if ([Threading.Thread]::CurrentThread.ApartmentState -eq 'STA') { $v = [Windows.Markup.XamlReader]::Parse($x); Check (@('title', 'text', 'steps', 'list', 'buttons', 'again', 'cancel', 'files', 'shut' | Where-Object { -not $v.FindName($_) }).Count -eq 0) 'the window can be made, with all its parts' } else { '  skip the window itself: this thread can''t have one' }
} catch { "  FAIL it stopped: $_ $($_.ScriptStackTrace)"; $script:bad++ }
finally { & "$env:SystemRoot\System32\cmd.exe" /d /c rmdir /s /q "`"\\?\$tmp`"" 2>$null }
if ($bad) { "$bad failed"; exit 1 }
'all ok'
exit 0
