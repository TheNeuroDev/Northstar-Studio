# Phone and laptop access, gateway side (desktop\gw\remote.ps1): reading Tailscale's status and serve JSON, which links
# get through, the saved tailnet name, and who may start a step. No Tailscale, no network: fake JSON and stand-ins.
#   powershell -File tests\remote_test.ps1
$ErrorActionPreference = 'Stop'
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
$desk = Join-Path (Split-Path -Parent $PSScriptRoot) 'desktop'
. "$desk\gw\remote.ps1"

# ---- status ----
$st = Read-TsStatus @'
{ "BackendState": "Running", "Self": { "HostName": "DESKTOP-TEST", "DNSName": "desktop-test.example-tailnet.ts.net." },
  "Peer": { "nodekey:a": { "HostName": "phone-1", "DNSName": "phone-1.example-tailnet.ts.net.", "OS": "iOS", "Online": true },
            "nodekey:b": { "HostName": "", "DNSName": "laptop-1.example-tailnet.ts.net.", "OS": "windows", "Online": false },
            "nodekey:c": { "HostName": "a-phone", "OS": "android", "Online": false } } }
'@
Check 'status: state, name and tailnet name (no trailing dot)' ($st.state -eq 'Running' -and $st.name -eq 'DESKTOP-TEST' -and $st.host -eq 'desktop-test.example-tailnet.ts.net')
Check 'status: devices, online first, a missing HostName taken from DNSName' ((@($st.devices | ForEach-Object { $_.name }) -join ',') -eq 'phone-1,a-phone,laptop-1' -and $st.devices[0].online -and -not $st.devices[2].online)
$st = Read-TsStatus '{ "BackendState": "NeedsLogin", "Self": null, "Peer": null }'
Check 'status: not signed in, no devices' ($st.state -eq 'NeedsLogin' -and $st.host -eq '' -and @($st.devices).Count -eq 0)
Check 'status: text that is not Tailscale JSON gives nothing' ($null -eq (Read-TsStatus 'failed to connect to local tailscaled') -and $null -eq (Read-TsStatus '{"x":1}'))

# ---- this PC's own tailnet account (who gets in through the tailnet by default: gw\agentguard.ps1) ----
$own = '{ "BackendState": "Running", "Self": { "HostName": "DESKTOP-TEST", "UserID": 12345 }, "User": { "12345": { "ID": 12345, "LoginName": "You@Example.test" }, "678": { "ID": 678, "LoginName": "friend@example.test" } } }'
Check "owner: the account this PC is signed in with, in lower case" ((Read-TsOwner $own) -eq 'you@example.test')
Check 'owner: a tagged PC belongs to no account' ((Read-TsOwner '{ "BackendState": "Running", "Self": { "UserID": 9, "Tags": ["tag:server"] }, "User": { "9": { "LoginName": "tagged-devices" } } }') -eq '')
Check "owner: the tagged-devices placeholder account is nobody's" ((Read-TsOwner '{ "BackendState": "Running", "Self": { "UserID": 9 }, "User": { "9": { "LoginName": "tagged-devices" } } }') -eq '')
Check 'owner: signed out, unknown user or not JSON gives nothing' (((Read-TsOwner '{ "BackendState": "NeedsLogin", "Self": { "UserID": 12345 }, "User": { "12345": { "LoginName": "you@example.test" } } }') -eq '') -and ((Read-TsOwner '{ "BackendState": "Running", "Self": { "UserID": 1 }, "User": { "2": { "LoginName": "x@example.test" } } }') -eq '') -and ((Read-TsOwner 'not json') -eq ''))

# ---- serve ----
$sv = Read-TsServe '{ "TCP": { "443": { "HTTPS": true } }, "Web": { "desktop-test.example-tailnet.ts.net:443": { "Handlers": { "/": { "Proxy": "http://127.0.0.1:1240" } } } } }' 1240
Check 'serve: 443 to this gateway counts as shared, no funnel' ($sv.shared -and -not $sv.funnel)
$sv = Read-TsServe '{ "Web": { "desktop-test.example-tailnet.ts.net:8443": { "Handlers": { "/": { "Proxy": "http://127.0.0.1:4097" } } } } }' 1240
Check 'serve: only Code''s 8443 entry is not shared' (-not $sv.shared)
$sv = Read-TsServe '{ "Web": { "h.ts.net:443": { "Handlers": { "/": { "Proxy": "http://127.0.0.1:1240" } } } }, "AllowFunnel": { "h.ts.net:443": true } }' 1240
Check 'serve: funnel on is seen' ($sv.shared -and $sv.funnel)
$sv = Read-TsServe '' 1240
Check 'serve: nothing set up' (-not $sv.shared -and -not $sv.funnel)

