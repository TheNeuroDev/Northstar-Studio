# Who may come in at the front door (engine-room\src\access.rs), with real Windows accounts and a real service: another
# account, Code's agent account, a program that calls itself tailscaled, and the Tailscale service itself (a stand-in with
# that service's name). It makes two accounts and a service, so it runs only on GitHub's throwaway Windows machine.
param([Parameter(Mandatory = $true)][string]$Exe)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { 'SKIP: makes Windows accounts and a service, so it runs only on GitHub'; exit 3 }
$script:bad = 0
function Say($ok, $what, $got = '') { if ($ok) { "  ok   $what" } else { "  FAIL $what   $got"; $script:bad++ } }

$dir = 'C:\ns-door'; New-Item -ItemType Directory -Force "$dir\Engine\web", "$dir\Engine\config", "$dir\out" | Out-Null
Set-Content "$dir\Engine\web\index.html" '<!doctype html><html lang="en">page</html>'
$curl = "$env:SystemRoot\System32\curl.exe"
$pw = ConvertTo-SecureString ('Aa1!' + [guid]::NewGuid().ToString('N')) -AsPlainText -Force
$who = @{}
foreach ($u in 'nsagent', 'nsother') {
    New-LocalUser $u -Password $pw -ErrorAction Stop | Out-Null
    Add-LocalGroupMember -SID 'S-1-5-32-545' -Member $u -ErrorAction SilentlyContinue
    $who[$u] = New-Object System.Management.Automation.PSCredential("$env:COMPUTERNAME\$u", $pw)
}
$sid = (Get-LocalUser nsagent).SID.Value
function Config($o) { [IO.File]::WriteAllText("$dir\Engine\config\northstar.json", ($o | ConvertTo-Json)) }
[IO.File]::WriteAllText("$dir\Engine\config\agent-sandbox.json", (@{ sid = $sid } | ConvertTo-Json))
Config @{ publicHost = 'studio.example.test'; allowedTailnetUsers = @('friend@example.test') }

# The stand-in for Tailscale: a service of that name that hands on what it gets on 41641, as SYSTEM.
Add-Type -OutputType ConsoleApplication -OutputAssembly "$dir\relay.exe" -ReferencedAssemblies System.ServiceProcess -TypeDefinition @'
using System.Net; using System.Net.Sockets; using System.ServiceProcess; using System.Threading.Tasks;
public class Relay : ServiceBase {
    // Like Tailscale's: the service only starts a second copy of itself, and that one does the work.
    System.Diagnostics.Process p;
    protected override void OnStart(string[] a) { p = System.Diagnostics.Process.Start(System.Reflection.Assembly.GetExecutingAssembly().Location, "/subproc"); }
    protected override void OnStop() { p.Kill(); }
    static void Work() {
        var l = new TcpListener(IPAddress.Loopback, 41641); l.Start();
        while (true) { var c = l.AcceptTcpClient(); var t = Task.Run(async () => {
            using (c) using (var d = new TcpClient()) { await d.ConnectAsync(IPAddress.Loopback, 1250); var s = c.GetStream(); var o = d.GetStream(); await Task.WhenAny(s.CopyToAsync(o), o.CopyToAsync(s)); } }); }
    }
    static void Main(string[] a) { if (a.Length > 0) Work(); else ServiceBase.Run(new Relay { ServiceName = "Tailscale" }); }
}
'@
New-Service Tailscale -BinaryPathName "$dir\relay.exe" | Out-Null; Start-Service Tailscale
Copy-Item $curl "$dir\tailscaled.exe"
# Connects from 127.0.0.2 with a port number of its choice, and asks five seconds later: by then the owner has the same number on 127.0.0.1.
Add-Type -OutputType ConsoleApplication -OutputAssembly "$dir\sameport.exe" -TypeDefinition @'
using System; using System.IO; using System.Net; using System.Net.Sockets; using System.Text;
class P { static void Main(string[] a) {
    var s = new Socket(AddressFamily.InterNetwork, SocketType.Stream, ProtocolType.Tcp);
    s.Bind(new IPEndPoint(IPAddress.Parse("127.0.0.2"), int.Parse(a[0]))); s.Connect(IPAddress.Loopback, 1250); System.Threading.Thread.Sleep(5000);
    var n = new NetworkStream(s); var q = Encoding.ASCII.GetBytes("GET /gw/whoami HTTP/1.1\r\nHost: 127.0.0.1:1250\r\nConnection: close\r\n\r\n"); n.Write(q, 0, q.Length);
    Console.Write(new StreamReader(n).ReadToEnd());
} }
'@

$door = Start-Process (Resolve-Path $Exe) -ArgumentList 'serve', '--root', "$dir\Engine", '--port', '1250', '--beside', '1251' -PassThru -WindowStyle Hidden -RedirectStandardOutput "$dir\out\door.txt"
for ($i = 0; $i -lt 50 -and -not (Select-String 'listening' "$dir\out\door.txt" -Quiet -ErrorAction SilentlyContinue); $i++) { Start-Sleep -Milliseconds 200 }

