# The gateway's guards from the 2026-12-19 audit, plus page caching: same-origin rule, allowed host names, who may use Northstar, owner-only switches, body limit, path guard, model
# download targets, junction-safe project listing and zip, import size limit, hashed script/style links.
# No desktop, no engines.   powershell -File tests\audit_guards_test.ps1 [-Net]
# -Net also imports a tiny public GitHub repository with a 100-byte limit (needs the internet).
param([switch]$Net)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Web.Extensions, System.Net.Http, System.Web, System.IO.Compression, System.IO.Compression.FileSystem
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
$gw = Join-Path $PSScriptRoot '..\desktop\gw'
$tmp = Join-Path $env:TEMP "ns-guards-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
$Web = "$tmp\web"; $CodeRoot = "$tmp\code"; $Root = $tmp; $LogDir = $tmp
New-Item -ItemType Directory $Web, "$CodeRoot\demo\sub", "$tmp\outside" | Out-Null
# What gateway.ps1 gives the modules.
$Utf8 = New-Object Text.UTF8Encoding($false); $Json = New-Object Web.Script.Serialization.JavaScriptSerializer
$OriginOk = '^https?://(desk\.example\.ts\.net|127\.0\.0\.1|localhost)(:\d+)?$'
$BodyMax = 1000; $UploadPartial = '\.northstar-upload$'; $LlmJobs = New-Object System.Collections.ArrayList
$Code = 'http://127.0.0.1:9'
function Log($m) {}
. "$gw\door.ps1"
. "$gw\http.ps1"
. "$gw\code.ps1"
$ModelsSrc = [IO.File]::ReadAllText("$gw\models.ps1", $Utf8)
$ast = [Management.Automation.Language.Parser]::ParseInput($ModelsSrc, [ref]$null, [ref]$null)
$dl = $ast.Find({ param($n) $n -is [Management.Automation.Language.AssignmentStatementAst] -and "$($n.Left)" -eq '$ModelDownloadScript' }, $true)
. ([scriptblock]::Create($dl.Extent.Text))
try {
    # ---- same origin ----
    Check "the page's own origin passes (this PC and tailnet)" ((Same-Origin 'http://127.0.0.1:1240' '127.0.0.1:1240') -and (Same-Origin 'https://desk.example.ts.net' 'desk.example.ts.net'))
    Check 'another port on this PC is refused' (-not (Same-Origin 'http://localhost:3000' '127.0.0.1:1240') -and -not (Same-Origin 'http://127.0.0.1:3000' '127.0.0.1:1240'))
    Check 'the Code workspace (port 8443) is refused' (-not (Same-Origin 'https://desk.example.ts.net:8443' 'desk.example.ts.net'))
    Check 'a rebound host name is refused' (-not (Same-Origin 'http://evil.example' 'evil.example'))
    Check 'a sandboxed page (null origin) is refused' (-not (Same-Origin 'null' 'null'))
    # ---- host names (DNS rebinding) ----
    Check 'this PC and the tailnet name are answered' ((Host-Allowed '127.0.0.1:1240') -and (Host-Allowed 'localhost:1240') -and (Host-Allowed 'desk.example.ts.net') -and (Host-Allowed 'localhost'))
    Check 'a rebound host name is not answered' (-not (Host-Allowed 'evil.example') -and -not (Host-Allowed 'evil.example:1240') -and -not (Host-Allowed 'localhost.evil.example'))
    Check 'a look-alike tailnet name is not answered' (-not (Host-Allowed 'desk.example.ts.net.evil.example') -and -not (Host-Allowed 'xdesk.example.ts.net'))
    Check 'no Host header is not answered' (-not (Host-Allowed '') -and -not (Host-Allowed $null))

    # ---- the front door's word (gw\door.ps1): only with its key ----
    $dreq = { param($key) [pscustomobject]@{ Headers = @{ 'X-Northstar-Door' = $key; 'X-Northstar-Caller' = 'owner'; 'X-Northstar-Login' = 'me@example.test' } } }
    Check 'without a key nobody speaks for the front door' ($null -eq (Get-DoorWord (& $dreq '')) -and $null -eq (Get-DoorWord (& $dreq ('a' * 64))))
    New-Item -ItemType Directory -Force "$tmp\secrets" | Out-Null; [IO.File]::WriteAllText("$tmp\secrets\door-key.txt", ('b' * 64))
    Check "a test copy's key counts while its file is there" ((Get-DoorWord (& $dreq ('b' * 64))).who -eq 'owner' -and $null -eq (Get-DoorWord (& $dreq ('B' * 64))) -and $null -eq (Get-DoorWord (& $dreq ('a' * 64))))
    Remove-Item "$tmp\secrets\door-key.txt"; Check 'and no longer after that' ($null -eq (Get-DoorWord (& $dreq ('b' * 64))))
    $DoorKey = 'c' * 64; [IO.File]::WriteAllText("$tmp\secrets\door-key.txt", ('b' * 64)); Check 'behind the front door only the key it handed over counts' ((Get-DoorWord (& $dreq ('c' * 64))).login -eq 'me@example.test' -and $null -eq (Get-DoorWord (& $dreq ('b' * 64)))); $DoorKey = ''

    # ---- who may use Northstar (gw\agentguard.ps1 Test-Access; the caller trace itself needs Windows) ----
    $agSrc = [IO.File]::ReadAllText("$gw\agentguard.ps1", $Utf8)
    $agAst = [Management.Automation.Language.Parser]::ParseInput($agSrc, [ref]$null, [ref]$null)
    foreach ($fn in 'Test-Access', 'Get-TailnetAllowList', 'Test-FromThisPC', 'Get-LocalAddrs', 'Addr-Key') { . ([scriptblock]::Create($agAst.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $fn }, $true).Extent.Text)) }
    $OwnSid = 'S-1-5-21-1-1-1-1001'; $SystemSid = 'S-1-5-18'; function Get-AgentSid { 'S-1-5-21-1-1-1-1002' }
    function Get-CallerInfo($req) { $script:Caller }
    $FromThisPCWhy = 'a program on this PC through the tailnet name'; $LocalAddrs = @{ set = $null; at = [datetime]::MinValue }
    $Far = '192.0.2.7'   # another device (a documentation address: no NIC of the test machine has it)
    $treq = { param($login, $from = $Far) [pscustomobject]@{ Headers = @{ 'Tailscale-User-Login' = $login; 'X-Forwarded-For' = $from } } }
    # This PC's own tailnet account (Get-TailnetOwner reads it from tailscale status; stubbed here).
    $Owner = 'me@example.test'; function Get-TailnetOwner { $script:Owner }
    $OwnerKicks = 0; function Update-TailnetOwner { $script:OwnerKicks++ }; $TailnetOwner = @{ checked = [datetime]::MinValue }
    $NorthstarCfg = @{}
    $Caller = @{ sid = $OwnSid; name = 'msedge' }; Check 'you at this PC are let in' ((Test-Access (& $treq '')) -eq '')
    $Caller = @{ sid = $SystemSid; name = 'tailscaled' }
    Check "empty list: this PC's own tailnet account is let in (any case)" ((Test-Access (& $treq 'Me@Example.test')) -eq '')
    Check 'empty list: another tailnet account or a tagged device is refused (owner only by default)' (((Test-Access (& $treq 'friend@example.test')) -ne '') -and ((Test-Access (& $treq '')) -ne ''))
    Check 'a refused account makes Northstar read its own tailnet account again (signed in with another one?)' ($OwnerKicks -ge 1)
    $NorthstarCfg = @{ allowedTailnetUsers = @('Friend@Example.test') }
    Check 'a listed tailnet account is let in (any case), and the owner still is' (((Test-Access (& $treq 'friend@example.test')) -eq '') -and ((Test-Access (& $treq 'me@example.test')) -eq ''))
    Check 'an unlisted account or a tagged device is refused' (((Test-Access (& $treq 'stranger@example.test')) -ne '') -and ((Test-Access (& $treq '')) -ne ''))
    $NorthstarCfg = @{ allowedTailnetUsers = @('*') }
    Check '["*"]: every tailnet account is let in (as before 2026-12-25)' ((Test-Access (& $treq 'stranger@example.test')) -eq '')
    $NorthstarCfg = @{}; $Owner = ''
    Check "owner unknown (signed out or a tagged PC) and no list: the tailnet is refused (fails closed)" ((Test-Access (& $treq 'me@example.test')) -ne '')
    $Owner = 'me@example.test'; $NorthstarCfg = @{ allowedTailnetUsers = @('Me@Example.test') }
    $Caller = @{ sid = 'S-1-5-21-1-1-1-1005'; name = 'powershell' }; Check 'another Windows user is refused' ((Test-Access (& $treq 'me@example.test')) -ne '')
    $Caller = @{ sid = $SystemSid; name = 'svchost' }; Check 'another SYSTEM program is refused, even with a forged login' ((Test-Access (& $treq 'me@example.test')) -ne '')
    $NorthstarCfg = @{ allowOtherWindowsUsers = $true }; $Caller = @{ sid = 'S-1-5-21-1-1-1-1005'; name = 'powershell' }
    Check 'allowOtherWindowsUsers lets other users in' ((Test-Access (& $treq '')) -eq '')
    $NorthstarCfg = @{}; $Caller = @{ sid = 'S-1-5-21-1-1-1-1002'; name = 'opencode' }; Check "the Code agent's user is left to Test-AgentCaller" ((Test-Access (& $treq '')) -eq '')
    $Caller = $null; $AccessUntraced = $true; Check 'a caller that cannot be traced is let in (no lock-out)' ((Test-Access (& $treq '')) -eq '')
    # A program on this PC coming in through the tailnet name (tailscale serve hands it on as tailscaled, so the agent
    # user would look like your phone): refused while the agent user is set up. Uses this machine's real addresses.
    $mine = @([Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces() | ForEach-Object { $_.GetIPProperties().UnicastAddresses } | ForEach-Object { $_.Address } | Where-Object { -not [Net.IPAddress]::IsLoopback($_) })[0]
    $NorthstarCfg = @{}; $Caller = @{ sid = $SystemSid; name = 'tailscaled' }
    Check "this PC's own address is this PC (its Tailscale address counts the same)" ($mine -and (Test-FromThisPC (& $treq '' $mine.ToString())))
    Check 'loopback, an IPv4-mapped copy of it and no X-Forwarded-For count as this PC (fails closed)' ((Test-FromThisPC (& $treq '' '127.0.0.1')) -and (Test-FromThisPC (& $treq '' '::ffff:127.0.0.1')) -and (Test-FromThisPC (& $treq '' '')) -and (Test-FromThisPC (& $treq '' 'not-an-ip')))
    Check "another tailnet device is not this PC (the last X-Forwarded-For entry counts)" (-not (Test-FromThisPC (& $treq '' $Far)) -and -not (Test-FromThisPC (& $treq '' "127.0.0.1, $Far")))
    Check 'agent user set up: a program here through the tailnet name is refused, even with your login' ((Test-Access (& $treq 'me@example.test' $mine.ToString())) -eq $FromThisPCWhy)
    Check 'your other tailnet devices still get in' ((Test-Access (& $treq 'me@example.test')) -eq '')
    $NorthstarCfg = @{ allowTailnetFromThisPC = $true }; Check 'allowTailnetFromThisPC lets it in again' ((Test-Access (& $treq 'me@example.test' $mine.ToString())) -eq '')
    $NorthstarCfg = @{}; function Get-AgentSid { $null }; Check 'no agent user: nothing to tell apart, so it gets in (as before)' ((Test-Access (& $treq 'me@example.test' $mine.ToString())) -eq '')
    function Get-AgentSid { 'S-1-5-21-1-1-1-1002' }; $Caller = $null   # the page checks below send real requests: untraced, as before
    # The deploy scripts on the desktop itself must not use the tailnet name either (scripts\northstar-config.ps1).
    New-Item -ItemType Directory "$tmp\repo\scripts" | Out-Null; Copy-Item (Join-Path $PSScriptRoot '..\scripts\northstar-config.ps1') "$tmp\repo\scripts\"
    $urlFor = { param($ssh) [IO.File]::WriteAllText("$tmp\repo\northstar.config.json", (@{ desktopSsh = $ssh; publicUrl = 'https://desk.example.ts.net' } | ConvertTo-Json)); (. "$tmp\repo\scripts\northstar-config.ps1").publicUrl }
    Check 'deploy scripts: this PC by its own address, another PC by its tailnet name' ((& $urlFor 'local') -eq 'http://127.0.0.1:1240' -and (& $urlFor 'me@desk.example.test') -eq 'https://desk.example.ts.net')
    # ---- owner-only switches (gw\code.ps1 Get-RiskyCodeChange; Test-RiskyChangeAllowed in gw\setup.ps1 needs the PC) ----
    $safe = [ordered]@{ fence = $true; admin = $false; bash = 'ask'; webfetch_ask = $true; folders = @(@{ path = 'D:\Docs'; write = $false }) }
    $wide = [ordered]@{ fence = $false; admin = $true; bash = 'allow'; webfetch_ask = $false; folders = @(@{ path = 'D:\Docs'; write = $true }) }
    Check 'loosening the wall is owner-only' (((Get-RiskyCodeChange @{ fence = $false } $safe) -ne '') -and ((Get-RiskyCodeChange @{ admin = $true } $safe) -ne '') -and ((Get-RiskyCodeChange @{ bash = 'allow' } $safe) -ne ''))
    Check 'opening web pages without asking is owner-only; asking again works from anywhere' (((Get-RiskyCodeChange @{ webfetch_ask = $false } $safe) -ne '') -and ((Get-RiskyCodeChange @{ webfetch_ask = $true } $wide) -eq '') -and ((Get-RiskyCodeChange @{ webfetch_ask = $false } $wide) -eq ''))
    Check 'a new folder or write access is owner-only' (((Get-RiskyCodeChange @{ folders = @(@{ path = 'C:\Windows'; write = $true }) } $safe) -ne '') -and ((Get-RiskyCodeChange @{ folders = @(@{ path = 'd:\docs\'; write = $true }) } $safe) -ne ''))
    Check 'a program add-on is owner-only, a remote one is not' (((Get-RiskyCodeChange @{ mcp_add = @{ name = 'x'; command = 'x.exe' } } $safe) -ne '') -and ((Get-RiskyCodeChange @{ mcp_add = @{ name = 'x'; url = 'https://x.example' } } $safe) -eq ''))
    Check 'tightening and unchanged settings work from anywhere' (((Get-RiskyCodeChange @{ fence = $true; admin = $false; bash = 'ask'; folders = @() } $wide) -eq '') -and ((Get-RiskyCodeChange @{ fence = $true; folders = @(@{ path = 'D:\Docs'; write = $false }) } $safe) -eq '') -and ((Get-RiskyCodeChange @{ websearch = $true } $safe) -eq ''))

    # ---- path guard ----
    [IO.File]::WriteAllText("$tmp\outside\secret.txt", 'secret'); [IO.File]::WriteAllText("$CodeRoot\demo\sub\a.txt", 'a')
    cmd /c mklink /J "$CodeRoot\demo\link" "$tmp\outside" | Out-Null
    cmd /c mklink /J "$CodeRoot\demo\loop" "$CodeRoot\demo" | Out-Null
    Check 'a normal path is allowed' ((Inside "$CodeRoot\demo" 'sub/a.txt') -like '*\demo\sub\a.txt')
    Check '.. is refused' ($null -eq (Inside "$CodeRoot\demo" '../../outside/secret.txt'))
    Check 'a path through a junction is refused' ($null -eq (Inside "$CodeRoot\demo" 'link/secret.txt'))
    $r = Code-Files "$CodeRoot\demo" 100
    Check 'the project list does not follow links' ($r.count -eq 1 -and $r.rows[0].p -eq 'sub/a.txt')

    # ---- model download targets (no request leaves this PC: each is refused first) ----
    $l = New-Object Net.HttpListener; $port = $(. (Join-Path $PSScriptRoot 'scratch_gateway.ps1'); Free-Port); $l.Prefixes.Add("http://127.0.0.1:$port/"); $l.Start()
    foreach ($h in '127.0.0.1', 'localhost', '[::1]', '[::ffff:127.0.0.1]', '0.0.0.0', '169.254.1.1', '10.0.0.1', '192.168.1.1', '100.100.0.0') {
        $s = [hashtable]::Synchronized(@{ bytes = [long]0; total = [long]0; error = $null; cancel = $false; stage = '' })
        & $ModelDownloadScript "http://${h}:$port/x.gguf" "$tmp\x.gguf" '' ([long]0) $s $false 5
        Check "download from $h is refused ($($s.error))" ($s.error -match $(if ($h -eq '0.0.0.0') { 'not allowed|looked up' } else { 'not allowed|are off' }))   # Windows itself won't look up 0.0.0.0
    }
    $l.Stop()

    # ---- a local server that uses the real page, asset and body code ----
    [IO.File]::WriteAllText("$Web\a.js", 'one'); [IO.File]::WriteAllText("$Web\a.css", 'x')
    [IO.File]::WriteAllText("$Web\index.html", '<html lang="en"><link rel="stylesheet" href="/a.css"><script src="/a.js"></script><script src="/gw/ui.js"></script></html>')
    $script:PageCfg = [ordered]@{ labels = [ordered]@{ a = 'Model </script><b>$1' }; brand = [ordered]@{ appName = 'Northstar'; accent = '#22c55e' } }; function Get-PageConfig { if (-not $script:PageCfg) { throw 'broken config' }; $script:PageCfg }
    $l = New-Object Net.HttpListener; $l.Prefixes.Add("http://127.0.0.1:$port/"); $l.Start()
    function Handle($ctx) {
        $p = $ctx.Request.Url.AbsolutePath
        if ($p -eq '/') { Send-Page $ctx } elseif ($p -eq '/post') { Send-Json $ctx 200 @{ n = (Read-Body $ctx).Length } } else { Send-Asset $ctx "$Web$($p -replace '/', '\')" }
    }
    $http = New-Object Net.Http.HttpClient; $http.Timeout = [TimeSpan]::FromSeconds(15)
    $ask = {
        param($method, $path, $body, $etag, [bool]$chunked, [bool]$gzip)
        $m = New-Object Net.Http.HttpRequestMessage((New-Object Net.Http.HttpMethod $method), "http://127.0.0.1:$port$path")
        if ($gzip) { [void]$m.Headers.TryAddWithoutValidation('Accept-Encoding', 'gzip, deflate, br') }
        if ($body) { $m.Content = New-Object Net.Http.ByteArrayContent(, $body); if ($chunked) { $m.Headers.TransferEncodingChunked = $true } }
        if ($etag) { [void]$m.Headers.TryAddWithoutValidation('If-None-Match', $etag) }
        $t = $http.SendAsync($m); $c = $l.GetContextAsync(); $end = (Get-Date).AddSeconds(10)
        if ($c.Wait(5000)) { Begin-Request $c.Result }
        while (-not $t.IsCompleted -and (Get-Date) -lt $end) { Tick-BodyWatches; Reap-Waits; Start-Sleep -Milliseconds 10 }
        $t.Result
    }
    $r = & $ask 'GET' '/'; $html = $r.Content.ReadAsStringAsync().Result; $etag = "$($r.Headers.ETag)"
    $js = [regex]::Match($html, '/a\.js\?v=[0-9a-f]{12}').Value
    Check 'the page links its scripts and styles by content hash' ($js -and $html -match '/a\.css\?v=')
    # The page's first paint is yours: the color on <html> and the settings inside the page, not in a request after it.
    $in = [regex]::Match($html, '<script>window\.NORTHSTAR_UI = (.*?);</script>').Groups[1].Value
    Check 'your color and settings are inside the page, not asked for afterwards' ($html.StartsWith('<html lang="en" data-accent style="--accent:#22c55e">') -and $html -notmatch '/gw/ui\.js' -and $in -and ($in | ConvertFrom-Json).brand.accent -eq '#22c55e')
    Check 'a name with </script> in it stays text' ($in -notmatch '<' -and ($in | ConvertFrom-Json).labels.a -eq 'Model </script><b>$1')
    $PageCfg.brand.accent = '#fff;}body{x'; $r2 = & $ask 'GET' '/' $null $etag; $h2 = $r2.Content.ReadAsStringAsync().Result
    Check 'other settings make a new page (no 304), and only a real color goes on it' ([int]$r2.StatusCode -eq 200 -and $h2.StartsWith('<html lang="en">'))
    $keep = $PageCfg; $script:PageCfg = $null
    Check 'settings that cannot be read: the page still comes, and asks /gw/ui.js itself' ((& $ask 'GET' '/').Content.ReadAsStringAsync().Result -match '"/gw/ui\.js"')
    $script:PageCfg = $keep; $PageCfg.brand.accent = '#22c55e'
    Check 'the page itself is checked on every visit' ("$($r.Headers.CacheControl)" -eq 'no-cache')
    Check 'an unchanged page answers 304' ([int](& $ask 'GET' '/' $null $etag).StatusCode -eq 304)
    Check 'a current file is cached for good' ("$((& $ask 'GET' $js).Headers.CacheControl)" -match 'immutable')
    Check 'a file without its hash is checked each time' ("$((& $ask 'GET' '/a.js').Headers.CacheControl)" -eq 'no-cache')
    [IO.File]::WriteAllText("$Web\a.js", 'two')
    Check 'an old hash is not cached' ("$((& $ask 'GET' $js).Headers.CacheControl)" -eq 'no-cache')
    $r = & $ask 'GET' '/' $null $etag
    Check 'a changed file changes the page, so a deploy shows at once' ([int]$r.StatusCode -eq 200 -and $r.Content.ReadAsStringAsync().Result -notmatch [regex]::Escape($js))
    Check 'a small body arrives' ((& $ask 'POST' '/post' (New-Object byte[] 900)).Content.ReadAsStringAsync().Result -match '900')
    Check 'a declared big body gets 413' ([int](& $ask 'POST' '/post' (New-Object byte[] 2000)).StatusCode -eq 413)
    Check 'a big body without a declared size gets 413' ([int](& $ask 'POST' '/post' (New-Object byte[] 2000) $null $true).StatusCode -eq 413)
    # ---- compression: text answers go out gzipped when the browser accepts it (a phone on the Tailscale relay) ----
    $unzip = { param($r) $gs = New-Object IO.Compression.GZipStream((New-Object IO.MemoryStream(, $r.Content.ReadAsByteArrayAsync().Result)), [IO.Compression.CompressionMode]::Decompress); $o = New-Object IO.MemoryStream; $gs.CopyTo($o); $Utf8.GetString($o.ToArray()) }
    $bigJs = 'var x = "' + ('northstar ' * 400) + '";'
    [IO.File]::WriteAllText("$Web\b.js", $bigJs)
    [IO.File]::WriteAllText("$Web\index.html", '<script src="/b.js"></script>' + ('<!-- padding -->' * 100))
    $r = & $ask 'GET' '/' $null $null $false $true
    $bjs = [regex]::Match((& $unzip $r), '/b\.js\?v=[0-9a-f]{12}').Value
    Check 'the page goes out gzipped to a browser that accepts it, and still links by hash' ("$($r.Content.Headers.ContentEncoding)" -eq 'gzip' -and $bjs -and "$($r.Headers.Vary)" -match 'Accept-Encoding')
    $gzTag = "$($r.Headers.ETag)"
    Check 'the gzipped page has its own tag, and answers 304 to it' ($gzTag -match '-gz"$' -and [int](& $ask 'GET' '/' $null $gzTag $false $true).StatusCode -eq 304)
    $r = & $ask 'GET' $bjs $null $null $false $true
    Check 'a script goes out gzipped, unpacks to the same file, and is cached for good' ("$($r.Content.Headers.ContentEncoding)" -eq 'gzip' -and (& $unzip $r) -eq $bigJs -and "$($r.Headers.CacheControl)" -match 'immutable' -and $r.Content.Headers.ContentLength -lt $bigJs.Length / 4)
    Check 'an unchanged gzipped script answers 304' ([int](& $ask 'GET' $bjs $null "$($r.Headers.ETag)" $false $true).StatusCode -eq 304)
    $r = & $ask 'GET' $bjs
    Check 'a browser that does not ask for gzip gets the plain file' (-not "$($r.Content.Headers.ContentEncoding)" -and $r.Content.ReadAsStringAsync().Result -eq $bigJs)
    $r = & $ask 'GET' '/a.js' $null $null $false $true
    Check 'a tiny file is not compressed' (-not "$($r.Content.Headers.ContentEncoding)" -and $r.Content.ReadAsStringAsync().Result -eq 'two')
    [IO.File]::WriteAllText("$Web\b.js", $bigJs.Replace('northstar', 'northstaR'))
    $r = & $ask 'GET' '/b.js' $null $null $false $true
    Check 'a changed script is compressed again (never an old copy)' ((& $unzip $r) -cmatch 'northstaR' -and (& $unzip $r) -cnotmatch 'northstar ')

    # ---- project zip: neither folder nor file links (a file link needs admin or Developer Mode to make) ----
    cmd /c "mklink `"$CodeRoot\demo\file-link.txt`" `"$tmp\outside\secret.txt`" 2>nul" | Out-Null
    $made = Test-Path -LiteralPath "$CodeRoot\demo\file-link.txt"
    $t = $http.GetAsync("http://127.0.0.1:$port/zip"); & $ZipScript $l.GetContextAsync().Result @("$CodeRoot\demo") 'demo.zip'
    $z = New-Object IO.Compression.ZipArchive($t.Result.Content.ReadAsStreamAsync().Result)
    $names = @($z.Entries | ForEach-Object { $_.FullName }); $z.Dispose()
    Check "the project zip holds only the project's own files (file link tested: $made)" (($names -join '|') -eq 'demo/sub/a.txt')
    $l.Stop()

    # ---- deploy.ps1 says that the gateway restarts only when a gateway file is new or changed, in whatever order each computer lists them ----
    $d = [IO.File]::ReadAllText((Join-Path $PSScriptRoot '..\scripts\deploy.ps1'), $Utf8); $i = $d.IndexOf('$hashCmd = '); $said = [scriptblock]::Create($d.Substring($i, $d.IndexOf('if ($restart) { Write-Host', $i) - $i) + '$restart')
    $Src = "$tmp\new"; $DR = "$tmp\live"; $WebOnly = $false; function Remote($c) { & ([scriptblock]::Create($c)) | Sort-Object -Descending }
    foreach ($x in $Src, $DR) { New-Item -ItemType Directory -Force "$x\gw" | Out-Null; foreach ($n in 'gateway', 'llm-config', 'gw\picker', 'gw\picker-audio') { [IO.File]::WriteAllText("$x\$n.ps1", "# $n") } }
    [IO.File]::WriteAllText("$DR\gw\gone.ps1", '# no longer in the repo'); Check 'deploy: the same gateway files, listed in another order: no restart' (-not (& $said))
    [IO.File]::WriteAllText("$Src\gw\picker.ps1", '# changed'); Check 'deploy: a changed one: restart' (& $said)
    Copy-Item "$Src\gw\picker.ps1" "$DR\gw\"; [IO.File]::WriteAllText("$Src\gw\more.ps1", '# new'); Check 'deploy: a new one: restart' (& $said)

    if ($Net) {
        $sync = [hashtable]::Synchronized(@{ stage = ''; error = $null; bytes = 0 }); New-Item -ItemType Directory "$CodeRoot\imp" | Out-Null
        & $ImportScript 'octocat' 'Hello-World' 'master' "$CodeRoot\imp" $sync 100
        Check "an import over the limit is stopped ($($sync.error))" ($sync.error -match 'import limit')
        $sync = [hashtable]::Synchronized(@{ stage = ''; error = $null; bytes = 0 })
        & $ImportScript 'octocat' 'Hello-World' 'master' "$CodeRoot\imp" $sync 10MB
        Check "an import under the limit works ($($sync.error))" ($sync.stage -eq 'done' -and (Test-Path "$CodeRoot\imp\README"))
    }
} finally {
    foreach ($j in "$CodeRoot\demo\link", "$CodeRoot\demo\loop") { if (Test-Path -LiteralPath $j) { [IO.Directory]::Delete($j) } }   # the links only
    Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
}
if ($fails) { "audit_guards_test: $fails FAILED"; exit 1 } else { 'audit_guards_test: all passed' }
