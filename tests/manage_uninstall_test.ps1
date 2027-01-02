# Uninstalling Northstar for real, and then a look at what is left. A made-up one on GitHub's throwaway machine: its task, shortcuts,
# firewall rule, the agent's account and its rules, chats, creations, cloned voices, models, an OpenCode setup of your own, and
# files of somebody else planted between them. What is yours has to be there byte for byte, what is Northstar's gone, and what is
# somebody else's untouched. Five times: from the page with its window; with the models; with everything of yours; with the engine folder
# gone; with a file in use. Then what an independent check had found (H3, H4, M1 to M5): each was seen to go wrong here first.
#   powershell -File tests\manage_uninstall_test.ps1 -Exe <northstar.exe>     (-Pictures <folder>: how the window looked)
param([string]$Exe = $env:NORTHSTAR_TEST_DOOR, [string]$StandIn = $env:NORTHSTAR_TEST_STANDIN, [string]$Pictures = $env:NORTHSTAR_TEST_PICTURES)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { 'SKIP: it installs and removes a Northstar, with a Windows account and rules on every drive, so it runs only on GitHub'; exit 3 }
. (Join-Path $PSScriptRoot 'stand_ins.ps1')
$script:bad = 0
function Say($ok, $what, $got = '') { if ($ok) { "  ok   $what" } else { "  FAIL $what   $got"; $script:bad++ } }
$repo = Split-Path -Parent $PSScriptRoot; $u8 = New-Object Text.UTF8Encoding $false; $b = 'http://127.0.0.1:1240'
$top = 'C:\ns-end'; $dir = "$top\Northstar"; $root = "$dir\Engine"; $me = $env:USERPROFILE; $oc = "$me\.config\opencode"; $sys = "$env:ProgramData\opencode"
$hub = "$me\.cache\huggingface\hub"; $desk = [Environment]::GetFolderPath('Desktop'); $menu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs"
function Put($f, $text) { New-Item -ItemType Directory -Force (Split-Path $f) | Out-Null; [IO.File]::WriteAllText($f, $text, $u8) }
function Link($f, $to, $with = '') { $x = (New-Object -ComObject WScript.Shell).CreateShortcut($f); $x.TargetPath = $to; $x.Arguments = $with; $x.Save() }
function Until([scriptblock]$ok, [int]$sec = 60) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.Elapsed.TotalSeconds -lt $sec) { if (& $ok) { return $true }; Start-Sleep -Milliseconds 250 }; return $false }
# What the page sends along with the second press: the word it has just been given.
function Word { try { [string](Get-It '/api/v1/manage/uninstall' | ConvertFrom-Json).word } catch { '' } }
function Get-It($p) { try { return (New-Object Net.WebClient).DownloadString("$b$p") } catch { return "error: $_" } }
function Post-It($p, $t) { $w = New-Object Net.WebClient; $w.Encoding = $u8; $w.Headers['Origin'] = $b; $w.Headers['Content-Type'] = 'application/json'; try { return $w.UploadString("$b$p", $t) } catch { $r = $_.Exception.GetBaseException().Response; if ($r) { return 'error: ' + (New-Object IO.StreamReader $r.GetResponseStream()).ReadToEnd() }; return "error: $_" } }
function Hash($f) { if (Test-Path -LiteralPath $f) { (Get-FileHash -LiteralPath $f).Hash } else { 'gone' } }

# Yours, and where each has to be afterwards. Somebody else's: exactly where it was.
$mine = [ordered]@{
    "$dir\Studio\2026\picture.png" = "$dir\Studio\2026\picture.png"; "$dir\Studio\gallery.jsonl" = "$dir\Studio\gallery.jsonl"; "$dir\Chats\c_made0001.json" = "$dir\Chats\c_made0001.json"; "$dir\Code\demo\main.py" = "$dir\Code\demo\main.py"
    "$root\audio\voices\Me [1].wav" = "$dir\voices-kept\Me [1].wav"; "$root\config\skills\mine\SKILL.md" = "$dir\code-skills-kept\mine\SKILL.md"; "$root\config\agent-profile.md" = "$dir\agent-profile-kept.md"; "$root\agent\home\data\opencode\opencode.db" = "$dir\code-chats-kept\opencode.db"
}
$models = [ordered]@{ "$root\models\chat.gguf" = "$dir\models-kept\chat.gguf"; "$root\models\mine\own.gguf" = "$dir\models-kept\mine\own.gguf"; "$root\image-models\fast.gguf" = "$dir\models-kept\image-models\fast.gguf"; "$root\audio\ace-step\checkpoints\a\m.safetensors" = "$dir\models-kept\music\a\m.safetensors"; "$root\audio\voice\models\v\t3.safetensors" = "$dir\models-kept\voice\v\t3.safetensors"; "$hub\models--ResembleAI--chatterbox\blobs\x" = "$hub\models--ResembleAI--chatterbox\blobs\x" }
$theirs = "$root\my own notes.txt", "$root\mesh\own model\northstar_mesh.py", "$dir\not northstar.txt", "$top\beside\deep\file.txt", "$oc\agents\reviewer.md", "$oc\plugins\mine.js", "$sys\somebody.json", "$me\.local\share\opencode\opencode.db", "$hub\models--somebody--else\blobs\y", "$env:TEMP\northstar-notes.txt", "$env:LOCALAPPDATA\Northstar notes\a.txt", 'C:\Northstar-not\Engine\models\x.gguf'
$window = "$env:LOCALAPPDATA\Northstar\Window"   # the profile of its own window
$links = "$desk\Northstar.lnk", "$menu\Northstar.lnk"; $theirLinks = "$desk\My own.lnk", "$desk\Other Northstar.lnk"
$who = (Get-LocalUser $env:USERNAME).SID.Value

