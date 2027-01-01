# While Northstar's sign-in is on, nothing answers in the front door's place (desktop\gw\door.ps1), and scripts\engine-room.ps1 doesn't go
# back to the gateway alone. In a folder of its own with a made-up northstar.exe; nothing of a real Northstar is touched.
#   powershell -File tests\login_door_test.ps1
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { 'SKIP: the old gateway and its scripts run only on Windows'; exit 3 }
$script:bad = 0
function Check($name, $ok, $got = '') { if ($ok) { "  ok   $name" } else { "  FAIL $name   $got"; $script:bad++ } }
$repo = Split-Path -Parent $PSScriptRoot; $ps = (Get-Process -Id $PID).Path
$tmp = Join-Path ([IO.Path]::GetTempPath()) "ns-login-$([guid]::NewGuid().ToString('N').Substring(0, 8))"; $root = Join-Path $tmp 'Engine'
function Free-Port { $l = New-Object Net.Sockets.TcpListener -ArgumentList @([Net.IPAddress]::Loopback, 0); $l.Start(); $p = $l.LocalEndpoint.Port; $l.Stop(); $p }
# One question over a plain connection: what came back, or '' when nobody listens.
function Ask-Port([int]$port, [string]$path) {
    $c = New-Object Net.Sockets.TcpClient
    try {
        $c.Connect('127.0.0.1', $port); $c.ReceiveTimeout = 3000; $s = $c.GetStream()
        $q = [Text.Encoding]::ASCII.GetBytes("GET $path HTTP/1.1`r`nHost: 127.0.0.1:$port`r`nConnection: close`r`n`r`n"); $s.Write($q, 0, $q.Length)
        return (New-Object IO.StreamReader($s)).ReadToEnd()
    } catch { return '' } finally { $c.Close() }
}
function Wait-For([scriptblock]$what, [int]$sec = 20) { $end = (Get-Date).AddSeconds($sec); while ((Get-Date) -lt $end) { $v = & $what; if ($v) { return $v }; Start-Sleep -Milliseconds 200 }; return $null }
# gateway.ps1 up to where the door is entered: it says when the old gateway would answer by itself.
function Start-Gateway([int]$port) {
    [IO.File]::WriteAllText("$root\try.ps1", "`$Root = '$root'; . '$root\gw\door.ps1'; Enter-Door $port; [IO.File]::WriteAllText('$root\came-back.txt', 'x')")
    Remove-Item -LiteralPath "$root\came-back.txt" -Force -ErrorAction SilentlyContinue
    return Start-Process $ps -ArgumentList "-NoProfile -NonInteractive -ExecutionPolicy Bypass -File `"$root\try.ps1`"" -WindowStyle Hidden -PassThru
}
$proc = $null
try {
    New-Item -ItemType Directory -Force "$root\gw", "$root\config", "$root\secrets", "$root\logs" | Out-Null
    Copy-Item (Join-Path $repo 'desktop\gw\door.ps1') "$root\gw\door.ps1"; [IO.File]::WriteAllText("$root\gateway.ps1", '# made up')
    $mark = "$root\secrets\login-in-use"; $choice = "$root\config\engine-room.json"; $log = "$root\logs\gateway.log"
    # A made-up northstar.exe: it writes down that it ran, and ends as it is told to.
    Add-Type -OutputType ConsoleApplication -OutputAssembly "$root\northstar.exe" -TypeDefinition @'
using System.IO; using System.Reflection;
public static class Program { public static int Main() { string d = Path.GetDirectoryName(Assembly.GetExecutingAssembly().Location); File.AppendAllText(Path.Combine(d, "ran.txt"), "x"); return int.Parse(File.ReadAllText(Path.Combine(d, "code.txt"))); } }
'@
    [IO.File]::WriteAllText("$root\code.txt", '75')
    $Root = $root; . "$root\gw\door.ps1"

    Check 'without a sign-in it is off' (-not (Test-LoginOn))
    foreach ($f in 'login-in-use', 'login.json') { [IO.File]::WriteAllText("$root\secrets\$f", ''); Check "$f says that it is on" (Test-LoginOn); Remove-Item -LiteralPath "$root\secrets\$f" }

    # As it always was: a front door that can't start leaves the work to the old gateway.
    [IO.File]::WriteAllText($choice, '{"door":"new"}'); $port = Free-Port; $proc = Start-Gateway $port
    Check 'off: the old gateway goes on when the front door could not start' (Wait-For { Test-Path -LiteralPath "$root\came-back.txt" } 30)
    Check 'and the log says so' ([IO.File]::ReadAllText($log) -match 'it could not start.*Going on the old way')
    [void]$proc.WaitForExit(5000)

    # With it: one fixed page, for whatever is asked, and the front door is tried again.
    [IO.File]::WriteAllText($mark, ''); $proc = Start-Gateway $port
    $a = Wait-For { Ask-Port $port '/gw/chats' } 30
    Check 'on: every address answers with one fixed page' ($a -match '^HTTP/1\.1 503' -and $a -match 'Northstar could not start' -and $a -match 'no-store' -and (Ask-Port $port '/') -match '^HTTP/1\.1 503') $a
    $n = [IO.File]::ReadAllText("$root\ran.txt").Length
    Check 'the front door is tried again' (Wait-For { [IO.File]::ReadAllText("$root\ran.txt").Length -gt $n + 1 } 40)
    Check 'and the old gateway never went on' (-not (Test-Path -LiteralPath "$root\came-back.txt") -and -not $proc.HasExited)
    Check 'the log says why' ([IO.File]::ReadAllText($log) -match 'The sign-in is on, so nothing answers in its place')
    # A front door that was asked to stop ends all of it.
    [IO.File]::WriteAllText("$root\code.txt", '0'); Check 'asked to stop: it ends' ($proc.WaitForExit(60000) -and -not (Test-Path -LiteralPath "$root\came-back.txt"))

    # The way back by hand, and a program that is gone, open nothing either. Turned off (northstar.exe login off): as before.
    [IO.File]::WriteAllText($choice, '{"door":"old"}'); Remove-Item -LiteralPath "$root\northstar.exe" -Force; $proc = Start-Gateway $port
    Check 'on, with the gateway alone chosen and no program: still only the fixed page' ((Wait-For { Ask-Port $port '/gw/status' } 30) -match 'Northstar could not start')
    Remove-Item -LiteralPath $mark; Check 'turned off meanwhile: the old gateway goes on' (Wait-For { Test-Path -LiteralPath "$root\came-back.txt" } 90)
    [void]$proc.WaitForExit(5000)

    # scripts\engine-room.ps1: no way back, no second door, and not a word of the settings changes.
    [IO.File]::WriteAllText($choice, '{"door":"new","data":"new"}'); [IO.File]::WriteAllText($mark, '')
    foreach ($do in 'old', 'data-old', 'try') {
        # Without spaces: Windows breaks the line of an error wherever the window ends.
        $ErrorActionPreference = 'Continue'; $o = (& $ps -NoProfile -ExecutionPolicy Bypass -File "$repo\scripts\engine-room.ps1" $do -Root $root 2>&1 | Out-String) -replace '\s', ''; $code = $LASTEXITCODE; $ErrorActionPreference = 'Stop'
        Check "engine-room.ps1 $do refuses, and says how to turn the sign-in off" ($code -ne 0 -and $o -match 'sign-inison' -and $o -match 'loginoff' -and [IO.File]::ReadAllText($choice) -eq '{"door":"new","data":"new"}') $o
    }
} finally {
    if ($proc -and -not $proc.HasExited) { Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue }
    Start-Sleep -Milliseconds 300; Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
}
if ($bad) { "$bad failed"; exit 1 } else { 'all ok' }
