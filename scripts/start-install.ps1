# Runs scripts\install.ps1 with administrator rights and without a window of its own: this one shows how far it is, opens the
# page and ends. Install.cmd runs this. Where its window has no administrator rights, Windows asks for them first.
# Everything after -File goes to install.ps1 as it is. The page is opened from here, by the account that asked: install.ps1
# can be running as another one (an administrator whose password was typed in).
$ErrorActionPreference = 'Stop'
if ($args -contains '-Plan') { & powershell -NoProfile -ExecutionPolicy Bypass -File "$PSScriptRoot\install.ps1" @args; exit $LASTEXITCODE }   # changes nothing, so it needs no rights
# One line that is written over, and gone when its work is done. (The same two are in get.ps1.)
function Get-Bar([double]$part, [string]$text) { $n = [int][Math]::Floor(24 * [Math]::Max(0.0, [Math]::Min(1.0, $part))); return '[' + ([string][char]0x2588 * $n) + ([string][char]0x2591 * (24 - $n)) + "] $text" }
function Show-Bar([string]$t) { if ($Host.Name -ne 'ConsoleHost' -or [Console]::IsOutputRedirected) { return }; $w = [Math]::Max(20, [Math]::Min(110, [Console]::WindowWidth - 1)); if ($t.Length -gt $w) { $t = $t.Substring(0, $w) }; Write-Host ("`r" + $t.PadRight($w) + $(if (-not $t) { "`r" })) -NoNewline }
$admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
$say = Join-Path $env:TEMP "northstar-say-$([guid]::NewGuid().ToString('N').Substring(0, 8)).txt"; [IO.File]::WriteAllText($say, '')
$quote = { param($a) $a = "$(@($a) -join ',')"; if ($a -match '[\s'']') { "`"$a`"" } else { $a } }
$for = if (-not $admin) { "-For $([Security.Principal.WindowsIdentity]::GetCurrent().User.Value) " }   # an administrator's window can be another account's: install.ps1 looks who is signed in
$list = "-NoProfile -ExecutionPolicy Bypass -File `"$PSScriptRoot\install.ps1`" $for-Say `"$say`" $(@($args | ForEach-Object { & $quote $_ }) -join ' ')"
$how = @{ FilePath = 'powershell.exe'; ArgumentList = $list; WindowStyle = 'Hidden'; PassThru = $true }
if (-not $admin) { $how.Verb = 'RunAs'; Show-Bar (Get-Bar 0 "Waiting for Windows' permission") }
try { $p = Start-Process @how }
catch { Remove-Item -LiteralPath $say; Show-Bar ''; Write-Host 'Windows gave no permission (No was clicked, or no administrator password was typed), so nothing was installed.'; exit 1 }
$seen = 0; $code = $null; $gone = 0; $part = 0; $text = 'Starting the installer'; $w = [Diagnostics.Stopwatch]::StartNew()
while ($null -eq $code) {
    Show-Bar (Get-Bar $part "$text ($([int]$w.Elapsed.TotalSeconds) s)")
    Start-Sleep -Milliseconds 200
    $t = try { $s = [IO.File]::Open($say, 'Open', 'Read', 'ReadWrite'); try { (New-Object IO.StreamReader $s).ReadToEnd() } finally { $s.Dispose() } } catch { '' }
    $l = @($t -split "`r?`n")
    while ($seen -lt $l.Count - 1) {
        if ($l[$seen] -match '^end (\d+)$') { $code = [int]$Matches[1]; Show-Bar '' }
        elseif ($l[$seen] -match '^step (\d+)/(\d+) (.+)$') { $part = [int]$Matches[1] / [int]$Matches[2]; $text = $Matches[3] }
        else { Show-Bar ''; Write-Host $l[$seen] }
        $seen++
    }
    # It ended without its last word: closed or stopped by something else. (Another account's process may not say whether it lives.)
    if ($null -eq $code) { $ended = try { $p.HasExited } catch { $false }; if ($ended -and ++$gone -gt 10) { Show-Bar ''; Write-Host "The installer stopped half way. Paste the install line again: what is here already is kept."; $code = 1 } }
}
Remove-Item -LiteralPath $say -Force -ErrorAction SilentlyContinue
if (-not $code -and $args -notcontains '-Yes') { $url = 'http://127.0.0.1:1240/'; if ($admin) { Start-Process explorer.exe $url } else { Start-Process $url } }   # through Explorer, so the browser doesn't run as administrator
exit $code