# ---- links ----
Check 'link: the sign-in URL from tailscale up' ((Get-TsUrl '"https://login.tailscale.com/a/0123456789ab"' '*') -eq 'https://login.tailscale.com/a/0123456789ab')
Check 'link: the HTTPS consent line from tailscale serve' ((Get-TsUrl '         https://login.tailscale.com/f/serve?node=n0123' '*tailscale.com') -eq 'https://login.tailscale.com/f/serve?node=n0123')
Check 'link: the tailnet address is not taken for the consent link' ((Get-TsUrl 'Available within your tailnet: https://h.example-tailnet.ts.net/' '*tailscale.com') -eq '')
Check 'link: no http, no javascript, nothing over 300 characters' ((Get-TsUrl 'http://login.tailscale.com/a/1 javascript:alert(1)' '*') -eq '' -and (Get-TsUrl ('https://login.tailscale.com/' + ('a' * 300)) '*') -eq '')
Check 'error: the last line, cut to 300 characters' ((Get-TsError "x`n  `nlast one  `n") -eq 'last one' -and (Get-TsError ('e' * 400)).Length -eq 300 -and (Get-TsError '') -eq '')

# ---- the saved tailnet name ----
$saved = $null; $PublicHost = ''; $OriginOk = ''
function Set-NorthstarCfg($c) { $script:saved = $c; return '' }
function Log($m) {}
$Remote.newHost = 'desktop-test.example-tailnet.ts.net'; Use-RemoteHost
Check 'share done: publicHost saved and the Origin check takes the new address at once' ($saved.publicHost -eq 'desktop-test.example-tailnet.ts.net' -and $PublicHost -eq $saved.publicHost -and 'https://desktop-test.example-tailnet.ts.net' -match $OriginOk -and 'https://evil.test' -notmatch $OriginOk -and -not $Remote.newHost)
$saved = $null; $Remote.newHost = 'bad host/x'; Use-RemoteHost
Check 'share done: a name that is not a host name is not saved' ($null -eq $saved -and $PublicHost -eq 'desktop-test.example-tailnet.ts.net')

# The front door shared it and saved the name itself: this gateway only has to know it.
$saved = $null; Set-RemoteHost 'other-test.example-tailnet.ts.net'
Check 'a name from the front door counts at once and is not saved again' ($PublicHost -eq 'other-test.example-tailnet.ts.net' -and 'https://other-test.example-tailnet.ts.net' -match $OriginOk -and $null -eq $saved)
Set-RemoteHost 'bad host/x'; Check 'and only a host name does' ($PublicHost -eq 'other-test.example-tailnet.ts.net')

# ---- who may start a step ----
$sent = New-Object System.Collections.ArrayList; $started = New-Object System.Collections.ArrayList
function Send-Json($ctx, $code, $obj) { [void]$script:sent.Add(@{ code = $code; obj = $obj }) }
function Start-Work($s, $a) { [void]$script:started.Add($s); return @{} }
function Read-Json($ctx) { return $script:body }
$owner = $true; function Test-OwnerHere($r) { return $script:owner }
$IsAdmin = $false; $Port = 1240; $body = @{}
$TsExe = Join-Path ([IO.Path]::GetTempPath()) "ns-no-tailscale-$([guid]::NewGuid().ToString('N')).exe"
$fake = [pscustomobject]@{ Request = $null }
function Last { $script:sent[$script:sent.Count - 1] }
[void](Handle-Remote $fake 'GET' '/gw/remote')
Check 'GET without Tailscale: state none, answered at once' ((Last).code -eq 200 -and (Last).obj.state -eq 'none' -and -not $started.Count)
Check 'other paths are not taken' (-not (Handle-Remote $fake 'GET' '/gw/remoteX'))
$owner = $false; [void](Handle-Remote $fake 'POST' '/gw/remote/install')
Check 'a phone or another user can''t start a step' ((Last).code -eq 403 -and -not $started.Count)
$owner = $true; [void](Handle-Remote $fake 'POST' '/gw/remote/install')
Check 'install without admin rights is refused with the download page' ((Last).code -eq 409 -and (Last).obj.error -match 'tailscale\.com/download' -and -not $started.Count)
$IsAdmin = $true; [void](Handle-Remote $fake 'POST' '/gw/remote/install')
Check 'install with admin rights starts in the background' ((Last).code -eq 202 -and $Remote.busy -eq 'install' -and $started.Count -eq 1)
[void](Handle-Remote $fake 'POST' '/gw/remote/signin')
Check 'one step at a time' ((Last).code -eq 409 -and $started.Count -eq 1)
$Remote.busy = ''; [void](Handle-Remote $fake 'POST' '/gw/remote/signin')
Check 'sign-in needs Tailscale installed' ((Last).code -eq 409 -and $started.Count -eq 1)
New-Item -ItemType File -Path $TsExe | Out-Null
try {
    $body = @{ on = 'yes' }; [void](Handle-Remote $fake 'POST' '/gw/remote/share')
    Check 'share: on must be true or false' ((Last).code -eq 400 -and $started.Count -eq 1)
    $body = @{ on = $true }; [void](Handle-Remote $fake 'POST' '/gw/remote/share')
    Check 'share starts in the background' ((Last).code -eq 202 -and $Remote.busy -eq 'share' -and $started.Count -eq 2)
} finally { Remove-Item -LiteralPath $TsExe -Force -ErrorAction SilentlyContinue }

if ($fails) { "$fails failed"; exit 1 } else { 'all ok' }
