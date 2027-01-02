# Northstar's own window, for real (engine-room\src\shell\, and the window rule in access.rs): the program that was just
# built, a front door with the switch "shell" on, a stand-in behind the door that writes down what reaches it, and a way out
# to the internet that writes down every name the window's engine asks for (and lets none through).
#
# It shows what no pretend caller can: that a browser of the same Windows account gets nothing while the window gets
# everything, that the window's cookie is out of a script's reach and never passed on behind the door, that a window a page
# asks for is Northstar's own, that the engine sits in its own folder and asks nothing outside, that a second start only
# shows the first window, and that closing the window leaves nothing of the engine behind.
# It opens a real window, so it needs a Windows desktop with WebView2 (GitHub's Windows machine has both).
param([Parameter(Mandatory = $true)][string]$Exe, [int]$Idle = 30)
$ErrorActionPreference = 'Stop'
$script:bad = 0
function Say($ok, $what, $got = '') { if ($ok) { "  ok   $what" } else { "  FAIL $what   $got"; $script:bad++ } }
function Until($seconds, $test) { $end = (Get-Date).AddSeconds($seconds); while ((Get-Date) -lt $end) { if (& $test) { return $true }; Start-Sleep -Milliseconds 300 }; [bool](& $test) }

Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System; using System.Collections.Generic; using System.IO; using System.Net; using System.Net.Sockets; using System.Runtime.InteropServices; using System.Text; using System.Threading;
// A listener that writes down the head of every request. As the stand-in behind the door it answers "ok", and a small page
// at /gw/second. As the way out it answers 502: nothing goes through.
public class Notebook {
    readonly List<string> seen = new List<string>(); readonly TcpListener l; readonly bool wayOut;
    public int Port; public string Second = "";
    public Notebook(bool out_) { wayOut = out_; l = new TcpListener(IPAddress.Loopback, 0); l.Start(); Port = ((IPEndPoint)l.LocalEndpoint).Port; var t = new Thread(Run); t.IsBackground = true; t.Start(); }
    void Run() { while (true) { TcpClient c; try { c = l.AcceptTcpClient(); } catch { return; } ThreadPool.QueueUserWorkItem(delegate { try { One(c); } catch { } finally { c.Close(); } }); } }
    void One(TcpClient c) {
        c.ReceiveTimeout = 5000; var s = c.GetStream(); var r = new StreamReader(s, Encoding.ASCII); var head = new StringBuilder(); string line; int n = 0;
        while ((line = r.ReadLine()) != null && line.Length > 0 && n++ < 200) head.Append(line).Append('\n');
        var all = head.ToString(); if (all.Length == 0) return;
        lock (seen) seen.Add(all);
        string body = "ok", kind = "text/plain", code = "200 OK";
        if (wayOut) { code = "502 Bad Gateway"; body = ""; }
        else if (all.StartsWith("GET /gw/second")) { kind = "text/html; charset=utf-8"; body = Second; }
        var b = Encoding.UTF8.GetBytes(body);
        var h = Encoding.ASCII.GetBytes("HTTP/1.1 " + code + "\r\nContent-Type: " + kind + "\r\nContent-Length: " + b.Length + "\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n");
        s.Write(h, 0, h.Length); s.Write(b, 0, b.Length); s.Flush();
    }
    public string[] All() { lock (seen) return seen.ToArray(); }
}
// Every window on the screen that has a title: "process id|title".
public class OnScreen {
    delegate bool Each(IntPtr h, IntPtr p);
    [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr p);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder t, int n);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    public static string[] Titled() {
        var o = new List<string>();
        EnumWindows(delegate(IntPtr h, IntPtr p) { if (IsWindowVisible(h)) { var t = new StringBuilder(300); GetWindowText(h, t, 300); if (t.Length > 0) { uint pid; GetWindowThreadProcessId(h, out pid); o.Add(pid + "|" + t); } } return true; }, IntPtr.Zero);
        return o.ToArray();
    }
    [StructLayout(LayoutKind.Sequential)] struct Box { public int L, T, R, B; }
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out Box b);
    // How light the title bar of the frontmost of these programs' windows is on the screen, 0 to 255: past the title, before the buttons. -1: no window.
    public static int Bar(int[] ids) {
        IntPtr top = IntPtr.Zero;
        EnumWindows(delegate(IntPtr h, IntPtr p) { uint pid; GetWindowThreadProcessId(h, out pid); var t = new StringBuilder(300); GetWindowText(h, t, 300); if (IsWindowVisible(h) && t.ToString() == "Northstar" && Array.IndexOf(ids, (int)pid) >= 0) { top = h; return false; } return true; }, IntPtr.Zero);
        Box b; if (top == IntPtr.Zero || !GetWindowRect(top, out b)) return -1;
        using (var m = new System.Drawing.Bitmap(40, 6)) { using (var g = System.Drawing.Graphics.FromImage(m)) g.CopyFromScreen((b.L + b.R) / 2, b.T + 12, 0, 0, m.Size);
            int sum = 0; for (int x = 0; x < 40; x++) for (int y = 0; y < 6; y++) { var c = m.GetPixel(x, y); sum += (c.R + c.G + c.B) / 3; } return sum / 240; }
    }
}
'@

