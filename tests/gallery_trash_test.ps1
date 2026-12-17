# Archive delete / Undo (POST /gw/delete, POST /gw/restore) and the 30-day trash prune, tested on a throwaway folder.
# No desktop, no GPU: the route code is lifted out of desktop\gateway.ps1 + gw\*.ps1 and run against fake Studio files.
#   powershell -ExecutionPolicy Bypass -File tests\gallery_trash_test.ps1      (tests\run.ps1 fast runs it)
$ErrorActionPreference = 'Stop'
$Repo = Split-Path -Parent $PSScriptRoot
$asts = @(foreach ($p in @(Join-Path $Repo 'desktop\gateway.ps1') + @(Get-ChildItem (Join-Path $Repo 'desktop\gw') -Filter *.ps1 | ForEach-Object FullName)) { [System.Management.Automation.Language.Parser]::ParseFile($p, [ref]$null, [ref]$null) })
function Find-Ast([scriptblock]$test) { foreach ($a in $asts) { $n = $a.Find($test, $true); if ($n) { return $n } } }
foreach ($fn in 'NowMs', 'Inside', 'Rewrite-Index', 'Prune-Trash') {
    $f = Find-Ast { param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $fn }
    if (-not $f) { throw "the gateway has no function $fn" }
    . ([scriptblock]::Create($f.Extent.Text))
}
function Route($p) {
    $i = Find-Ast { param($n) $n -is [System.Management.Automation.Language.IfStatementAst] -and $n.Clauses[0].Item1.Extent.Text -eq "`$m -eq 'POST' -and `$path -eq '$p'" }
    if (-not $i) { throw "the gateway has no route $p" }
    $t = $i.Clauses[0].Item2.Extent.Text; return [scriptblock]::Create($t.Substring(1, $t.Length - 2))
}
$DeleteRoute = Route '/gw/delete'; $RestoreRoute = Route '/gw/restore'

Add-Type -AssemblyName System.Web.Extensions
$Utf8 = New-Object System.Text.UTF8Encoding($false)
$Json = New-Object System.Web.Script.Serialization.JavaScriptSerializer
$Out = Join-Path $env:TEMP ('northstar-trash-test-' + [guid]::NewGuid().ToString('n').Substring(0, 8))
$Trash = "$Out\.trash"; $Index = "$Out\gallery.jsonl"; $DeletedIndex = "$Out\deleted.jsonl"; $Chats = "$Out\chats"
New-Item -ItemType Directory -Force -Path "$Out\2026-12", "$Out\.thumbs\2026-12", $Trash, "$Chats\.trash" | Out-Null
function Log($m) { }
function Read-Json($ctx) { return $script:Body }
function Send-Json($ctx, $code, $obj) { $script:Answer = $obj }
function Call($route, $ids) { $script:Body = @{ ids = [object[]]$ids }; $script:Answer = $null; $m = 'POST'; . $route; return $script:Answer }

$fails = 0
function Check($ok, $what) { Write-Host $(if ($ok) { "ok   $what" } else { "FAIL $what" }); if (-not $ok) { $script:fails++ } }
try {
    $Gallery = New-Object System.Collections.Generic.List[object]
    foreach ($k in 1..5) {   # oldest first, like gallery.jsonl
        Set-Content -LiteralPath "$Out\2026-12\img$k.png" "image $k"; Set-Content -LiteralPath "$Out\.thumbs\2026-12\img$k.jpg" "thumb $k"
        $Gallery.Add($Json.DeserializeObject($Json.Serialize(@{ id = "j$k-0"; kind = 'image'; file = "2026-12/img$k.png"; thumb = ".thumbs/2026-12/img$k.jpg"; created = 1000 + $k })))
    }
    Rewrite-Index
    $ids = { @($Gallery | ForEach-Object { [string]$_['id'] }) -join ',' }

    $r = Call $DeleteRoute @('j2-0', 'j4-0', 'nope')
    Check ($r.removed -eq 2 -and (@($r.ids) -join ',') -eq 'j4-0,j2-0') "delete 2 of 3 asked (one unknown): removed $($r.removed)"
    Check ((& $ids) -eq 'j1-0,j3-0,j5-0') "archive left: $(& $ids)"
    Check (-not (Test-Path "$Out\2026-12\img2.png") -and (Test-Path "$Trash\2026-12_img2.png") -and (Test-Path "$Trash\.thumbs_2026-12_img2.jpg")) 'file + thumb moved to the trash'
    Check (@([IO.File]::ReadAllLines($Index) | Where-Object { $_ }).Count -eq 3) 'gallery.jsonl rewritten (3 lines)'
    Check (@([IO.File]::ReadAllLines($DeletedIndex) | Where-Object { $_ }).Count -eq 2) 'deleted.jsonl has 2 restore notes'

    $r = Call $RestoreRoute @('j2-0', 'j4-0', 'nope')
    Check ($r.restored -eq 2) "restore 2: restored $($r.restored)"
    Check ((& $ids) -eq 'j1-0,j2-0,j3-0,j4-0,j5-0') "back in their old places: $(& $ids)"
    Check ((Get-Content "$Out\2026-12\img4.png") -eq 'image 4' -and (Test-Path "$Out\.thumbs\2026-12\img4.jpg") -and -not (Test-Path "$Trash\2026-12_img4.png")) 'files back where they were'
    Check (@([IO.File]::ReadAllLines($DeletedIndex) | Where-Object { $_ }).Count -eq 0) 'used restore notes dropped'
    $r = Call $RestoreRoute @('j3-0')
    Check ($r.restored -eq 0 -and (& $ids) -eq 'j1-0,j2-0,j3-0,j4-0,j5-0') 'restoring something not deleted does nothing'

    # Delete everything at once (Select all), then the trash files are pruned: Undo can no longer bring them back.
    $r = Call $DeleteRoute @('j1-0', 'j2-0', 'j3-0', 'j4-0', 'j5-0')
    Check ($r.removed -eq 5 -and $Gallery.Count -eq 0) 'delete all 5 at once'
    foreach ($f in Get-ChildItem $Trash -File | Where-Object { $_.Name -like '*img1*' }) { $f.LastWriteTime = (Get-Date).AddDays(-31) }
    $lines = [IO.File]::ReadAllLines($DeletedIndex)
    $lines = foreach ($l in $lines) { if ($l -match 'j1-0') { $l -replace '"at":\d+', '"at":1000' } else { $l } }
    [IO.File]::WriteAllLines($DeletedIndex, [string[]]$lines, $Utf8)
    Prune-Trash
    Check (-not (Test-Path "$Trash\2026-12_img1.png") -and (Test-Path "$Trash\2026-12_img2.png")) 'prune removes only trash older than 30 days'
    Check (@([IO.File]::ReadAllLines($DeletedIndex) | Where-Object { $_ }).Count -eq 4) 'prune drops the old restore note'
    $r = Call $RestoreRoute @('j1-0', 'j5-0')
    Check ($r.restored -eq 1 -and (& $ids) -eq 'j5-0') "pruned item can't come back, the other does: $(& $ids)"
} finally { Remove-Item -LiteralPath $Out -Recurse -Force -ErrorAction SilentlyContinue }
if ($fails) { Write-Host "$fails check(s) failed"; exit 1 }
Write-Host 'all ok'; exit 0
