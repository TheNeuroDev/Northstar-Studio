# Uninstalling Northstar for real, and then a look at what is left. A made-up one on GitHub's throwaway machine: its task, shortcuts,
# firewall rule, the agent's account and its rules, chats, creations, cloned voices, models, an OpenCode setup of your own, and
# files of somebody else planted between them. What is yours has to be there byte for byte, what is Northstar's gone, and what is
# somebody else's untouched. Five times: from the page with its window; with the models; with everything of yours; with the engine folder
# gone; with a file in use.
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
    Put "$dir\Chats\c_made0001.json" '{"id":"c_made0001","title":"One","updated":5,"messages":[{"id":"a","role":"user","text":"hello"}]}'; Put "$dir\Studio\gallery.jsonl" ''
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
    if ($Gone) { $l = @(@($mine.Keys) + @($mine.Values) + @("$dir\Studio", "$dir\Chats", "$dir\Code", "$dir\Data") | Where-Object { Test-Path -LiteralPath $_ }) + @(Get-ChildItem $dir -Filter '*-kept*' | ForEach-Object { $_.FullName }); Say (-not $l.Count) "$name everything of yours is deleted, as asked" ($l -join '; ') }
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
    $c = Join-Path $env:TEMP "ns-end-$(Get-Random)"; New-Item -ItemType Directory $c | Out-Null; Copy-Item "$repo\desktop\tools\uninstall.ps1", "$repo\desktop\tools\agent-lsa.ps1" $c; $script:lines = "$c\state.jsonl"
    $ErrorActionPreference = 'Continue'; $script:out = (& powershell -NoProfile -ExecutionPolicy Bypass -File "$c\uninstall.ps1" -Root $root -State $lines @more 2>&1 | Out-String); $script:code = $LASTEXITCODE; Write-Host $out
    $script:end = @([IO.File]::ReadAllLines($lines) | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object { $_.end })[0]
}
# The uninstaller, stopped dead as soon as it begins a step: its window closed, or the PC switched off.
function Stop-At([string]$step, [string[]]$more) {
    $c = Join-Path $env:TEMP "ns-end-$(Get-Random)"; New-Item -ItemType Directory $c | Out-Null; Copy-Item "$repo\desktop\tools\uninstall.ps1", "$repo\desktop\tools\agent-lsa.ps1" $c; $f = "$c\state.jsonl"
    $p = Start-Process powershell.exe "-NoProfile -ExecutionPolicy Bypass -File $c\uninstall.ps1 -Root $root -State $f $more" -PassThru -WindowStyle Hidden
    $there = Until { (Test-Path $f) -and (Get-Content $f -Raw) -match ('"step":"' + $step + '","is":"now"') } 300
    & taskkill.exe /PID $p.Id /T /F 2>$null | Out-Null; [void]$p.WaitForExit(20000); return $there
}
# ---- the window, read and pressed as a screen reader does it ----
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing, System.Windows.Forms
$A = [Windows.Automation.AutomationElement]
function Win { $A::RootElement.FindFirst('Children', (New-Object Windows.Automation.PropertyCondition($A::NameProperty, 'Northstar'))) }
function Words($w) { if ($w) { @($w.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name; try { $_.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).Current.Value } catch {} }) -join ' | ' } else { '' } }
function Press-It($w, $name) { $x = $w.FindFirst('Descendants', (New-Object Windows.Automation.PropertyCondition($A::NameProperty, $name))); if (-not $x) { return $false }; $x.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke(); return $true }
function Picture($name) { if (-not $Pictures) { return }; try { New-Item -ItemType Directory -Force $Pictures | Out-Null; $s = [Windows.Forms.SystemInformation]::VirtualScreen; $m = New-Object Drawing.Bitmap $s.Width, $s.Height; $g = [Drawing.Graphics]::FromImage($m); $g.CopyFromScreen(0, 0, 0, 0, $m.Size); $m.Save("$Pictures\$name.png"); $g.Dispose(); $m.Dispose() } catch { "  no picture: $_" } }

