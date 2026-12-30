# What the old gateway and the front door agree on about your data (engine-room\src\data): where the store is, who writes the
# gallery's list, and that a power cut, a second in common, another calendar or a slip in a file loses nothing.
# No desktop, no engines.   powershell -File tests\data_files_test.ps1
$ErrorActionPreference = 'Stop'
$script:bad = 0
function Say($ok, $what, $got = '') { if ($ok) { "  ok   $what" } else { "  FAIL $what   $got"; $script:bad++ } }
$repo = Split-Path -Parent $PSScriptRoot; $u8 = New-Object Text.UTF8Encoding $false
$tmp = Join-Path $env:TEMP "ns-files-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
try {
    # ---- where the store is: the same answer as engine-room\src\settings.rs ----
    New-Item -ItemType Directory -Force "$tmp\Engine\config" | Out-Null; Copy-Item "$repo\desktop\llm-config.ps1" "$tmp\Engine"; . "$tmp\Engine\llm-config.ps1"
    Say ((Get-NorthstarPaths).data -eq 'C:\Northstar\Data') 'the store is beside the chats' (Get-NorthstarPaths).data
    foreach ($x in @('{"chats":"D:\\Mine\\Chats"}', 'D:\Mine\Data'), @('{"chats":"D:\\Chats"}', 'D:\Northstar Data'), @('{"chats":"D:\\Chats","data":"E:\\Store\\"}', 'E:\Store')) {
        [IO.File]::WriteAllText("$tmp\Engine\config\paths.json", $x[0], $u8); Say ((Get-NorthstarPaths).data -eq $x[1]) "$($x[0]) -> $($x[1])" (Get-NorthstarPaths).data
    }
    # ---- a slip in chat-model.json (review problem 230) ----
    [IO.File]::WriteAllText("$tmp\Engine\config\chat-model.json", '{"name":"Made up","ctx":"lots","cpu_moe":"2"}', $u8)
    $c = Get-LlmCfg 'chat'; Say ($c.ctx -eq 32768 -and $c.cpu_moe -eq 2 -and $c.name -eq 'Made up') 'a word where a number belongs gives the usual number' "$($c.ctx) $($c.cpu_moe)"

    # ---- the gallery's list ----
    $Out = "$tmp\Studio"; $Index = "$Out\gallery.jsonl"; $DeletedIndex = "$Out\deleted.jsonl"; $Thumbs = "$Out\.thumbs"; New-Item -ItemType Directory -Force $Out | Out-Null
    $Utf8 = $u8; $Json = New-Object Web.Script.Serialization.JavaScriptSerializer
    function Ids { @($Gallery | ForEach-Object { [string]$_['id'] }) -join ',' }
    function Lines($f) { @([IO.File]::ReadAllLines($f, $u8) | Where-Object { $_.Trim() }) }
    . "$repo\desktop\gw\gallery.ps1"; foreach ($n in 1, 2) { [void](Add-Entry ([ordered]@{ id = "a$n"; file = "x$n" })) }
    Say ((Ids) -eq 'a1,a2' -and (Lines $Index).Count -eq 2 -and -not (Test-Path $Fresh)) 'without the store each new entry is a line in gallery.jsonl' (Ids)
    [IO.File]::AppendAllText($Index, '{"id":"cut","fi', $u8); [void](Add-Entry @{ id = 'a3' }); . "$repo\desktop\gw\gallery.ps1"
    Say ((Ids) -eq 'a1,a2,a3') 'a line cut off by a power cut does not swallow the next one (review problem 194)' (Ids)
    $DataNew = $true; . "$repo\desktop\gw\gallery.ps1"; $before = [IO.File]::ReadAllText($Index); foreach ($n in 4, 5) { [void](Add-Entry @{ id = "a$n" }) }
    Say ([IO.File]::ReadAllText($Index) -eq $before -and (Lines $Fresh).Count -eq 2 -and (Ids) -eq 'a1,a2,a3,a4,a5') 'with it the list is left alone, and new ones go into their own file' (Ids)
    # The front door deletes a2 and a4 and writes both lists again.
    Start-Sleep -Milliseconds 30; [IO.File]::WriteAllText($DeletedIndex, "{""at"":1,""entry"":{""id"":""a2""}}`r`n{""at"":1,""entry"":{""id"":""a4""}}`r`n", $u8); [IO.File]::WriteAllText($Index, "{""id"":""a1""}`r`n{""id"":""a3""}`r`n", $u8)
    Say (-not (Find-Entry 'a2') -and (Find-Entry 'a3') -and (Ids) -eq 'a1,a3,a5') 'what the front door deleted is gone here too' (Ids)
    $DataNew = $false; . "$repo\desktop\gw\gallery.ps1"
    Say ((Ids) -eq 'a1,a3,a5' -and (Lines $Index).Count -eq 3 -and -not (Test-Path $Fresh)) 'back without the store: the new ones are in gallery.jsonl' ((Lines $Index) -join ' ')
    $r = 1..3 | ForEach-Object { Save-Bytes ([byte[]]($_)) 'voice' 'wav' }
    Say (@($r | Select-Object -Unique).Count -eq 3 -and @($r | Where-Object { [IO.File]::ReadAllBytes("$Out\$($_ -replace '/', '\')")[0] }).Count -eq 3) 'three in the same second are three files (review problem 195)' "$r"
    $was = [Threading.Thread]::CurrentThread.CurrentCulture
    try { [Threading.Thread]::CurrentThread.CurrentCulture = 'th-TH'; $r = Save-Bytes ([byte[]](1)) 'thai' 'png' } finally { [Threading.Thread]::CurrentThread.CurrentCulture = $was }
    Say ($r -match "^$((Get-Date).Year)-\d\d/$((Get-Date).Year)") 'on Thai Windows the folder has the usual year (review problem 259)' $r
} finally { Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue }
if ($bad) { "$bad failed"; exit 1 }
'all passed'