# The status code and the text of one request. $as: the account that makes it. 503 means let in: nothing is behind this door.
$script:n = 0
function Ask($as, $method, $path, $headers = @(), $port = 1250, $program = $curl, $more = @()) {
    $script:n++; $o = "$dir\out\$script:n.txt"
    $a = @('-s', '-m', '10', '-X', $method, '-w', '"|%{http_code}"') + $more + @($headers | ForEach-Object { '-H "' + $_ + '"' }) + "http://127.0.0.1:$port$path"
    $p = @{ FilePath = $program; ArgumentList = ($a -join ' '); RedirectStandardOutput = $o; WorkingDirectory = $dir; PassThru = $true; Wait = $true }
    if ($as) { $p.Credential = $who[$as] } else { $p.WindowStyle = 'Hidden' }
    [void](Start-Process @p)
    "$(Get-Content $o -Raw)".Trim()
}
$own = 'Origin: http://127.0.0.1:1250'; $tail = 'Host: studio.example.test'
try {
    $r = Ask '' GET '/gw/whoami'; Say ($r -match '"who":"owner".*\|200$') 'the account that runs Northstar is the owner' $r
    $r = Ask '' GET '/' ; Say ($r -match '(?s)page.*\|200$') 'and gets the page' $r
    $r = Ask '' POST '/gw/x' @($own); Say ($r -match '\|503$') 'and may change things from the page' $r

    foreach ($p in '/', '/gw/whoami', '/gw/files') { $r = Ask nsother GET $p; Say ($r -match 'Only the account that runs.*\|403$') "another account may not: $p" $r }
    $r = Ask nsagent GET '/gw/whoami'; Say ($r -match 'Code agent.*\|403$') "Code's agent account may not read" $r
    $r = Ask nsagent POST '/gw/delete' @($own); Say ($r -match '\|403$') 'or change things' $r
    $r = Ask nsagent POST '/gw/notify/send'; Say ($r -match '\|503$') 'but reaches its own few addresses' $r

    # Its tricks: the tailnet name with a made-up login, Tailscale's program name, and the owner's port number.
    $me = 'Tailscale-User-Login: friend@example.test'; $far = 'X-Forwarded-For: 203.0.113.9'
    $r = Ask nsagent GET '/gw/whoami' @($tail, $me, $far); Say ($r -match '\|403$') 'a made-up Tailscale login does not help it' $r
    $r = Ask nsagent GET '/gw/whoami' @($tail, $me, $far) 1250 "$dir\tailscaled.exe"; Say ($r -match '\|403$') 'nor does calling itself tailscaled.exe' $r
    $p = Start-Process "$dir\sameport.exe" -ArgumentList 45123 -Credential $who.nsagent -WorkingDirectory $dir -RedirectStandardOutput "$dir\out\port.txt" -PassThru; Start-Sleep -Seconds 3
    $c = New-Object Net.Sockets.TcpClient (New-Object Net.IPEndPoint ([Net.IPAddress]::Loopback, 45123)); $c.Connect('127.0.0.1', 1250)
    $q = [Text.Encoding]::ASCII.GetBytes("GET /gw/whoami HTTP/1.1`r`nHost: 127.0.0.1:1250`r`n`r`n"); $c.GetStream().Write($q, 0, $q.Length); $b = New-Object byte[] 4096; $mine = [Text.Encoding]::ASCII.GetString($b, 0, $c.GetStream().Read($b, 0, 4096))
    [void]$p.WaitForExit(15000); $c.Close(); $r = "$(Get-Content "$dir\out\port.txt" -Raw)"; Say ($mine -match '^HTTP/1.1 200') 'the owner, with a port number that the agent uses too, is still the owner' $mine
    Say ($r -match '^HTTP/1.1 403') "nor does the port number of the owner's own connection, from another loopback address" $r
    $r = Ask nsagent GET '/gw/whoami' @() 41641; Say ($r -match '\|403$') "nor does going through Tailscale's service from here" $r

    # Through Tailscale's own service
    $r = Ask '' GET '/gw/whoami' @($tail, $me, $far) 41641; Say ($r -match '"login":"friend@example.test"' -and $r -match '"who":"tailnet"' -and $r -match '\|200$') 'a listed account comes in through Tailscale' $r
    $r = Ask '' GET '/gw/whoami' @($tail, 'Tailscale-User-Login: stranger@example.test', $far) 41641; Say ($r -match '\|403$') 'another account of the tailnet does not' $r
    $r = Ask '' GET '/gw/whoami' @($tail, $far) 41641; Say ($r -match '\|403$') 'nor a device without an account' $r
    $here = (Get-NetIPAddress -AddressFamily IPv4 | Where-Object { $_.IPAddress -ne '127.0.0.1' } | Select-Object -First 1).IPAddress
    $r = Ask '' GET '/gw/whoami' @($tail, $me, "X-Forwarded-For: $here") 41641; Say ($r -match '\|403$') "nor this computer itself, while the agent's account is set up" $r
    Rename-Item "$dir\Engine\config\agent-sandbox.json" 'put-away.json'
    $r = Ask '' GET '/gw/whoami' @($tail, $me, "X-Forwarded-For: $here") 41641; Say ($r -match 'At this computer.*\|403$') 'nor without that account: it could be another one of this computer' $r
    Rename-Item "$dir\Engine\config\put-away.json" 'agent-sandbox.json'

    Config @{ allowOtherWindowsUsers = $true }
    $r = Ask nsother GET '/gw/whoami'; Say ($r -match '"who":"other".*\|200$') 'allowOtherWindowsUsers lets the other account in, at once' $r
    $r = Ask nsagent GET '/gw/whoami'; Say ($r -match '\|403$') 'and still not the agent' $r
} finally {
    if (-not $door.HasExited) { $door.Kill() }
    Stop-Service Tailscale -ErrorAction SilentlyContinue
    Get-Content "$dir\Engine\logs\front-door.log" -ErrorAction SilentlyContinue | Select-Object -Last 40
}
if ($bad) { "$bad failed"; exit 1 }
'all passed'