try {
    "`n== from the page, with its window"
    Make; $e = "$repo\scripts\engine-room.ps1"
    foreach ($w in 'new', 'data-new', 'engines-new', 'downloads-new', 'frame-new', 'manage-new') { $ErrorActionPreference = 'Continue'; $o = (& powershell -NoProfile -ExecutionPolicy Bypass -File $e $w -Root $root 2>&1 | Out-String).Trim() -replace '\s+', ' '; $ErrorActionPreference = 'Stop'; "       ${w}: $o" }
    foreach ($f in "$dir\Studio\gallery.jsonl", "$dir\Chats\c_made0001.json") { $was[$f] = Hash $f }   # the store keeps them current
    $l = Get-It '/api/v1/manage/uninstall' | ConvertFrom-Json; $keys = @($l.stays | ForEach-Object { $_.key })
    Say ($l.can -and @('studio', 'chats', 'code', 'code-chats', 'voices', 'skills', 'profile', 'others' | Where-Object { $keys -notcontains $_ }).Count -eq 0) 'the page''s lists name what is there' ($keys -join ', ')
    Say (@($l.removed | ForEach-Object { $_.key }) -contains 'window') 'and the profile of its own window' (@($l.removed | ForEach-Object { $_.key }) -join ', ')
    "       needs permission: $($l.needs_admin); Windows asks (EnableLUA): $((Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System').EnableLUA); a desktop: $([Environment]::UserInteractive), session $((Get-Process -Id $PID).SessionId)"
    $r = Post-It '/api/v1/manage/uninstall' '{"models":false}'; "       $r"
    if ($r -match '"started":true') {
        Say ([bool](Win)) 'its window is on the desktop' (Words (Win)); Picture 'uninstall-1'
        Say (Until { (Words (Win)) -match 'Northstar is uninstalled|except for this|too early|Nothing was changed' } 240) 'and it comes to an end' (Words (Win)); Start-Sleep 1; $t = Words (Win); Picture 'uninstall-2'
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
    $mine2 = @($end.kept | ForEach-Object { $_.path }); Say (@("$dir\Studio", "$dir\voices-kept", "$dir\code-skills-kept", "$dir\agent-profile-kept.md", "$dir\code-chats-kept", "$root\my own notes.txt" | Where-Object { $mine2 -notcontains $_ }).Count -eq 0) 'the last words name everything that stays (review problem 6)' ($mine2 -join ', ')
    Look 'with the models:' -Deleted
    Say (-not (Get-LocalUser NorthstarAgent -ErrorAction SilentlyContinue) -and -not @(Ruled).Count) 'the agent''s account and all its rules are gone' ((Ruled) -join ', ')
    Say (-not (Get-Acl $dir).AreAccessRulesProtected) 'the folder has normal rights again'
    Run-It @('-Yes'); Say ($code -eq 0 -and $end.end -eq 'good') 'once more changes nothing' $out; $l = @(foreach ($f in $mine.Keys) { if ((Hash $mine[$f]) -ne $was[$f]) { $f } }); Say (-not $l.Count) 'and what is yours is still there' ($l -join ', '); Clean

    "`n== everything of yours too"
    # Somebody else's folder with a link to it in your Studio, and one of yours that is only a link in the engine folder.
    Make; & cmd.exe /d /c mklink /J "`"$dir\Studio\there`"" "`"$top\beside`"" | Out-Null; Put "$dir\Data\northstar.db" 'made up'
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
    Make; $held = "$root\tools\uv\uv.exe"; $h = [IO.File]::Open($held, 'Open', 'Read', 'Read')
    try {
        Run-It @('-Yes'); Say ($code -eq 1 -and $end.end -eq 'part') 'it doesn''t say that all is well' $out
        Say (@($end.left).Count -eq 1 -and @($end.left)[0].path -eq $held -and @($end.left)[0].why -match 'another program is still using it') 'it names that file and why' ($end.left | ConvertTo-Json -Compress)
        Look 'with a file in use:' -But $held
    } finally { $h.Dispose() }
    Run-It @('-Yes'); Say ($code -eq 0 -and -not (Test-Path $held)) 'and the second time it goes' $out; Clean
    Say ((Get-ChildItem $env:TEMP -Filter 'northstar-uninstall-*.log' | Sort-Object LastWriteTime | Select-Object -Last 1 | Get-Content -Raw) -match 'Northstar is removed') 'the last line is in the log too'
} catch { "  FAIL it stopped: $_ $($_.ScriptStackTrace)"; $script:bad++ }
finally { Clean; Stop-ScheduledTask 'Northstar Gateway' -ErrorAction SilentlyContinue; Get-LocalUser NorthstarAgent -ErrorAction SilentlyContinue | Remove-LocalUser; Remove-Item -LiteralPath $oc, $sys, 'C:\Northstar-not', 'C:\Other stuff' -Recurse -Force -ErrorAction SilentlyContinue }
if ($bad) { "$bad failed"; exit 1 }
'all passed'
exit 0