function Make([switch]$Agent) {
    Get-ChildItem $top -Force -ErrorAction SilentlyContinue | ForEach-Object { & cmd.exe /d /c rmdir /s /q "`"$($_.FullName)`"" }
    New-Item -ItemType Directory -Force $dir, "$dir\Studio\.trash" | Out-Null; Copy-Item (Join-Path $repo 'desktop') $root -Recurse; Copy-Item $Exe "$root\northstar.exe"; Get-ChildItem "$root\config" -Filter *.json | Remove-Item
    Put-StandIns $root $StandIn; Put "$root\config\paths.json" (@{ code = "$dir\Code"; studio = "$dir\Studio"; chats = "$dir\Chats" } | ConvertTo-Json)
    foreach ($f in @($mine.Keys) + @($models.Keys) + $theirs) { Put $f "made up: $f $(Get-Random)" }
    Put "$dir\Chats\c_made0001.json" '{"id":"c_made0001","title":"One","updated":5,"messages":[{"id":"a","role":"user","text":"hello"}]}'; Put "$dir\Studio\gallery.jsonl" ('{"id":"up-1","job":null,"kind":"image","file":"2026/picture.png","thumb":"2026/picture.png","created":1767000000000}' + "`r`n")
    Put "$root\secrets\github-token.txt" 'made-up'; Put "$root\northstar.old-20260101120000.exe" 'old'; Put "$root\llama.cpp.before\llama-server.exe" 'old'; Put "$root\before\gateway.ps1" '# the version before'; Put "$root\THIRD-PARTY-NOTICES.md" 'licenses'; Put "$root\sd-vulkan\sd-server.exe" 'old'; Put "$root\config\mesh-models.json" '{"models":[]}'
    Put "$window\EBWebView\Default\Network\Cookies" 'made up'; Put "$window\EBWebView\Default\Cache\f_0001" 'made up'
    # A link from inside to somebody else's folder: nothing behind it may go.
    & cmd.exe /d /c mklink /J "`"$root\tools\there`"" "`"$top\beside`"" | Out-Null
    Put "$oc\opencode.json" ('{"theme":"mine","provider":{"local":{"name":"My own"},"northstar":{"name":"Northstar"}},"model":"northstar/x"}'); Put "$oc\northstar-rules.md" 'old rules'; Put "$oc\plugins\northstar-loop.js" '// ours'
    Put "$sys\opencode.json" "{`"update`":`"disable`",`"providers`":{`"northstar`":{}},`"instructions`":[`"$($sys.Replace('\', '\\'))\\northstar-rules.md`"]}"; Put "$sys\northstar-rules.md" 'rules'; Put "$sys\plugins\northstar-notify.js" '// ours'
    Link $links[0] "$env:WINDIR\explorer.exe" "$b/"; Link $links[1] "$env:WINDIR\explorer.exe" "$b/"; Link $theirLinks[0] "$env:WINDIR\notepad.exe"; Link $theirLinks[1] "$env:WINDIR\explorer.exe" 'https://other.example.test/'
    New-NetFirewallRule -DisplayName 'Northstar made up' -Direction Inbound -Action Block -Protocol TCP -LocalPort 45999 | Out-Null; New-NetFirewallRule -DisplayName 'Somebody else''s' -Direction Inbound -Action Block -Protocol TCP -LocalPort 45998 | Out-Null
    $a = New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File $root\gateway.ps1"
    Register-ScheduledTask -TaskName 'Northstar Gateway' -Action $a -Principal (New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType S4U -RunLevel Highest) | Out-Null
    Register-ScheduledTask -TaskName 'Somebody else''s Northstar' -Action $a -Principal (New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType S4U) | Out-Null
    if ($Agent) { Make-Agent }
    $script:was = @{}; foreach ($f in @($mine.Keys) + @($models.Keys) + $theirs) { $script:was[$f] = Hash $f }
}
# The agent's account and some of its rules, as tools\setup-agent-user.ps1 makes them (the whole wall: agent_wall_test.ps1).
# (Its number is not in $agent: Make has a switch of that name, and here that one would be read.)
function Make-Agent {
    $pw = ConvertTo-SecureString "Aa1!$([guid]::NewGuid())" -AsPlainText -Force; New-LocalUser NorthstarAgent -Password $pw | Out-Null; $script:agentSid = (Get-LocalUser NorthstarAgent).SID.Value
    New-Item -ItemType Directory -Force 'C:\Other stuff\deep' | Out-Null
    & icacls.exe $dir /inheritance:r /grant:r '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' "*${who}:(OI)(CI)F" /Q | Out-Null
    & icacls.exe "$dir\Code" /grant "*${agentSid}:(OI)(CI)(IO)M" "*${agentSid}:RX" /Q | Out-Null
    foreach ($d in 'C:\Other stuff', "$env:SystemDrive\Users\Public") { & icacls.exe $d /deny "*${agentSid}:(OI)(CI)F" /Q | Out-Null }
    $x = Get-Acl 'C:\'; if (@($x.Access | Where-Object { $_.IsInherited }).Count) { $x.SetAccessRuleProtection($true, $true) }   # see the set-up: icacls would drop entries that call themselves inherited
    $x.AddAccessRule((New-Object Security.AccessControl.FileSystemAccessRule((New-Object Security.Principal.SecurityIdentifier($agentSid)), 'WriteData, AppendData', 'None', 'None', 'Deny'))); [IO.Directory]::SetAccessControl('C:\', $x)
    Put "$root\config\agent-sandbox.json" (@{ user = 'NorthstarAgent'; sid = $agentSid; ownerSid = $who; denied = @('C:\', 'C:\Other stuff', "$env:SystemDrive\Users\Public"); granted = @(); refused = @(); seen = @() } | ConvertTo-Json)
}
function Ruled { @(foreach ($d in 'C:\', 'C:\Other stuff', "$env:SystemDrive\Users\Public", $dir, "$dir\Code", "$dir\Code\demo", "$dir\voices-kept") { if ((Test-Path -LiteralPath $d) -and @((Get-Acl -LiteralPath $d).GetAccessRules($true, $true, [Security.Principal.SecurityIdentifier]) | Where-Object { $_.IdentityReference.Value -eq $agentSid }).Count) { $d } }) }
# What is left, looked at with other eyes than the uninstaller's own.
function Look($name, [switch]$Deleted, [switch]$Gone, [string[]]$But = @()) {
    if ($Gone) {   # the Code projects stay: nothing says which of them Northstar made
        $code = "$dir\Code\demo\main.py"; $l = @(@($mine.Keys) + @($mine.Values) + @("$dir\Studio", "$dir\Chats", "$dir\Data") | Where-Object { $_ -ne $code -and (Test-Path -LiteralPath $_) }) + @(Get-ChildItem $dir -Filter '*-kept*' | ForEach-Object { $_.FullName }); Say (-not $l.Count) "$name everything of yours that Northstar made is deleted, as asked" ($l -join '; ')
        Say ((Hash $code) -eq $was[$code] -and @($end.kept | Where-Object { $_.path -eq "$dir\Code" }).Count -eq 1) "$name the Code projects are there, and named" ($end.kept | ConvertTo-Json -Compress)
    }
    else { $l = @(foreach ($f in $mine.Keys) { if ((Hash $mine[$f]) -ne $was[$f]) { "$($mine[$f]): $(Hash $mine[$f])" } }); Say (-not $l.Count) "$name what is yours is there, byte for byte" ($l -join '; ') }
    if ($Deleted) { $l = @(foreach ($f in $models.Keys) { if ((Test-Path -LiteralPath $f) -or (Test-Path -LiteralPath $models[$f])) { $f } }); Say (-not $l.Count -and -not (Test-Path "$dir\models-kept")) "$name the models are deleted, as asked" ($l -join '; ') }
    else { $l = @(foreach ($f in $models.Keys) { if ((Hash $models[$f]) -ne $was[$f]) { "$($models[$f]): $(Hash $models[$f])" } }); Say (-not $l.Count) "$name the models are there, byte for byte" ($l -join '; ') }
    $l = @(foreach ($f in $theirs) { if ((Hash $f) -ne $was[$f]) { $f } }) + @($theirLinks | Where-Object { -not (Test-Path -LiteralPath $_) }); Say (-not $l.Count) "$name what is somebody else's is where it was, untouched" ($l -join '; ')
    $in = @(Get-ChildItem $root -Force -Recurse -File -ErrorAction SilentlyContinue | ForEach-Object { $_.FullName } | Where-Object { $theirs -notcontains $_ -and $_ -ne "$root\mesh\mesh-models.json" -and (-not $But.Count -or $_ -ne "$root\uninstalling.txt") -and $But -notcontains $_ }); Say (-not $in.Count) "$name nothing of Northstar's is left in its folder" ($in[0..9] -join '; ')
    $x = @(Get-ScheduledTask 'Northstar*' -ErrorAction SilentlyContinue).Count + @(Get-ScheduledTask 'At the desk*' -ErrorAction SilentlyContinue).Count + @(Get-NetFirewallRule -DisplayName 'Northstar*' -ErrorAction SilentlyContinue).Count + @($links | Where-Object { Test-Path $_ }).Count + @(Get-Process northstar, llama-server, sd-server -ErrorAction SilentlyContinue).Count
    Say ($x -eq 0) "$name no task, firewall rule, shortcut or program of it either" $x
    Say (-not (Test-Path -LiteralPath $window)) "$name the profile of its own window is gone" (@(Get-ChildItem -LiteralPath $window -Recurse -Force -ErrorAction SilentlyContinue | ForEach-Object { $_.FullName })[0..4] -join '; ')
    Say ((Get-ScheduledTask 'Somebody else''s Northstar' -ErrorAction SilentlyContinue) -and (Get-NetFirewallRule -DisplayName 'Somebody else''s' -ErrorAction SilentlyContinue)) "$name somebody else's task and firewall rule stay"
    $j = [IO.File]::ReadAllText("$oc\opencode.json"); Say ($j -match '"theme":\s*"mine"' -and $j -match 'My own' -and $j -notmatch 'northstar' -and -not (Test-Path "$oc\northstar-rules.md") -and -not (Test-Path "$oc\plugins\northstar-loop.js") -and -not (Test-Path "$sys\opencode.json") -and -not (Test-Path "$sys\plugins")) "$name only Northstar's part of OpenCode's settings is gone" $j
}
function Clean { foreach ($n in 'Somebody else''s Northstar', 'Northstar Gateway') { Unregister-ScheduledTask $n -Confirm:$false -ErrorAction SilentlyContinue }; Remove-NetFirewallRule -DisplayName 'Somebody else''s' -ErrorAction SilentlyContinue; Remove-Item -LiteralPath $theirLinks -ErrorAction SilentlyContinue }
function Run-It([string[]]$more) {
    $c = Join-Path $env:TEMP "ns-end-$(Get-Random)"; New-Item -ItemType Directory $c | Out-Null; Copy-Item "$repo\desktop\tools\uninstall.ps1" $c; $script:lines = "$c\state.jsonl"
    $ErrorActionPreference = 'Continue'; $script:out = (& powershell -NoProfile -ExecutionPolicy Bypass -File "$c\uninstall.ps1" -Root $root -State $lines @more 2>&1 | Out-String); $script:code = $LASTEXITCODE; Write-Host $out
    $script:end = @($(if (Test-Path $lines) { [IO.File]::ReadAllLines($lines) }) | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object { $_.end })[0]
}
# The uninstaller, stopped dead as soon as it begins a step: its window closed, or the PC switched off.
function Stop-At([string]$step, [string[]]$more) {
    $c = Join-Path $env:TEMP "ns-end-$(Get-Random)"; New-Item -ItemType Directory $c | Out-Null; Copy-Item "$repo\desktop\tools\uninstall.ps1" $c; $f = "$c\state.jsonl"
    $p = Start-Process powershell.exe "-NoProfile -ExecutionPolicy Bypass -File $c\uninstall.ps1 -Root $root -State $f $more" -PassThru -WindowStyle Hidden
    $there = Until { (Test-Path $f) -and (Get-Content $f -Raw) -match ('"step":"' + $step + '","is":"now"') } 300
    & cmd.exe /d /c "taskkill /PID $($p.Id) /T /F >nul 2>&1"; if (-not $p.WaitForExit(20000)) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }; return $there   # through cmd: a child that ended a moment ago is an error here
}
# As Uninstall.cmd does it: the repo's own, which has to find Northstar by itself.
function Run-Repo([string[]]$more) { $ErrorActionPreference = 'Continue'; $script:out = (& powershell -NoProfile -ExecutionPolicy Bypass -File "$repo\desktop\tools\uninstall.ps1" @more 2>&1 | Out-String); $script:code = $LASTEXITCODE; $script:end = $null; Write-Host $out; $ErrorActionPreference = 'Stop' }
# The whole of Northstar, answering at its address, with the new Settings or today's.
function Up([switch]$Old) { foreach ($w in 'new', 'data-new', 'engines-new', 'downloads-new', 'frame-new', $(if ($Old) { 'manage-old' } else { 'manage-new' })) { $ErrorActionPreference = 'Continue'; $o = (& powershell -NoProfile -ExecutionPolicy Bypass -File "$repo\scripts\engine-room.ps1" $w -Root $root 2>&1 | Out-String).Trim() -replace '\s+', ' '; $ErrorActionPreference = 'Stop'; "       ${w}: $o" } }
function There { (Test-Path "$root\gateway.ps1") -and (Test-Path "$root\models\chat.gguf") -and [bool](Get-ScheduledTask 'Northstar Gateway' -ErrorAction SilentlyContinue) -and (Get-It '/gw/status') -notmatch '^error' }
# ---- the window, read and pressed as a screen reader does it ----
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing, System.Windows.Forms
$A = [Windows.Automation.AutomationElement]
function Win { $A::RootElement.FindFirst('Children', (New-Object Windows.Automation.PropertyCondition($A::NameProperty, 'Northstar'))) }
function Words($w) { if ($w) { @($w.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name; try { $_.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).Current.Value } catch {} }) -join ' | ' } else { '' } }
function Press-It($w, $name) { $x = $w.FindFirst('Descendants', (New-Object Windows.Automation.PropertyCondition($A::NameProperty, $name))); if (-not $x) { return $false }; $x.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke(); return $true }
function Picture($name) { if (-not $Pictures) { return }; try { New-Item -ItemType Directory -Force $Pictures | Out-Null; $s = [Windows.Forms.SystemInformation]::VirtualScreen; $m = New-Object Drawing.Bitmap $s.Width, $s.Height; $g = [Drawing.Graphics]::FromImage($m); $g.CopyFromScreen(0, 0, 0, 0, $m.Size); $m.Save("$Pictures\$name.png"); $g.Dispose(); $m.Dispose() } catch { "  no picture: $_" } }

try {
    "`n== from the page, with its window"
    Make; Up
    foreach ($f in "$dir\Studio\gallery.jsonl", "$dir\Chats\c_made0001.json") { $was[$f] = Hash $f }   # the store keeps them current
    $l = Get-It '/api/v1/manage/uninstall' | ConvertFrom-Json; $keys = @($l.stays | ForEach-Object { $_.key })
    Say ($l.can -and @('studio', 'chats', 'code', 'code-chats', 'voices', 'skills', 'profile', 'others' | Where-Object { $keys -notcontains $_ }).Count -eq 0) 'the page''s lists name what is there' ($keys -join ', ')
    Say (@($l.removed | ForEach-Object { $_.key }) -contains 'window') 'and the profile of its own window' (@($l.removed | ForEach-Object { $_.key }) -join ', ')
    "       needs permission: $($l.needs_admin); Windows asks (EnableLUA): $((Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System').EnableLUA); a desktop: $([Environment]::UserInteractive), session $((Get-Process -Id $PID).SessionId)"
    # The old address beside it (H3), and one request that nobody confirmed (M5). Each had removed everything, this one with the models.
    $r = Post-It '/gw/uninstall' '{"confirm":"REMOVE","deleteMyFiles":true}'; Say ($r -match 'new Settings') 'H3: the old address is closed while the new Settings is on, and says where it is' $r
    Say ((Get-It '/gw/uninstall') -match '"moved":true') 'H3: and today''s page is told so' (Get-It '/gw/uninstall')
    foreach ($t in '{"models":true}', '{"models":true,"word":"0123456789abcdef0123456789abcdef"}') { $r = Post-It '/api/v1/manage/uninstall' $t; Say ($r -match 'expired') 'M5: a request without the word is refused' $r }
    Start-Sleep 12; Say ((There) -and -not (Win)) 'H3, M5: and nothing has happened' (Words (Win))
    $r = Post-It '/api/v1/manage/uninstall' (@{ models = $true; word = (Word) } | ConvertTo-Json -Compress); "       $r"
    if ($r -match '"started":true') {   # somebody at the PC stops it
        $t = Words (Win); Picture 'uninstall-0'; Say ($t -match 'Uninstalling starts in \d seconds?\. Models are deleted permanently') 'M5: its window counts down and says what goes' $t
        Say (Until { (Get-It '/api/v1/manage/uninstall') -match '"state":"waiting"' } 5) 'M5: the page says that it waits' (Get-It '/api/v1/manage/uninstall')
        Say (Press-It (Win) 'Cancel') 'M5: Cancel is there'; Say (Until { (Words (Win)) -match 'Nothing was changed.*canceled' } 5) 'M5: and stops it' (Words (Win)); Start-Sleep 10; Say (There) 'M5: nothing was changed' (Words (Win)); Say (Press-It (Win) 'Close') 'M5: then Close'
        Say (Until { -not (Win) -and (Get-It '/api/v1/manage/uninstall') -match '"now":null' } 15) 'M5: the page can start again'
    }
    $r = Post-It '/api/v1/manage/uninstall' (@{ models = $false; word = (Word) } | ConvertTo-Json -Compress); "       $r"
    if ($r -match '"started":true') {
        Say ([bool](Win)) 'its window is on the desktop' (Words (Win)); Picture 'uninstall-1'
        Say (Until { (Words (Win)) -match 'Northstar is uninstalled|Not everything could be removed|stopped before completion|Nothing was changed' } 240) 'and it comes to an end' (Words (Win)); Start-Sleep 1; $t = Words (Win); Picture 'uninstall-2'
        Say ($t -match 'Northstar is uninstalled') 'it says "Northstar is uninstalled" (review problem 364)' $t
        Say ($t -match 'voices-kept' -and $t -match [regex]::Escape("$dir\Studio") -and $t -match 'models-kept') 'with the places of what is yours' $t
        Say ((Get-It '/gw/status') -match '^error') 'Northstar no longer answers'
        Say (Press-It (Win) 'Close') 'Close is there'; Say (Until { -not (Win) } 15) 'and closes it'
        $at = $env:TEMP, "$env:LOCALAPPDATA\Temp"; Say (Until { -not @(Get-ChildItem $at -Directory -Filter 'northstar-uninstall-run-*').Count } 15) 'the folder it ran from is gone too' (@(Get-ChildItem $at -Directory -Filter 'northstar-uninstall-run-*').FullName -join ', ')
    } else {
        Say ($r -match '"command":' -and $r -match 'uninstall\.ps1') 'no window can open here: the page gets the way by hand' $r; "NOTE   the window itself was not seen on this machine"
        Say (@(Get-ScheduledTask 'At the desk*' -ErrorAction SilentlyContinue).Count -eq 0) 'and no task stays behind'
        Run-It @('-Yes'); Say ($code -eq 0 -and $end.end -eq 'good') 'by hand it goes' $out
    }
    # The store wrote chats and the gallery's list again while it ran: what is in them counts, not each byte.
    Say ([IO.File]::ReadAllText("$dir\Chats\c_made0001.json") -match 'hello') 'the chat is there'; foreach ($f in "$dir\Studio\gallery.jsonl", "$dir\Chats\c_made0001.json") { $was[$f] = Hash $f }
    Say (Test-Path "$dir\Data\northstar.db") 'and the store'
    Look 'from the page:'; Clean

    "`n== also the models, and the agent's account"
    Make -Agent; Say (@(Ruled).Count -ge 4) 'the agent has its rules' ((Ruled) -join ', ')
    # The step that can take minutes, and then somebody closes it. Once more has to finish the job.
    Say (Stop-At 'agent' @('-Yes', '-DeleteModels')) 'it is stopped half way, in the agent''s step'; Say ([bool](Get-LocalUser NorthstarAgent -ErrorAction SilentlyContinue)) 'and the agent''s account is still there'
    Run-It @('-Yes', '-DeleteModels'); Say ($code -eq 0 -and $end.end -eq 'good') 'run again, it ends well' $out
    $mine2 = @($end.kept | ForEach-Object { $_.path }); Say (@("$dir\Studio", "$dir\voices-kept", "$dir\code-skills-kept", "$dir\agent-profile-kept.md", "$dir\code-chats-kept", $root | Where-Object { $mine2 -notcontains $_ }).Count -eq 0) 'the last words name everything that stays (review problem 6)' ($mine2 -join ', ')
    Look 'with the models:' -Deleted
    Say (-not (Get-LocalUser NorthstarAgent -ErrorAction SilentlyContinue) -and -not @(Ruled).Count) 'the agent''s account and all its rules are gone' ((Ruled) -join ', ')
    Say (-not (Get-Acl $dir).AreAccessRulesProtected) 'the folder has normal rights again'
    Run-It @('-Yes'); Say ($code -eq 0 -and $end.end -eq 'good') 'once more changes nothing' $out; $l = @(foreach ($f in $mine.Keys) { if ((Hash $mine[$f]) -ne $was[$f]) { $f } }); Say (-not $l.Count) 'and what is yours is still there' ($l -join ', '); Clean

    "`n== everything of yours too"
    # One of your folders is only a link in the engine folder. (A link in Studio: below, M2.)
    Make; Put "$dir\Data\northstar.db" 'made up'
    & cmd.exe /d /c rmdir /s /q "`"$root\image-models`""; Put "$top\big disk\own.gguf" 'on another disk'; & cmd.exe /d /c mklink /J "`"$root\image-models`"" "`"$top\big disk`"" | Out-Null
    Run-It @('-Yes', '-DeleteMyFiles'); Say ($code -eq 0 -and $end.end -eq 'good') 'it ends well' $out
    Look 'with everything:' -Deleted -Gone
    Say ([IO.File]::ReadAllText("$top\big disk\own.gguf") -eq 'on another disk' -and @($end.kept | Where-Object { $_.path -eq "$top\big disk" }).Count -eq 1) 'a folder that Northstar only had a link to stays, and it says so' ($end.kept | ConvertTo-Json -Compress); Clean

    "`n== the engine folder is already gone"
    Make -Agent; foreach ($f in @($mine.Keys) + @($models.Keys)) { if ($f -like "$root\*") { $x = if ($mine.Contains($f)) { $mine[$f] } else { $models[$f] }; New-Item -ItemType Directory -Force (Split-Path $x) | Out-Null; [IO.File]::Move($f, $x) } }
    & cmd.exe /d /c rmdir "`"$root\tools\there`""; $theirsAll = $theirs; $theirs = @($theirs | Where-Object { $_ -notlike "$root\*" }); & cmd.exe /d /c rmdir /s /q "`"$root`""
    Run-It @('-Yes'); Say ($code -eq 0 -and $end.end -eq 'good') 'it ends well' $out; Look 'without the engine folder:'
    Say (-not (Get-LocalUser NorthstarAgent -ErrorAction SilentlyContinue) -and -not @(Ruled).Count) 'no rule of the agent''s stays on the drives (review problem 210)' ((Ruled) -join ', '); $theirs = $theirsAll; Clean

    "`n== a file in use"
    Make; $held = "$root\tools\uv\uv.exe"; if (-not (Test-Path $held)) { Put $held 'made up' }; $h = [IO.File]::Open($held, 'Open', 'Read', 'Read')
    try {
        Run-It @('-Yes'); Say ($code -eq 1 -and $end.end -eq 'part') 'it doesn''t say that all is well' $out
        Say (@($end.left).Count -eq 1 -and @($end.left)[0].path -eq $held -and @($end.left)[0].why -match 'another program is still using it') 'it names that file and why' ($end.left | ConvertTo-Json -Compress)
        Look 'with a file in use:' -But $held
    } finally { $h.Dispose() }
    Run-It @('-Yes'); Say ($code -eq 0 -and -not (Test-Path $held)) 'and the second time it goes' $out; Clean
    Say (-not (Test-Path 'HKLM:\SOFTWARE\Northstar')) 'no note of it stays in the registry'
    Say ((Get-ChildItem $env:TEMP -Filter 'northstar-uninstall-*.log' | Sort-Object LastWriteTime | Select-Object -Last 1 | Get-Content -Raw) -match 'Northstar is removed') 'the last line is in the log too'

    "`n== H4: stopped half way in a folder of its own choice, then Uninstall.cmd"
    foreach ($at in 'start', 'files', 'agent') {
        Make -Agent:($at -eq 'agent'); Say (Stop-At $at @('-Yes')) "H4: stopped at '$at'"
        # The task is gone from the step 'start' on; 'start' itself may have got that far or not.
        Run-Repo @('-Yes'); Say ($code -eq 0 -and $out -match 'Northstar is removed') "H4: after '$at' it finds it again and finishes" $out
        Look "H4, after '$at':"
        Say (-not (Get-LocalUser NorthstarAgent -ErrorAction SilentlyContinue) -and ($at -ne 'agent' -or -not @(Ruled).Count)) "H4, after '$at': the agent's account and rules are gone" ((Ruled) -join ', '); Clean
    }
    Say (-not (Test-Path 'HKLM:\SOFTWARE\Northstar')) 'H4: the note is gone with it'
    Run-Repo @('-Yes'); Say ($code -eq 0 -and $out -match 'No Northstar was found' -and $out -notmatch 'is removed') 'H4: with none there it says so, never "removed"' $out
    Run-Repo @('-Plan'); Say ($out -match 'No Northstar folder was found') 'H4: in the plan too' $out

    "`n== M1: a folder in paths.json that is a whole drive, and one with years of other things"
    $vhd = "$env:TEMP\small.vhdx"; $dp = "$env:TEMP\dp.txt"; [IO.File]::WriteAllText($dp, "create vdisk file=`"$vhd`" maximum=200 type=expandable`r`nselect vdisk file=`"$vhd`"`r`nattach vdisk`r`ncreate partition primary`r`nformat fs=ntfs quick label=small`r`nassign letter=X`r`n"); "       $((& diskpart.exe /s $dp | Out-String).Trim() -replace '\s+', ' ')"
    function Own-Rule($f) { Put $f 'x'; & icacls.exe $f /deny '*S-1-5-32-546:(R)' /Q | Out-Null }
    function Has-Rule($f) { @((Get-Acl -LiteralPath $f).Access | Where-Object { $_.AccessControlType -eq 'Deny' -and -not $_.IsInherited }).Count -eq 1 }
    Make -Agent; Own-Rule 'X:\family\private.txt'; Own-Rule "$top\Projects\old\private.txt"; Say (Has-Rule 'X:\family\private.txt') 'M1: a file on that drive has a rule of its own'
    Put "$root\config\paths.json" (@{ code = 'X:\.'; studio = "$dir\Studio"; chats = "$top\Projects" } | ConvertTo-Json); & icacls.exe "$top\Projects" /inheritance:r /grant:r '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' "*${who}:(OI)(CI)F" "*${agentSid}:(RA,S)" /Q | Out-Null
    Run-It @('-Yes'); Say ($code -eq 0 -and $end.end -eq 'good') 'M1: it ends well' $out
    Say (Has-Rule 'X:\family\private.txt') 'M1: nothing on that drive lost its rule'; Say (Has-Rule "$top\Projects\old\private.txt") 'M1: nor did a file in a folder that the set-up had locked'
    Say (-not (Get-Acl "$top\Projects").AreAccessRulesProtected -and -not (Get-Acl $dir).AreAccessRulesProtected) 'M1: those folders themselves have their usual rights again'; Clean
    Make -Agent; Own-Rule "$top\Projects\old\private.txt"; & icacls.exe "$top\Projects" /inheritance:r /grant:r '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-32-546:(OI)(CI)R' /Q | Out-Null; Put "$root\config\paths.json" (@{ code = "$top\Projects"; studio = "$dir\Studio"; chats = "$dir\Chats" } | ConvertTo-Json)
    Run-It @('-Yes'); Say ((Get-Acl "$top\Projects").AreAccessRulesProtected -and (Has-Rule "$top\Projects\old\private.txt")) 'M1: a folder with a lock of your own keeps it' ((& icacls.exe "$top\Projects" | Out-String)); Clean

    "`n== M2: delete my files, in folders with other things in them"
    Make; Put "$dir\Data\northstar.db" 'made up'; $own = "$top\Projects\thesis\mine.txt", "$dir\Studio\2026\holiday.jpg", "$dir\Studio\notes.txt", "$dir\Chats\letter.json", "$dir\Data\map.pdf"; foreach ($f in $own) { Put $f "own $f" }; & cmd.exe /d /c mklink /J "`"$dir\Studio\there`"" "`"$top\beside`"" | Out-Null
    Put "$root\config\paths.json" (@{ code = "$top\Projects"; studio = "$dir\Studio"; chats = "$dir\Chats" } | ConvertTo-Json)
    Run-It @('-Yes', '-DeleteMyFiles'); Say ($code -eq 0 -and $end.end -eq 'good') 'M2: it ends well' $out
    $l = @($own | Where-Object { -not (Test-Path -LiteralPath $_) -or [IO.File]::ReadAllText($_) -ne "own $_" }); Say (-not $l.Count -and (Test-Path "$dir\Studio\there") -and (Hash "$top\beside\deep\file.txt") -eq $was["$top\beside\deep\file.txt"]) 'M2: what Northstar did not make is all there' ($l -join '; ')
    $l = @("$dir\Studio\2026\picture.png", "$dir\Studio\gallery.jsonl", "$dir\Chats\c_made0001.json", "$dir\Data\northstar.db", "$root\models\chat.gguf" | Where-Object { Test-Path -LiteralPath $_ }); Say (-not $l.Count) 'M2: what it made is gone' ($l -join '; ')
    $k = @($end.kept | ForEach-Object { $_.path }); Say (@("$top\Projects", "$dir\Studio", "$dir\Chats", "$dir\Data" | Where-Object { $k -notcontains $_ }).Count -eq 0 -and $out -match 'holiday\.jpg' -and @($end.kept | Where-Object { $_.name -match 'did not create' }).Count -eq 3) 'M2: and it says what stays and where' ($end.kept | ConvertTo-Json -Compress); Clean

    "`n== M3: a paths.json that can't be read"
    Make; Put "$root\config\paths.json" '{ "code": "C:\\ns-end", broken'
    foreach ($w in @('-Plan'), @('-Yes', '-DeleteMyFiles')) { Run-It $w; Say ($code -eq 1 -and $out -match "paths\.json can't be read" -and $out -notmatch 'C:\\Northstar\\') "M3: $w stops with a sentence" $out }
    Say ($end.end -eq 'no' -and $end.why -match 'Nothing was changed') 'M3: the window gets it too' ($end | ConvertTo-Json -Compress); Say ((Test-Path "$root\gateway.ps1") -and (Test-Path "$dir\Studio\2026\picture.png") -and [bool](Get-ScheduledTask 'Northstar Gateway' -ErrorAction SilentlyContinue)) 'M3: nothing was changed'; Clean

    "`n== M4: what lies in Northstar's folder is not run, and is not believed about other accounts"
    Make; $ran = 'C:\Windows\Temp\ns-ran.txt'; Remove-Item $ran -ErrorAction SilentlyContinue
    foreach ($f in 'llm-config.ps1', 'tools\person.ps1', 'tools\agent-lsa.ps1', 'tools\at-desk.ps1', 'mode.ps1') { Add-Content "$root\$f" "`n'ran $($f.Replace('\', '-'))' | Out-File -Append $ran" }
    New-Item -ItemType Directory -Force 'C:\Other stuff' | Out-Null; & icacls.exe 'C:\Other stuff' /grant "*${who}:(OI)(CI)F" /Q | Out-Null; $n = @((Get-Acl 'C:\Other stuff').Access | Where-Object { -not $_.IsInherited }).Count
    Put "$root\config\agent-sandbox.json" (@{ user = 'NorthstarAgent'; sid = $who; ownerSid = $who; denied = @('C:\Other stuff'); granted = @(); refused = @(); seen = @() } | ConvertTo-Json)
    Run-It @('-Plan'); Run-Repo @('-Plan'); Run-Repo @('-Yes'); Say ($code -eq 0 -and $out -match 'Northstar is removed' -and -not (Test-Path $ran)) 'M4: nothing of it ran' "$(Get-Content $ran -ErrorAction SilentlyContinue) $out"
    Say (@((Get-Acl 'C:\Other stuff').Access | Where-Object { -not $_.IsInherited }).Count -eq $n) 'M4: a rule of another account stays, whatever the file says' (& icacls.exe 'C:\Other stuff' | Out-String); Look 'M4:'; Clean

    "`n== H3: today's Settings still uninstalls from its address, and never your files"
    Make; Up -Old; $r = Post-It '/gw/uninstall' '{"confirm":"REMOVE","deleteMyFiles":true}'; Say ($r -match 'does not delete your files') 'H3: deleteMyFiles is refused' $r; Start-Sleep 5; Say (There) 'H3: and nothing has happened'
    $r = Post-It '/gw/uninstall' '{"confirm":"REMOVE"}'; Say ($r -match '"ok":true') 'H3: without it, it starts' $r; Say (Until { -not (Test-Path "$root\gateway.ps1") -and -not (Get-ScheduledTask 'Northstar*' -ErrorAction SilentlyContinue) } 120) 'H3: and removes Northstar'
    Say (Until { -not (Test-Path 'HKLM:\SOFTWARE\Northstar') } 120) 'H3: to its end'; foreach ($f in "$dir\Studio\gallery.jsonl", "$dir\Chats\c_made0001.json") { $was[$f] = Hash $f }; Look 'H3:'
} catch { "  FAIL it stopped: $_ $($_.ScriptStackTrace)"; $script:bad++ }
finally { Clean; Stop-ScheduledTask 'Northstar Gateway' -ErrorAction SilentlyContinue; Get-LocalUser NorthstarAgent -ErrorAction SilentlyContinue | Remove-LocalUser; if (Test-Path HKLM:\SOFTWARE\Northstar) { Remove-Item HKLM:\SOFTWARE\Northstar -Recurse }; Remove-Item -LiteralPath $oc, $sys, 'C:\Northstar-not', 'C:\Other stuff' -Recurse -Force -ErrorAction SilentlyContinue }
if ($bad) { "$bad failed"; exit 1 }
'all passed'
exit 0
