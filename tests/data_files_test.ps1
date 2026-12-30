# What the scripts and the front door agree on about your data (engine-room\src\data): where the store is.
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
} finally { Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue }
if ($bad) { "$bad failed"; exit 1 }
'all passed'
