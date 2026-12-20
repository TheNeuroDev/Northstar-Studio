# Live check of Code > Preview > Edit (POST /gw/code/save), no GPU and no browser. Makes a throwaway project, uploads
# test files, edits them through the gateway, checks what landed on disk and deletes the project again.
#   powershell -ExecutionPolicy Bypass -File tests\code_edit_test.ps1 [-Base http://127.0.0.1:1240]
# Checks: a save lands; CRLF line endings and a UTF-8 byte-order mark are kept; a save with an old file time is refused
# (409) and changes nothing; missing files, paths outside the project, .git and odd project names are refused; a file
# reached through a folder link (junction) is refused.
param([string]$Base = $(if ($env:NORTHSTAR_URL) { $env:NORTHSTAR_URL.TrimEnd('/') } else { (. (Join-Path $PSScriptRoot '..\scripts\northstar-config.ps1')).publicUrl.TrimEnd('/') }))
$ErrorActionPreference = 'Stop'
$fail = 0
function Check($ok, $what) { Write-Host ("{0} {1}" -f $(if ($ok) { 'ok  ' } else { 'FAIL' }), $what); if (-not $ok) { $script:fail++ } }
function Get($p) { Invoke-RestMethod -UseBasicParsing -TimeoutSec 30 "$Base$p" }
function Post($p, $o) { Invoke-RestMethod -UseBasicParsing -TimeoutSec 30 -Method Post -ContentType 'application/json; charset=utf-8' -Headers @{ Origin = $Base } -Body ([Text.Encoding]::UTF8.GetBytes(($o | ConvertTo-Json -Depth 6 -Compress))) "$Base$p" }
# Status code of a POST that may fail (Windows PowerShell 5.1 throws on 4xx).
function Code($p, $o) { try { [void](Post $p $o); 200 } catch { [int]$_.Exception.Response.StatusCode } }
function Upload($proj, $rel, [byte[]]$bytes) { [void](Invoke-WebRequest -UseBasicParsing -TimeoutSec 30 -Method Post -ContentType 'application/octet-stream' -Headers @{ Origin = $Base } -Body $bytes "$Base/gw/code/upload?project=$([Uri]::EscapeDataString($proj))&path=$([Uri]::EscapeDataString($rel))") }
function Mtime($proj, $rel) { @((Get "/gw/code/tree?project=$([Uri]::EscapeDataString($proj))").files | Where-Object { $_.p -eq $rel })[0].m }

$proj = "northstar-test-edit-$([DateTime]::Now.Ticks % 100000)"
$new = Post '/gw/code/new' @{ name = $proj }
$dir = (@((Get '/gw/code/all').projects | Where-Object { $_.name -eq $proj })[0]).path
Check ([bool]$dir) "test project made ($proj)"
try {
    $utf8 = New-Object Text.UTF8Encoding $false
    Upload $proj 'notes.md' ($utf8.GetBytes("# Notes`n`nfirst`n"))
    Upload $proj 'crlf.ps1' ((New-Object Text.UTF8Encoding $true).GetPreamble() + $utf8.GetBytes("Write-Host 'a'`r`nWrite-Host 'b'`r`n"))

    $u = "$([char]0x2014) $([char]0xFC)n$([char]0xEF)code"   # (no literal accents: Windows PowerShell 5.1 reads this file as ANSI)
    $m = Mtime $proj 'notes.md'
    $r = Post '/gw/code/save' @{ project = $proj; path = 'notes.md'; text = "# Notes`n`nfirst`nsecond $u`n"; m = $m }
    $disk = [IO.File]::ReadAllText((Join-Path $dir 'notes.md'), [Text.Encoding]::UTF8)
    Check ($r.ok -and $disk -eq "# Notes`n`nfirst`nsecond $u`n") 'a save lands, text and accents intact'
    Check ($r.m -and $r.m -ne $m) 'the answer carries the new file time'

    $m2 = Mtime $proj 'crlf.ps1'
    [void](Post '/gw/code/save' @{ project = $proj; path = 'crlf.ps1'; text = "Write-Host 'a'`nWrite-Host 'c'`n"; m = $m2 })
    $b = [IO.File]::ReadAllBytes((Join-Path $dir 'crlf.ps1'))
    $t = [Text.Encoding]::UTF8.GetString($b, 3, $b.Length - 3)
    Check ($b[0] -eq 0xEF -and $b[1] -eq 0xBB -and $b[2] -eq 0xBF) 'byte-order mark kept'
    Check ($t -eq "Write-Host 'a'`r`nWrite-Host 'c'`r`n") 'Windows line endings kept'

    Check ((Code '/gw/code/save' @{ project = $proj; path = 'notes.md'; text = 'stale'; m = $m }) -eq 409) 'an old file time is refused (409)'
    Check (-not ([IO.File]::ReadAllText((Join-Path $dir 'notes.md')) -match 'stale')) '...and changes nothing'
    Check ((Code '/gw/code/save' @{ project = $proj; path = 'missing.md'; text = 'x' }) -eq 404) 'a file that does not exist is refused (no new files)'
    Check ((Code '/gw/code/save' @{ project = $proj; path = '../outside.md'; text = 'x' }) -eq 404) 'a path outside the project is refused'
    Check ((Code '/gw/code/save' @{ project = $proj; path = '.git/config'; text = 'x' }) -eq 404) '.git is refused'
    Check ((Code '/gw/code/save' @{ project = '..'; path = 'notes.md'; text = 'x' }) -eq 404) 'an odd project name is refused'

    # A folder link inside the project pointing elsewhere: the gateway must not write through it.
    $out = Join-Path $env:TEMP "northstar-edit-target-$([Guid]::NewGuid().ToString('N'))"
    New-Item -ItemType Directory $out | Out-Null; [IO.File]::WriteAllText((Join-Path $out 'target.md'), 'outside')
    $made = $false; try { cmd /c mklink /J "$(Join-Path $dir 'link')" "$out" | Out-Null; $made = Test-Path (Join-Path $dir 'link\target.md') } catch {}
    if ($made) {
        Check ((Code '/gw/code/save' @{ project = $proj; path = 'link/target.md'; text = 'changed' }) -eq 403) 'a file reached through a link is refused (403)'
        Check ([IO.File]::ReadAllText((Join-Path $out 'target.md')) -eq 'outside') '...and the outside file is untouched'
        cmd /c rmdir "$(Join-Path $dir 'link')" | Out-Null
    } else { Write-Host 'skip link check (could not make a junction here)' }
    Remove-Item -LiteralPath $out -Recurse -Force -ErrorAction SilentlyContinue
} finally {
    [void](Post '/gw/code/delete' @{ names = @($proj) })
}
Check (-not (@((Get '/gw/code/all').projects | Where-Object { $_.name -eq $proj }).Count)) 'test project deleted'
Write-Host $(if ($fail) { "$fail check(s) failed" } else { 'all ok' })
exit [int]($fail -gt 0)