# A picture of the whole screen, written into the log as text: what a person would see.
function Shot($name) {
    try {
        Add-Type -AssemblyName System.Windows.Forms, System.Drawing
        $b = [System.Windows.Forms.SystemInformation]::VirtualScreen
        $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
        $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($b.Left, $b.Top, 0, 0, $bmp.Size)
        $codec = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq 'image/jpeg' }
        $quality = New-Object System.Drawing.Imaging.EncoderParameters 1
        $quality.Param[0] = New-Object System.Drawing.Imaging.EncoderParameter ([System.Drawing.Imaging.Encoder]::Quality, [long]60)
        $jpg = "$dir\$name.jpg"; $bmp.Save($jpg, $codec, $quality); $g.Dispose(); $bmp.Dispose()
        $text = [Convert]::ToBase64String([IO.File]::ReadAllBytes($jpg))
        "-----BEGIN PICTURE $name-----"
        for ($i = 0; $i -lt $text.Length; $i += 3000) { $text.Substring($i, [math]::Min(3000, $text.Length - $i)) }
        "-----END PICTURE $name-----"
    } catch { "picture: $name could not be taken ($($_.Exception.Message))" }
}

$temp = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { $env:TEMP }
$dir = Join-Path $temp "ns-window-$PID"; $root = "$dir\Engine"; $data = "$dir\Window"
New-Item -ItemType Directory -Force "$root\web", "$root\config", "$dir\out" | Out-Null
$program = "$dir\northstar.exe"; Copy-Item (Resolve-Path $Exe).Path $program   # under its real name, so that lists show it as they would
# The page: it tells the stand-in behind the door what a script in the window can see and reach, then asks for a second window.
$report = @'
<script>(async () => {
  const q = new URLSearchParams({ from: NAME, cookie: document.cookie || '(none)' });
  try { q.set('version', (await fetch('/api/v1/version')).status); } catch (e) { q.set('version', 'failed'); }
  await fetch('/gw/report?' + q);
  if (NAME === 'first') { const w = window.open('/gw/second'); await fetch('/gw/report?from=opener&got=' + (w ? 'a window' : 'nothing')); }
})();</script>
'@
$look = '<!doctype html><html lang="en"><meta charset="utf-8"><title>A page''s own title, which no list may show</title><style>html{background:#07080d;color:#e8e9f0;font:18px system-ui}body{display:grid;place-items:center;min-height:100vh;margin:0}</style>'
[IO.File]::WriteAllText("$root\web\index.html", "$look<p>The first window of Northstar's window test.</p>" + $report.Replace('NAME', "'first'") + '</html>')
function Switch-Shell($on) { [IO.File]::WriteAllText("$root\config\engine-room.json", $(if ($on) { '{ "door": "new", "shell": "new" }' } else { '{ "door": "new" }' })) }
Switch-Shell $true

