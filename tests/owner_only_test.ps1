# Who may change models, downloads and features at today's gateway (gw\agentguard.ps1 Get-OwnersOnly): every such address of
# the real gateway.ps1, asked as the owner at this PC, the owner's phone, somebody the owner let in, and a device without an
# account.   powershell -File tests\owner_only_test.ps1
# Only who a caller is comes from the test (X-Test-Caller, in a scratch copy: scratch_gateway.ps1); tracing it needs Tailscale.
# The owner's own requests are ones that can't work (an unknown kind), so nothing is fetched, installed or deleted.
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'scratch_gateway.ps1')
$script:bad = 0
function Check($what, $ok, $got = '') { if ($ok) { "  ok   $what" } else { "  FAIL $what   $got"; $script:bad++ } }
$load = '. "$Root\gw\agentguard.ps1"'
$as = $load + @'

function Get-CallerInfo($req) { if ($req.Headers['X-Test-Caller'] -eq 'tailnet') { return @{ sid = $SystemSid; name = 'tailscaled' } }; return @{ sid = $OwnSid; name = 'msedge' } }
function Test-OwnerHere($req) { return $req.Headers['X-Test-Caller'] -ne 'tailnet' }
function Get-TailnetOwner { 'me@example.test' }
'@
$who = [ordered]@{
    owner  = @{}
    phone  = @{ 'X-Test-Caller' = 'tailnet'; 'X-Forwarded-For' = '203.0.113.5'; 'Tailscale-User-Login' = 'me@example.test' }
    friend = @{ 'X-Test-Caller' = 'tailnet'; 'X-Forwarded-For' = '203.0.113.6'; 'Tailscale-User-Login' = 'friend@example.test' }
    nobody = @{ 'X-Test-Caller' = 'tailnet'; 'X-Forwarded-For' = '203.0.113.7' }
}
function Ask($as, $method, $path, $body) {
    $a = @{ UseBasicParsing = $true; Uri = "$($g.base)$path"; Method = $method; Headers = (@{ Origin = $g.base } + $who[$as]); TimeoutSec = 60 }
    if ($method -ne 'GET') { $a.Body = $body; $a.ContentType = 'application/json' }
    try { $r = Invoke-WebRequest @a; return @{ code = [int]$r.StatusCode; text = [string]$r.Content } }
    catch { $r = $_.Exception.Response; if (-not $r) { return @{ code = 0; text = "$_" } }
        $t = if ($_.ErrorDetails) { [string]$_.ErrorDetails.Message } else { try { (New-Object IO.StreamReader $r.GetResponseStream()).ReadToEnd() } catch { '' } }; return @{ code = [int]$r.StatusCode; text = $t } }
}
$g = $null
try {
    $g = Start-ScratchGateway 'owner' @{ $load = $as } @{ 'northstar.json' = '{ "allowedTailnetUsers": ["*"] }'; 'engine-room.json' = '{}' }
    if (-not $g.up) { throw $g.why }
    $model = "$($g.root)\models\mine.gguf"; New-Item -ItemType Directory -Force (Split-Path -Parent $model) | Out-Null; [IO.File]::WriteAllText($model, 'a model')
    $no = '{"kind":"sideways","paths":["mine.gguf"],"path":"mine.gguf","to":"gone.gguf","force":true,"key":"nothing","task":"nothing","role":"nothing","feature":"nothing","id":"nothing","engine":"nothing"}'
    $real = '{"kind":"llm","paths":["mine.gguf"],"path":"mine.gguf","to":"gone.gguf","force":true}'
    $quiet = '/gw/models/download', '/gw/models/cancel', '/gw/models/use', '/gw/models/rename', '/gw/models/delete', '/gw/models/upload?kind=sideways', '/gw/models/engine', '/gw/setup/remove', '/gw/install', '/gw/picker/install', '/gw/picker/install-audio'
    $all = $quiet + '/gw/models/engine-delete', '/gw/models/fit/install', '/gw/models/fit/catalog', '/gw/models/fit/weekly', '/gw/models/something-new', '/gw/picker/skip', '/GW/Models/Delete', '/gw/%6Dodels/delete', '/gw/x/../models/delete'
    foreach ($w in 'friend', 'nobody') {
        foreach ($p in $all) { $r = Ask $w POST $p $real; Check "${w}: $p is refused" ($r.code -eq 403 -and $r.text -match 'Only the owner') "$($r.code) $($r.text)" }
        foreach ($m in 'PUT', 'DELETE', 'PATCH') { $r = Ask $w $m '/gw/models/delete' $real; Check "${w}: $m too" ($r.code -eq 403) "$($r.code)" }
        $r = Ask $w GET '/gw/models' ''; Check "${w}: looking at the models stays" ($r.code -eq 200 -and $r.text -match 'mine\.gguf') "$($r.code)"
        $r = Ask $w POST '/gw/setup' '{}'; Check "${w}: other settings are another matter" ($r.code -eq 200) "$($r.code) $($r.text)"
    }
    Check 'the model is still there' (Test-Path -LiteralPath $model)
    foreach ($w in 'owner', 'phone') { foreach ($p in $quiet) { $r = Ask $w POST $p $no; Check "${w}: $p is answered" ($r.code -in 400, 404, 409) "$($r.code) $($r.text)" } }
    $r = Ask phone POST '/gw/models/engine-delete' $no; Check 'phone: an engine''s own models only at the PC' ($r.code -eq 403 -and $r.text -match 'at the PC') "$($r.code) $($r.text)"
    $r = Ask owner POST '/gw/models/engine-delete' $no; Check 'owner: there it is answered' ($r.code -in 400, 404, 409) "$($r.code) $($r.text)"

    # A download that fails at once (no such computer) stands in the list for five minutes: the owner sees it, nobody else.
    $r = Ask owner POST '/gw/models/download' '{"kind":"llm","url":"https://models.example.test/private-name.gguf"}'; Check 'a download begins' ($r.code -eq 202) "$($r.code) $($r.text)"
    foreach ($w in 'owner', 'phone') { $r = Ask $w GET '/gw/models' ''; Check "${w}: sees it" ($r.text -match 'private-name') }
    foreach ($w in 'friend', 'nobody') { $r = Ask $w GET '/gw/models' ''; Check "${w}: does not" ($r.code -eq 200 -and $r.text -notmatch 'private-name') }

    $r = Ask phone POST '/gw/models/delete' $real; Check 'phone: the owner deletes a model from anywhere' ($r.code -eq 200 -and -not (Test-Path -LiteralPath $model)) "$($r.code) $($r.text)"
    if ($bad) { 'gateway log:'; Get-Content "$($g.root)\logs\gateway.log" -Tail 15 -ErrorAction SilentlyContinue | ForEach-Object { "  $_" } }
} finally { Stop-ScratchGateway $g }
if ($bad) { "$bad failed"; exit 1 }
'all passed'
