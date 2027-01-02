# Private web search settings (llm-config.ps1 Get-SearchSettings, Merge-SearchSettings, Test-SearchProxy): off and Tor
# by default, bad values fall back, a proxy route with no address falls back to Tor (never the home connection). The
# same checks as tools\search_helper.py clean_settings (tests\search_helper_test.py).
# No desktop, no GPU: powershell -NoProfile -ExecutionPolicy Bypass -File tests\search_settings_test.ps1
$ErrorActionPreference = 'Stop'
. (Join-Path (Split-Path -Parent $PSScriptRoot) 'desktop\llm-config.ps1')
$tmp = Join-Path $env:TEMP ("northstar-search-test-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force $tmp | Out-Null
$SearchSettingsFile = "$tmp\search.json"
$fails = 0
function Check($name, $ok) { if ($ok) { Write-Host "  ok   $name" } else { Write-Host "  FAIL $name"; $script:fails++ } }
try {
    $s = Get-SearchSettings
    Check 'no file: off, Tor, preview on' (-not $s.enabled -and $s.route -eq 'tor' -and $s.preview -and $s.fetch)
    Check 'pages through a proxy at home: not by default' ($s.proxyPages -is [bool] -and -not $s.proxyPages)
    Check 'default engines' ((@($s.engines) -join ',') -eq 'duckduckgo,brave,bing')

    [IO.File]::WriteAllText($SearchSettingsFile, '{"enabled":"yes","route":"vpn","engines":["evil","brave","brave"],"perMinute":999,"chatPages":true,"proxy":"ftp://x:1"}')
    $s = Get-SearchSettings
    Check 'bad values fall back' (-not $s.enabled -and $s.route -eq 'tor' -and $s.perMinute -eq 10 -and $s.chatPages -eq 2 -and $s.proxy -eq '')
    Check 'unknown engines dropped, no repeats' ((@($s.engines) -join ',') -eq 'brave')

    [IO.File]::WriteAllText($SearchSettingsFile, '{"enabled":true,"route":"proxy","proxy":""}')
    $s = Get-SearchSettings
    Check 'proxy route without an address falls back to Tor' ($s.enabled -and $s.route -eq 'tor')

    [IO.File]::WriteAllText($SearchSettingsFile, [char]0xFEFF + '{"route":"proxy","proxy":"socks5h://10.0.0.1:1080","chatPages":0}')
    $s = Get-SearchSettings
    Check 'a BOM is fine; proxy kept; 0 pages allowed' ($s.route -eq 'proxy' -and $s.proxy -eq 'socks5h://10.0.0.1:1080' -and $s.chatPages -eq 0)

    [IO.File]::WriteAllText($SearchSettingsFile, 'not json')
    Check 'unreadable file: defaults' (-not (Get-SearchSettings).enabled)

    foreach ($p in 'socks5h://127.0.0.1:1080', 'socks5://h.example:9050', 'http://10.64.0.1:1080', 'https://proxy.example:443') { Check "proxy accepted: $p" (Test-SearchProxy $p) }
    foreach ($p in 'socks5h://host', 'ftp://h:1', 'http://h:1/path', 'http://h:1/?q=1', 'javascript:alert(1)', '') { Check "proxy refused: '$p'" (-not (Test-SearchProxy $p)) }

    $m = Merge-SearchSettings (Get-SearchSettings) ($LlmSer.DeserializeObject('{"enabled":true,"proxyPages":true,"preview":false,"engines":["github","mdn"],"idleStopMin":30}'))
    Save-SearchSettings $m
    $s = Get-SearchSettings
    Check 'save and read back' ($s.enabled -and $s.proxyPages -and -not $s.preview -and (@($s.engines) -join ',') -eq 'github,mdn' -and $s.idleStopMin -eq 30)
    Check 'saved file has no BOM' ([IO.File]::ReadAllBytes($SearchSettingsFile)[0] -eq [byte][char]'{')
    Check 'engine list matches the helper' ((@($SearchEngines) -join ',') -eq 'duckduckgo,brave,bing,google,qwant,stackoverflow,github,mdn,pypi')

    # setup-search.ps1's downloads: a file that is gone from the first address comes from the second (Tor's site keeps only
    # the newest version, its archive all), and only the file with the pinned SHA-256 is ever taken.
    $e = $null; $ast = [Management.Automation.Language.Parser]::ParseFile((Join-Path (Split-Path -Parent $PSScriptRoot) 'desktop\tools\setup-search.ps1'), [ref]$null, [ref]$e)
    $get = $ast.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Get-Checked' }, $true)
    Check 'setup has one checked download' ([bool]$get)
    if ($get) {
        . ([scriptblock]::Create($get.Extent.Text))
        [IO.File]::WriteAllText("$tmp\right.bin", 'the pinned file'); [IO.File]::WriteAllText("$tmp\wrong.bin", 'another file')
        $sha = (Get-FileHash -Algorithm SHA256 -LiteralPath "$tmp\right.bin").Hash
        $right, $wrong, $gone = foreach ($n in 'right', 'wrong', 'gone') { ([Uri]"$tmp\$n.bin").AbsoluteUri }
        Get-Checked 'X' @($gone, $right) $sha "$tmp\got.bin"
        Check 'gone from the first address: taken from the second' ([IO.File]::ReadAllText("$tmp\got.bin") -eq 'the pinned file')
        Get-Checked 'X' @($wrong, $right) $sha "$tmp\got.bin"
        Check 'another file at the first address: taken from the second' ([IO.File]::ReadAllText("$tmp\got.bin") -eq 'the pinned file')
        $said = ''; try { Get-Checked 'X' @($gone, $wrong) $sha "$tmp\got.bin" } catch { $said = $_.Exception.Message }
        Check 'nowhere the right file: stops, and keeps none' ($said -match 'SHA-256' -and -not (Test-Path -LiteralPath "$tmp\got.bin"))
    }
    $runs = @($ast.FindAll({ param($n) $n -is [Management.Automation.Language.CommandAst] }, $true) | ForEach-Object { $_.CommandElements[0].Extent.Text })
    Check 'no download goes round that check' (@($runs | Where-Object { $_ -match 'curl|WebRequest|RestMethod' }).Count -eq 1)
    Check 'Windows'' own tar by its full path, never another one' (@($runs | Where-Object { $_ -match 'tar\.exe' }).Count -eq 2 -and @($runs | Where-Object { $_ -eq 'tar.exe' }).Count -eq 0)
    Check 'Tor also from its archive' (@($ast.FindAll({ param($n) $n -is [Management.Automation.Language.ExpandableStringExpressionAst] -and $n.Value -like 'https://archive.torproject.org/tor-package-archive/torbrowser/$TorVersion/*' }, $true)).Count -eq 1)

    # Where the running workspace searches (Search-SettingsOut in gw\search.ps1): a change reaches Code at its next start
    # only, so until then the page must hear that Code isn't private yet.
    Add-Type -AssemblyName System.Net.Http   # as gateway.ps1 does before it loads gw\*.ps1
    . (Join-Path (Split-Path -Parent $PSScriptRoot) 'desktop\gw\search.ps1')
    function Port-Listening($u) { $false }
    $script:wsUp = $true; function Engine-Ready($e) { $script:wsUp }
    $Root = $tmp; New-Item -ItemType Directory -Force "$tmp\logs" | Out-Null; $note = "$tmp\logs\opencode-search.txt"
    Remove-Item $SearchSettingsFile; $s = Get-SearchSettings; [IO.File]::WriteAllText($note, (Get-SearchCodeSig $s))
    $o = Search-SettingsOut; Check 'off, Code started that way: usual search, nothing waits' ($o.code -eq 'usual' -and -not $o.codeWaits)
    $s.enabled = $true; Save-SearchSettings $s
    $o = Search-SettingsOut; Check 'turned on while Code runs: Code is still on its usual search, and that is said' ($o.enabled -and $o.code -eq 'usual' -and $o.codeWaits)
    [IO.File]::WriteAllText($note, (Get-SearchCodeSig $s))
    $o = Search-SettingsOut; Check 'after its restart Code is private' ($o.code -eq 'private' -and -not $o.codeWaits)
    $s.route = 'direct'; Save-SearchSettings $s; Check 'another route needs no restart' (-not (Search-SettingsOut).codeWaits)
    $s.preview = $false; Save-SearchSettings $s; Check 'asking before each search is OpenCode''s: needs one' ((Search-SettingsOut).codeWaits)
    Remove-Item $note; $o = Search-SettingsOut; Check 'no note (Code started before an update): never called private' ($o.code -eq 'usual' -and $o.codeWaits)
    $script:wsUp = $false; $o = Search-SettingsOut; Check 'Code not running: nothing waits' ($o.code -eq 'off' -and -not $o.codeWaits)

    # A helper that still runs when the gateway starts is from before an update: it ends, and nobody else's program does.
    $script:ended = @(); $script:looked = 0
    function Log($t) { }
    function Stop-Process { param($Id, [switch]$Force, $ErrorAction) $script:ended += $Id }
    function Get-CimInstance { param($ClassName, $Filter, $ErrorAction) $script:looked++; @(
        @{ ProcessId = 11; CommandLine = "`"$Root\search\.venv\Scripts\python.exe`" -I `"$Root\tools\search_helper.py`" --root `"$Root`"" }, @{ ProcessId = 12; CommandLine = "python.exe -I `"$($Root.ToUpperInvariant())\tools\searxng_launch.py`" --src x" },
        @{ ProcessId = 13; CommandLine = 'python.exe -I "C:\Another\tools\search_helper.py" --root "C:\Another"' }, @{ ProcessId = 14; CommandLine = $null }, @{ ProcessId = 15; CommandLine = 'python.exe mine.py' }) }
    Stop-OldSearchHelper; Check 'no helper runs: nothing is looked for' ($script:looked -eq 0)
    function Port-Listening($u) { $true }
    Stop-OldSearchHelper; Check 'a helper from before the update ends, and no other program' (($script:ended -join ',') -eq '11,12')
} finally { Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue }
if ($fails) { Write-Host "search_settings_test: $fails failed"; exit 1 } else { Write-Host 'search_settings_test: all passed'; exit 0 }
