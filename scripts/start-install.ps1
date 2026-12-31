# Asks Windows for administrator rights and lets scripts\install.ps1 run with them, without a window of its own: this one
# shows what it says, opens the page and ends. Install.cmd runs this when its window has no administrator rights.
# Everything after -File goes to install.ps1 as it is. The page is opened from here, by the account that asked: install.ps1
# can be running as another one (an administrator whose password was typed in).
$ErrorActionPreference = 'Stop'
if ($args -contains '-Plan') { & powershell -NoProfile -ExecutionPolicy Bypass -File "$PSScriptRoot\install.ps1" @args; exit $LASTEXITCODE }   # changes nothing, so it needs no rights
$say = Join-Path $env:TEMP "northstar-say-$([guid]::NewGuid().ToString('N').Substring(0, 8)).txt"; [IO.File]::WriteAllText($say, '')
$quote = { param($a) $a = "$(@($a) -join ',')"; if ($a -match '[\s'']') { "`"$a`"" } else { $a } }
$list = "-NoProfile -ExecutionPolicy Bypass -File `"$PSScriptRoot\install.ps1`" -For $([Security.Principal.WindowsIdentity]::GetCurrent().User.Value) -Say `"$say`" $(@($args | ForEach-Object { & $quote $_ }) -join ' ')"
Write-Host 'Windows asks for permission now: click Yes.'
try { $p = Start-Process -Verb RunAs -WindowStyle Hidden -FilePath powershell.exe -ArgumentList $list -PassThru }
catch { Remove-Item -LiteralPath $say; Write-Host 'Windows gave no permission (No was clicked, or no administrator password was typed), so nothing was installed.'; exit 1 }
Write-Host 'Getting Northstar ready. It opens in your browser in a few seconds.'
$seen = 0; $code = $null; $gone = 0
while ($null -eq $code) {
    Start-Sleep -Milliseconds 200
    $t = try { $s = [IO.File]::Open($say, 'Open', 'Read', 'ReadWrite'); try { (New-Object IO.StreamReader $s).ReadToEnd() } finally { $s.Dispose() } } catch { '' }
    $l = @($t -split "`r?`n"); while ($seen -lt $l.Count - 1) { if ($l[$seen] -match '^end (\d+)$') { $code = [int]$Matches[1] } else { Write-Host $l[$seen] }; $seen++ }
    # It ended without its last word: closed or stopped by something else. (Another account's process may not say whether it lives.)
    if ($null -eq $code) { $ended = try { $p.HasExited } catch { $false }; if ($ended -and ++$gone -gt 10) { Write-Host "The installer stopped half way. Paste the install line again: what is here already is kept."; $code = 1 } }
}
Remove-Item -LiteralPath $say -Force -ErrorAction SilentlyContinue
if (-not $code -and $args -notcontains '-Yes') { Start-Process 'http://127.0.0.1:1240/' }
exit $code
