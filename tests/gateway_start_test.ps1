# Starts the real gateway.ps1 (with every gw\*.ps1) the way Windows does, from a scratch copy, up to the point where it
# would open its port: catches anything used before it is loaded. The other fast tests load single files, so they can't.
#   powershell -File tests\gateway_start_test.ps1
# Safe next to a running Northstar: no port is opened, its folders are all in the scratch copy (config\paths.json), and
# the start-up clean-up of leftover processes sees none (Get-CimInstance is replaced), so nothing running is stopped, and
# the power sampler is left out.
$ErrorActionPreference = 'Stop'
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
$tmp = Join-Path $env:TEMP "ns-start-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
$root = "$tmp\Engine"; $u8 = New-Object Text.UTF8Encoding $false
$loop = '# ---------------- main loop ----------------'; $first = "`$ErrorActionPreference = 'Stop'"

# One start. Returns @{ ok; text; ui } (ui = what /gw/ui.js would send).
function Start-Once {
    $o = "$tmp\out.txt"; $e = "$tmp\err.txt"
    $p = Start-Process powershell.exe -ArgumentList "-NoProfile -NonInteractive -ExecutionPolicy Bypass -File `"$root\gateway.ps1`"" -RedirectStandardOutput $o -RedirectStandardError $e -WindowStyle Hidden -PassThru
    $null = $p.Handle   # without this, ExitCode stays empty in Windows PowerShell
    $ended = $p.WaitForExit(90000)
    if (-not $ended) { & taskkill.exe /PID $p.Id /T /F 2>$null | Out-Null }   # only the process started here, and its children
    $text = [IO.File]::ReadAllText($o) + [IO.File]::ReadAllText($e); $ui = $null
    if ($text -match '(?m)^UI (\{.*\})\s*$') { $ui = $Matches[1] | ConvertFrom-Json }
    return @{ ok = ($ended -and $p.ExitCode -eq 0 -and $ui); text = $text; ui = $ui }
}

try {
    New-Item -ItemType Directory -Force $tmp | Out-Null
    Copy-Item -LiteralPath (Join-Path (Split-Path -Parent $PSScriptRoot) 'desktop') -Destination $root -Recurse
    Get-ChildItem -LiteralPath "$root\config" -Filter '*.json' | Remove-Item   # an empty install: no settings at all
    [IO.File]::WriteAllText("$root\config\paths.json", (@{ code = "$tmp\Code"; studio = "$tmp\Studio"; chats = "$tmp\Chats" } | ConvertTo-Json), $u8)
    $src = [IO.File]::ReadAllText("$root\gateway.ps1")
    Check 'the start of the script and its main loop are where this test expects them' (([regex]::Matches($src, [regex]::Escape($loop))).Count -eq 1 -and $src.IndexOf($first) -gt 0)
    $src = $src.Substring(0, $src.IndexOf($loop)).Insert($src.IndexOf($first), "function Get-CimInstance { }`r`n") + @'

[Console]::Out.WriteLine('UI ' + (ConvertTo-Json -InputObject (Get-PageConfig) -Depth 12 -Compress)); [Console]::Out.Flush()
# Leave without waiting for the thread pools.
[Environment]::Exit(0)
'@
    [IO.File]::WriteAllText("$root\gateway.ps1", $src, $u8)
    # The power sampler would start an nvidia-smi of its own that outlives the test.
    $en = [IO.File]::ReadAllText("$root\gw\energy.ps1"); $go = '$EnergyHandle = $EnergyPs.BeginInvoke()'
    Check 'the power sampler is started where this test expects it' ($en.Contains($go))
    [IO.File]::WriteAllText("$root\gw\energy.ps1", $en.Replace($go, ''), $u8)

    # What older versions kept in words outside the store: Clip's database, the music engine's songs and their words. They are the
    # owner's to delete, so a start never does. A cut-off job's work folder goes, with the database in it.
    $cache = 'audio\ace-step\.cache\acestep'; $u = "$root\clip\home\work\records-1\autoclip.db"
    foreach ($f in "$root\clip\home\autoclip.db", $u, "$root\clip\home\config.json", "$root\$cache\local_redis\cache.db", "$root\$cache\tmp\api_audio\song.mp3") { New-Item -ItemType Directory -Force (Split-Path -Parent $f) | Out-Null; [IO.File]::WriteAllText($f, 'old', $u8) }

    $r = Start-Once
    Check 'an empty install starts' $r.ok
    if (-not $r.ok) { $r.text.Trim() -split "`r?`n" | Select-Object -First 12 | ForEach-Object { "       $_" } }
    $kept = { @("$root\clip\home\autoclip.db", "$root\clip\home\config.json", "$root\$cache\before\local_redis\cache.db", "$root\$cache\before\tmp\api_audio\song.mp3" | Where-Object { -not (Test-Path -LiteralPath $_) -or [IO.File]::ReadAllText($_) -ne 'old' }) }
    $gone = @(& $kept); Check "what older versions kept is still there, the songs put aside$(if ($gone) { ", but not $($gone -join ', ')" })" (-not $gone.Count)
    Check 'a cut-off Clip job''s own database is gone' (-not (Test-Path -LiteralPath $u))
    New-Item -ItemType Directory -Force "$root\$cache\tmp\api_audio" | Out-Null; [IO.File]::WriteAllText("$root\$cache\tmp\api_audio\new.mp3", 'new', $u8)   # a power cut with this version
    Check 'and shows the welcome screen' ($r.ui -and $r.ui.setup -eq $true -and $r.ui.brand.appName -eq 'Northstar')

    [IO.File]::WriteAllText("$root\config\northstar.json", '{"brand":{"appName":"My Studio"},"startView":"chat"}', $u8)
    [IO.File]::WriteAllText("$root\config\chat-model.json", '{"gguf":"X:\\none.gguf"}', $u8)
    $r = Start-Once
    Check 'a configured install starts' $r.ok
    if (-not $r.ok) { $r.text.Trim() -split "`r?`n" | Select-Object -First 12 | ForEach-Object { "       $_" } }
    Check 'what this version''s music engine left is gone at the next start' (-not (Test-Path -LiteralPath "$root\$cache\tmp"))
    Check 'and what was put aside is still there' (-not @(& $kept).Count)
    Check 'without the welcome screen, on its own start page and name' ($r.ui -and $r.ui.setup -eq $false -and $r.ui.startView -eq 'chat' -and $r.ui.brand.appName -eq 'My Studio')
} finally { Start-Sleep -Milliseconds 500; Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue }
if ($fails) { Write-Host "gateway_start_test: $fails failed"; exit 1 } else { Write-Host 'gateway_start_test: all passed'; exit 0 }