$behind = New-Object Notebook $false
$behind.Second = "$look<p>A second window, which the page asked for.</p>" + $report.Replace('NAME', "'second'") + '</html>'
$out = New-Object Notebook $true
$free = New-Object Net.Sockets.TcpListener ([Net.IPAddress]::Loopback, 0); $free.Start(); $port = $free.LocalEndpoint.Port; $free.Stop()
$curl = "$env:SystemRoot\System32\curl.exe"
$script:n = 0
# One request as this Windows account, as any browser or program of the person's would make it: "body|status".
function Ask($path, $headers = @(), $more = @()) {
    $script:n++; $o = "$dir\out\$script:n.txt"
    $a = @('-s', '-m', '10', '-w', '"|%{http_code}"') + $more + @($headers | ForEach-Object { '-H "' + $_ + '"' }) + "http://localhost:$port$path"
    [void](Start-Process $curl -ArgumentList ($a -join ' ') -RedirectStandardOutput $o -WindowStyle Hidden -PassThru -Wait)
    "$(Get-Content $o -Raw)".Trim()
}
function Reports($from) { @($behind.All() | Where-Object { $_ -match "^GET /gw/report\?from=$from[& ]" }) }
function Engines { @(Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" | Where-Object { "$($_.CommandLine)" -like "*ns-window-$PID\Window*" }) }   # by the folder in its start line

$door = Start-Process $program -ArgumentList 'serve', '--root', "`"$root`"", '--port', $port, '--beside', $behind.Port -PassThru -WindowStyle Hidden -RedirectStandardOutput "$dir\out\door.txt"
$window = $null
try {
    Say (Until 15 { Select-String 'listening' "$dir\out\door.txt" -Quiet -ErrorAction SilentlyContinue }) 'the front door is up, with the switch "shell" on'

    '== a browser or a program of the same Windows account, without the window'
    $r = Ask '/' @('Accept: text/html'); Say ($r -match 'Northstar runs in its own window\.' -and $r -match '\|403$' -and $r -notmatch 'first window') 'the page: one calm sentence, and nothing of Northstar' $r
    $r = Ask '/gw/report?from=browser'; Say ($r -match '"error":"Northstar runs in its own window\."\}\|403$') 'an address behind the door: refused' $r
    Say ((Reports 'browser').Count -eq 0) 'and nothing of it reached what is behind the door'
    $r = Ask '/gw/report?from=browser' @('x-northstar-window: 0000000000000000000000000000000000000000000000000000000000000000'); Say ($r -match '\|403$') 'a made-up key opens nothing' $r
    $r = Ask '/gw/report?from=browser' @('Cookie: nsw=0000000000000000000000000000000000000000000000000000000000000000'); Say ($r -match '\|403$') 'and neither does a made-up cookie' $r
    $r = Ask '/api/v1/version'; Say ($r -match '"version".*\|200$') '"is Northstar up?" is still answered: scripts ask it' $r
    Say (Test-Path "$root\secrets\shell-key.txt") 'the door wrote the key of this start where only this account reads it'

    '== the window''s way in, by hand'
    $key = "$(Get-Content "$root\secrets\shell-key.txt" -Raw)".Trim()
    $r = Ask '/gw/report?from=key' @("x-northstar-window: $key") @('-D', "`"$dir\out\head.txt`"")
    $cookie = [regex]::Match("$(Get-Content "$dir\out\head.txt" -Raw)", '(?im)^set-cookie:\s*(nsw=[0-9a-f]{64}); Path=/; HttpOnly; SameSite=Strict\s*$').Groups[1].Value
    Say ($r -match '^ok\|200$' -and $cookie) 'the key is let in and gets a cookie that no script can read and no other site is sent' $r
    $r = Ask '/gw/report?from=cookie' @("Cookie: other=1; $cookie"); Say ($r -match '^ok\|200$') 'from then on the cookie is enough' $r
    $seen = @(Reports 'key') + @(Reports 'cookie')   # a function hands back one thing bare, not as a list of one
    Say ($seen.Count -eq 2 -and -not ($seen -match 'nsw=') -and -not ($seen -match '(?i)x-northstar-window') -and ($seen -match '(?im)^cookie: other=1$')) 'what is behind the door gets the request, and neither the key nor the cookie' ($seen -join ' // ')
    Say ($seen.Count -eq 2 -and -not ($seen -notmatch '(?im)^x-northstar-caller: owner$')) 'and is told that the owner asked'

    '== the switch turned off and on again: it counts at once'
    Switch-Shell $false
    $r = Ask '/' @('Accept: text/html'); Say ($r -match 'first window' -and $r -match '\|200$') 'off: any browser of the account gets the page, as before' $r
    Switch-Shell $true
    $r = Ask '/' @('Accept: text/html'); Say ($r -match '\|403$') 'on: only the window' $r

    '== the window itself'
    # Everything its engine would send beyond this computer goes to the notebook, and stops there.
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--proxy-server=http://127.0.0.1:$($out.Port)"
    $started = Get-Date
    $window = Start-Process $program -ArgumentList 'window', '--root', "`"$root`"", '--port', $port, '--data', "`"$data`"" -PassThru -RedirectStandardOutput "$dir\out\window.txt" -RedirectStandardError "$dir\out\window-err.txt"
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = $null
    $null = $window.Handle   # without this PowerShell forgets how the program ended
    Say (Until 60 { (Reports 'first').Count -gt 0 }) "the window's page reached what is behind the door" "$(Get-Content "$dir\out\window.txt", "$dir\out\window-err.txt" -ErrorAction SilentlyContinue)"
    "    after $([int]((Get-Date) - $started).TotalSeconds) s"
    $first = "$((Reports 'first') | Select-Object -First 1)"
    Say ($first -match 'cookie=%28none%29') 'a script in the page sees no cookie' $first
    Say ($first -match 'version=200') 'the page''s own requests are answered' $first
    Say ($first -notmatch 'nsw=' -and $first -notmatch '(?i)x-northstar-window') 'and what is behind the door got neither key nor cookie from the window'
    Say (Until 30 { (Reports 'second').Count -gt 0 }) 'a window that the page asked for opened, and it is let in too'
    Say ("$(Reports 'second')" -match 'cookie=%28none%29.*version=200') 'with the same rules inside' "$(Reports 'second')"
    Start-Sleep -Seconds 3
    $engines = Engines; $ids = @($window.Id) + @($engines | ForEach-Object { $_.ProcessId })
    $titled = @([OnScreen]::Titled() | Where-Object { $ids -contains [int]($_ -split '\|')[0] })
    Say ($titled.Count -eq 2 -and -not ($titled -notmatch '\|Northstar$')) 'two windows on the screen, both Northstar''s own, and each called "Northstar" and nothing else' ($titled -join ' // ')
    $bar = [OnScreen]::Bar([int[]]$ids)
    Say ($bar -ge 0 -and $bar -lt 90) 'and the title bar is dark, like the page under it' "how light it is, 0 to 255: $bar"
    Say ($engines.Count -gt 0) "the engine runs in the window's own folder ($($engines.Count) processes)"
    $line = "$(($engines | Where-Object { $_.CommandLine -notmatch '--type=' } | Select-Object -First 1).CommandLine)"
    foreach ($a in '--disable-background-networking', '--disable-component-update', '--disable-domain-reliability', '--no-pings', '--disable-sync', 'msSmartScreenProtection') { Say ($line.Contains($a)) "the engine was started with $a" $line }
    Say ((Test-Path "$data\EBWebView") -and -not (Test-Path "$program.WebView2")) 'its files are in that folder, and none beside the program'

    '== a second start'
    $again = Start-Process $program -ArgumentList 'window', '--root', "`"$root`"", '--port', $port, '--data', "`"$data`"" -PassThru -WindowStyle Hidden -Wait
    Say ($again.ExitCode -eq 0 -and (Reports 'first').Count -eq 1 -and -not $window.HasExited) 'ends at once and opens nothing new: the first window is the one' "code $($again.ExitCode), $((Reports 'first').Count) first pages"

    "== idle for $Idle seconds, then what the engine asked for outside this computer"
    Start-Sleep -Seconds $Idle
    Shot 'window'
    $asked = @($out.All() | ForEach-Object { ($_ -split "`n")[0] })
    Say ($asked.Count -eq 0) 'nothing: no address outside this computer' ($asked -join ' // ')

    '== closing it'
    # Windows names one of the two as the process's window. If that is the second one, closing it must leave the first open.
    [void]$window.CloseMainWindow()
    if (-not $window.WaitForExit(4000)) {
        $left = @([OnScreen]::Titled() | Where-Object { [int]($_ -split '\|')[0] -eq $window.Id })
        Say ($left.Count -eq 1) 'closing the second window leaves the first one open' ($left -join ' // ')
        $window.Refresh(); [void]$window.CloseMainWindow()
    }
    Say ($window.WaitForExit(15000) -and $window.ExitCode -eq 0) 'the program ends when its window is closed' "exited: $($window.HasExited)"
    Say (Until 5 { (Engines).Count -eq 0 }) 'and nothing of the engine stays behind' "$((Engines).Count) processes"
    $log = "$(Get-Content "$root\logs\front-door.log" -Raw -ErrorAction SilentlyContinue)"
    Say ($log -match 'window: open at http://localhost:' -and $log -match 'window: closed') 'the log has both ends'
    Say (@($log -split "`n" | Where-Object { $_ -match 'not Northstar''s own window' }).Count -eq 5) 'and the five refusals from above, no more: the window itself was never refused' $log
}
catch { Say $false "the test itself broke: $($_.Exception.Message)" $_.ScriptStackTrace }
finally {
    foreach ($p in $window, $door) { if ($p -and -not $p.HasExited) { try { $p.Kill() } catch {} } }
    Start-Sleep -Seconds 1
    Remove-Item -Recurse -Force -LiteralPath $dir -ErrorAction SilentlyContinue
}
if ($script:bad) { "window: $script:bad failed"; exit 1 }
'window: all ok'
