# Switching to the front door and back with scripts\engine-room.ps1, as on a real computer: the scheduled task, port 1240,
# and how long the way back takes. It registers the "Northstar Gateway" task, so it runs only on GitHub's throwaway machine.
param([string]$Exe = $env:NORTHSTAR_TEST_DOOR)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { 'SKIP: registers the Northstar Gateway task, so it runs only on GitHub'; exit 3 }
$script:bad = 0
function Say($ok, $what, $got = '') { if ($ok) { "  ok   $what" } else { "  FAIL $what   $got"; $script:bad++ } }
$repo = Split-Path -Parent $PSScriptRoot; $dir = 'C:\ns-switch'; $root = "$dir\Engine"; $u8 = New-Object Text.UTF8Encoding $false
New-Item -ItemType Directory -Force $dir | Out-Null; Copy-Item (Join-Path $repo 'desktop') $root -Recurse
[IO.File]::WriteAllText("$root\config\paths.json", (@{ code = "$dir\Code"; studio = "$dir\Studio"; chats = "$dir\Chats" } | ConvertTo-Json), $u8)
$a = New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File $root\gateway.ps1"
Register-ScheduledTask -TaskName 'Northstar Gateway' -Action $a -Principal (New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType S4U -RunLevel Highest) | Out-Null
function Room([string[]]$x) { $ErrorActionPreference = 'Continue'; $o = (& powershell -NoProfile -ExecutionPolicy Bypass -File "$repo\scripts\engine-room.ps1" @x -Root $root 2>&1 | Out-String).Trim(); Write-Host "       $($x -join ' '): $($o -replace '\s+', ' ')"; return $o }
$built = "$dir\built"; New-Item -ItemType Directory -Force $built | Out-Null; Copy-Item $Exe "$built\northstar.exe"; [IO.File]::WriteAllText("$built\THIRD-PARTY-NOTICES.md", 'notices')
[IO.File]::WriteAllText("$built\SHA256SUMS.txt", "$('0' * 64)  northstar.exe`n")
try {
    Say ((Room get, -From, $built) -match 'checksum differs' -and -not (Test-Path "$root\northstar.exe")) 'a file that is not what GitHub built is not taken'
    [IO.File]::WriteAllText("$built\SHA256SUMS.txt", "$((Get-FileHash "$built\northstar.exe").Hash.ToLower())  northstar.exe`n")
    Say ((Room get, -From, $built) -match 'is in place') 'northstar.exe is put in place'
    Say ((Get-Content "$root\THIRD-PARTY-NOTICES.md" -ErrorAction SilentlyContinue) -eq 'notices') 'with the licenses of what is in it'
    $o = Room old; Say ($o -match 'gateway alone, [\d.]+ seconds') 'the gateway runs by itself' $o
    $o = Room try; Say ($o -match 'The test copy runs') 'a test copy runs beside it' $o
    $r = try { Invoke-RestMethod -UseBasicParsing 'http://127.0.0.1:1250/gw/whoami' } catch { $_ }; Say ($r.who -eq 'owner') 'and answers' "$r"
    [void](Room try-stop); Say (-not (Test-Path "$root\secrets\door-key.txt") -and -not (Get-Process northstar-try -ErrorAction SilentlyContinue)) 'and leaves nothing behind'
    $o = Room new; Say ($o -match 'in use, [\d.]+ seconds') 'the switch to the front door' $o
    $o = Room status; Say ($o -match 'in use: the front door 1\.') 'status says so' $o
    # The new look: per device first, then for all, then back. No restart.
    function Page { [string](Invoke-WebRequest -UseBasicParsing 'http://127.0.0.1:1240/' -TimeoutSec 20).Content }
    Say ((Page) -notmatch 'data-frame') 'the page is as before'
    $o = Room frame-try; $p = Page; Say ($o -match 'Manage > Try the new look' -and $p -match 'data-frame="try"' -and $p -notmatch 'id="sections"') 'frame-try: today''s look, and Manage offers the new one' $o
    $o = Room frame-new; $p = Page; Say ($o -match 'new look is on' -and $p -match 'id="sections"' -and $p -match 'NORTHSTAR_UI = ') 'frame-new: the new look for everyone' $o
    $o = Room status; Say ($o -match 'the page: the new look' -and $o -match 'in use: the front door') 'status says so' $o
    $o = Room frame-old; Say ($o -match 'back for every device' -and (Page) -notmatch 'data-frame') 'frame-old: as before' $o
    Say ((Room get, -From, $built) -match 'is in place') 'a newer build can be put in place while it runs'
    $o = Room chat-new; Say ($o -match 'engines in the front door first' -and (Page) -notmatch 'data-chat') 'the new Chat waits for what it stands on' $o
    [void](Room frame-new)
    $o = Room old; $s = if ($o -match 'alone, ([\d.]+) seconds') { [double]$Matches[1] } else { 999 }; Say ($s -lt 60) "the way back takes less than a minute ($s seconds)" $o
    Start-Sleep -Seconds 1; Say (-not (Get-Process northstar -ErrorAction SilentlyContinue)) 'and the front door is gone'
    $o = Room status; Say ($o -match 'the page: today.s look' -and [IO.File]::ReadAllText("$root\config\engine-room.json") -match '"frame":\s*"old"') 'and the new look went back with it' $o
    # A program that cannot run: Northstar comes back by itself.
    Remove-Item "$root\northstar.exe"; Copy-Item "$env:SystemRoot\System32\where.exe" "$root\northstar.exe"
    $o = Room new; Say ($o -match 'did not work here, so Northstar went back') 'a front door that does not work is switched off again' $o
    $r = try { Invoke-RestMethod -UseBasicParsing 'http://127.0.0.1:1240/gw/whoami' } catch { $_ }; Say ($r.who -eq 'owner') 'and Northstar answers' "$r"
} finally {
    if ($bad) { foreach ($l in 'front-door.log', 'gateway.log') { "--- $l"; Get-Content "$root\logs\$l" -Tail 25 -ErrorAction SilentlyContinue } }
    Stop-ScheduledTask 'Northstar Gateway' -ErrorAction SilentlyContinue; Unregister-ScheduledTask 'Northstar Gateway' -Confirm:$false
}
if ($bad) { "$bad failed"; exit 1 }
'all passed'
