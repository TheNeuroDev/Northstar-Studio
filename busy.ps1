# What main and the draft do when GitHub's API refuses.
[IO.File]::WriteAllText("$PWD\srv.ps1", '$s = New-Object Net.Sockets.TcpListener ([Net.IPAddress]::Loopback), 8123; $s.Start(); while ($true) { $c = $s.AcceptTcpClient(); $t = $c.GetStream(); $b = New-Object byte[] 4096; [void]$t.Read($b, 0, 4096); $o = [Text.Encoding]::ASCII.GetBytes("HTTP/1.1 403 Forbidden`r`nContent-Length: 2`r`nConnection: close`r`n`r`n{}"); $t.Write($o, 0, $o.Length); $c.Close() }')
$p = Start-Process powershell.exe "-NoProfile -ExecutionPolicy Bypass -File `"$PWD\srv.ps1`"" -WindowStyle Hidden -PassThru; Start-Sleep 4
foreach ($ref in 'main', 'install-busy-github') {
    "== $ref"; $t = (Invoke-WebRequest -UseBasicParsing "https://raw.githubusercontent.com/TheNeuroDev/Northstar-Studio/$ref/get.ps1").Content.Replace('https://api.github.com/', 'http://127.0.0.1:8123/'); [IO.File]::WriteAllText("$PWD\g.ps1", $t)
    & powershell -NoProfile -ExecutionPolicy Bypass -File g.ps1 -Version $ref -Plan 2>&1 | Select-Object -First 6 | ForEach-Object { "  $_" }
    $t = (Invoke-WebRequest -UseBasicParsing "https://raw.githubusercontent.com/TheNeuroDev/Northstar-Studio/$ref/desktop/tools/install-parts.ps1").Content.Replace('https://api.github.com/', 'http://127.0.0.1:8123/'); [IO.File]::WriteAllText("$PWD\desktop\tools\x.ps1", $t)
    . "$PWD\desktop\tools\x.ps1"; $e = $Engines[0]
    try { $f = if (Get-Command Get-EngineRelease -ErrorAction SilentlyContinue) { Get-EngineRelease $e } else { Find-Release $e.repo $e.main $e.tag }; "  RESULT Chat: $($f.rel.tag_name) $($f.main.name)" } catch { "  RESULT Chat fails: $($_.Exception.Message)" }
}
Stop-Process -Id $p.Id -Force; exit 0
