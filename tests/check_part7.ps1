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

if (-not $StandIn) { $StandIn = "$env:SystemRoot\System32\whoami.exe" }
function Part($name, [scriptblock]$do) { "`n== $name"; $ErrorActionPreference = 'Continue'; try { & $do } catch { "  STOPPED $name : $_ $($_.ScriptStackTrace)" } }
# A small drive of its own, so that a rule on a whole drive can be looked at without the machine's.
$img = "$env:TEMP\small.vhdx"; $dp = "$env:TEMP\dp.txt"
[IO.File]::WriteAllText($dp, "create vdisk file=`"$img`" maximum=200 type=expandable`r`nselect vdisk file=`"$img`"`r`nattach vdisk`r`ncreate partition primary`r`nformat fs=ntfs quick label=small`r`nassign letter=X`r`n")
(& diskpart.exe /s $dp | Out-String).Trim(); "drive X: $(Test-Path X:\)"
function Denied($f) { @((Get-Acl -LiteralPath $f).Access | Where-Object { $_.AccessControlType -eq 'Deny' -and -not $_.IsInherited }).Count }

Part 'W1 which words for a drive root are seen' {
    & { . "$repo\desktop\tools\uninstall.ps1"
        foreach ($p in 'X:\', 'X:', 'X:/', 'X:\.', 'X:\a\..', 'X:\ ', 'X:\.\', '\\?\X:\', 'X:\\') { Allow $p; "  '$p' Test-DriveRoot=$(Test-DriveRoot $p) Get-Full='$(Get-Full $p)' there=$(Test-Path -LiteralPath $p) allowed=$($Allowed.Count)" }
        $Allowed.Clear(); foreach ($p in "$env:USERPROFILE\Documents\Work", 'C:\Windows\System32\drivers', 'C:\PROGRA~1', "$env:USERPROFILE", 'C:\Windows') { $Hold.Clear(); foreach ($h in $env:SystemRoot, $env:ProgramFiles, $env:USERPROFILE, [Environment]::GetFolderPath('MyDocuments')) { Hold-On $h }; $Allowed.Clear(); Allow $p; "  may '$p' be deleted when paths.json names it? no='$(Get-No $p)'" } }
}
Part 'W2 an ordinary uninstall with code = X:\. : what happens to the rights of the whole drive' {
    Make -Agent
    New-Item -ItemType Directory -Force 'X:\family' | Out-Null; [IO.File]::WriteAllText('X:\family\private.txt', 'x'); & icacls.exe 'X:\family\private.txt' /deny '*S-1-5-32-546:(R)' /Q | Out-Null
    "  before: own rules on X:\family\private.txt: $(Denied 'X:\family\private.txt')"
    Put "$root\config\paths.json" (@{ code = 'X:\.'; studio = "$dir\Studio"; chats = "$dir\Chats" } | ConvertTo-Json)
    Run-It @('-Yes'); "  exit $code end $($end.end)"
    "  after: $(Denied 'X:\family\private.txt')   (0 = the rule was wiped)   the file is there: $(Test-Path 'X:\family\private.txt')"
    Clean; Get-LocalUser NorthstarAgent -ErrorAction SilentlyContinue | Remove-LocalUser
}
Part 'W3 delete my files, and paths.json names a folder with other things in it' {
    Make; New-Item -ItemType Directory -Force 'X:\Projects\thesis' | Out-Null; [IO.File]::WriteAllText('X:\Projects\thesis\never northstar.txt', 'x')
    Put "$root\config\paths.json" (@{ code = 'X:\Projects'; studio = "$dir\Studio"; chats = "$dir\Chats" } | ConvertTo-Json)
    Run-It @('-Yes', '-DeleteMyFiles'); "  exit $code end $($end.end); thesis is there: $(Test-Path 'X:\Projects\thesis\never northstar.txt')"; Clean
}
Part 'W4 paths.json that cannot be read' {
    Make; Put "$root\config\paths.json" '{ "code": "C:\\ns-end", broken'
    $o = & powershell -NoProfile -ExecutionPolicy Bypass -File "$root\tools\uninstall.ps1" -Root $root -Plan -DeleteMyFiles 2>&1 | Out-String; ($o -split "`n" | Where-Object { $_ -match 'YOUR FILES|KEPT' }) -join "`n"; Clean
}
Part 'W5 the uninstaller runs what stands in the engine folder' {
    Make; Remove-Item C:\Windows\Temp\ns-ran.txt -ErrorAction SilentlyContinue; Add-Content "$root\llm-config.ps1" "`n'ran as admin: ' + ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole('Administrators') | Out-File C:\Windows\Temp\ns-ran.txt"
    & powershell -NoProfile -ExecutionPolicy Bypass -File "$repo\desktop\tools\uninstall.ps1" -Root $root -Plan *> $null; "  $(Get-Content C:\Windows\Temp\ns-ran.txt -ErrorAction SilentlyContinue)"; Clean
}
Part 'W6 stopped half way, then Uninstall.cmd (no -Root), engine in a folder of its own choice' {
    Make; "  stopped in files: $(Stop-At 'files' @('-Yes'))"
    $o = & powershell -NoProfile -ExecutionPolicy Bypass -File "$repo\desktop\tools\uninstall.ps1" -Yes 2>&1 | Out-String; "  exit $LASTEXITCODE"; ($o -split "`n" | Where-Object { $_ -match 'is removed|NOT|engine folder' }) -join "`n"
    "  still in the engine folder: $(@(Get-ChildItem $root -Force -ErrorAction SilentlyContinue).Count) things, llama-server there: $(Test-Path "$root\llama.cpp\llama-server.exe"), secrets there: $(Test-Path "$root\secrets\github-token.txt")"; Clean
}
Part 'W7 Remove-Item -Recurse in Windows PowerShell 5.1 and a link inside' {
    "  $($PSVersionTable.PSVersion)"; $t = 'C:\ns-link'; New-Item -ItemType Directory -Force "$t\gone\in", "$t\his" | Out-Null; [IO.File]::WriteAllText("$t\his\photo.txt", 'x'); & cmd.exe /d /c mklink /J "$t\gone\in\there" "$t\his" | Out-Null
    try { Remove-Item -LiteralPath "$t\gone" -Recurse -Force -ErrorAction Stop } catch { "  error: $_" }; "  folder gone: $(-not (Test-Path "$t\gone")); what the link led to is there: $(Test-Path "$t\his\photo.txt")"
}
function Up {
    Make; $e = "$repo\scripts\engine-room.ps1"
    foreach ($w in 'new', 'data-new', 'engines-new', 'downloads-new', 'frame-new', 'manage-new') { $o = (& powershell -NoProfile -ExecutionPolicy Bypass -File $e $w -Root $root 2>&1 | Out-String).Trim() -replace '\s+', ' '; "       ${w}: $($o.Substring([Math]::Max(0, $o.Length - 120)))" }
}
Part 'W8 words in gateway.log, with the real gateway behind the door' {
    Up
    "  $((Get-It '/api/v1/manage').Substring(0, 120))"
    foreach ($q in '/gw/code/tree?project=Secret%20Tax%202026&path=a', '/gw/code/file?project=Secret%20Tax%202026&path=..%5Cx', '/gw/code/raw/Secret%20Tax%202026/a%3Fb.txt', '/gw/models/hf?repo=secretname/%00', '/gw/studio/file?name=Secret%20Tax%7C.png', '/gw/voices/file?name=Secret%3A%3A.wav', '/gw/code/search?project=Secret%20Tax&q=Secret%5B') { $null = Get-It $q }
    foreach ($x in @('/gw/code/save', '{"project":"Secret Tax 2026","path":"a|b.txt","text":"x"}'), @('/gw/cad/job', '{"prompt":"Secret gift for Anna"}'), @('/gw/clip/job', '{"file":"Secret Tax.mp4"}'), @('/gw/memory/add', '{"text":{"a":"Secret"}}')) { $null = Post-It $x[0] $x[1] }
    Start-Sleep 3; Get-ChildItem "$root\logs" -File | ForEach-Object { $n = $_.Name; try { $s = New-Object IO.StreamReader([IO.File]::Open($_.FullName, 'Open', 'Read', 'ReadWrite')); $s.ReadToEnd() -split "`n" | Where-Object { $_ -match 'Secret' } | Select-Object -First 6 | ForEach-Object { "  ${n}: $($_.Trim())" }; $s.Close() } catch { "  ${n}: $_" } }
    "  the logs answer: $((Get-It '/api/v1/manage/logs'))"
    "  health: $((Get-It '/api/v1/manage/health'))"
    "  rights on secrets and manage:"; foreach ($d in 'secrets', 'manage', 'config') { "   ${d}: $((& icacls.exe "$root\$d" 2>&1 | Out-String) -replace '\s+', ' ')" }
}
Part 'W9 the old way in, while the new Settings is on' {
    "  GET: $((Get-It '/gw/uninstall').Substring(0, 60))"
    "  POST: $(Post-It '/gw/uninstall' '{"confirm":"REMOVE","deleteMyFiles":true}')"
    "  over: $(Until { -not (Test-Path $root) -or (Get-It '/gw/status') -match '^error' } 120)"; Start-Sleep 40
    "  Studio there: $(Test-Path "$dir\Studio\2026\picture.png"), Chats: $(Test-Path "$dir\Chats"), Code: $(Test-Path "$dir\Code\demo\main.py"), Data: $(Test-Path "$dir\Data"), models: $(Test-Path "$root\models\chat.gguf")"
    (Get-ChildItem $env:TEMP, "$env:LOCALAPPDATA\Temp" -Filter 'northstar-uninstall-*.log' -ErrorAction SilentlyContinue | Sort-Object LastWriteTime | Select-Object -Last 1 | Get-Content -Raw) -split "`n" | Select-Object -Last 14; Clean
}
Part 'W10 the new way in: one request, no word of confirmation' {
    Up; $t = [Diagnostics.Stopwatch]::StartNew(); "  POST: $(Post-It '/api/v1/manage/uninstall' '{"models":true}')"
    "  gone without a further press: $(Until { (Get-It '/gw/status') -match '^error' } 120) after $([int]$t.Elapsed.TotalSeconds) s; the models: $(Test-Path "$root\models\chat.gguf")"; Start-Sleep 30; "  the models later: $(Test-Path "$root\models\chat.gguf")"; "  the window says: $(Words (Win))"; $null = Press-It (Win) 'Close'; Clean
}
'finished'
