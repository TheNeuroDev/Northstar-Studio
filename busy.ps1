# What Windows' curl makes of 429 with "come back in an hour".
[IO.File]::WriteAllText("$PWD\srv.ps1", '$s = New-Object Net.Sockets.TcpListener ([Net.IPAddress]::Loopback), 8123; $s.Start(); while ($true) { $c = $s.AcceptTcpClient(); $t = $c.GetStream(); $b = New-Object byte[] 4096; [void]$t.Read($b, 0, 4096); $o = [Text.Encoding]::ASCII.GetBytes("HTTP/1.1 429 Too Many Requests`r`nRetry-After: 3600`r`nContent-Length: 2`r`nConnection: close`r`n`r`n{}"); $t.Write($o, 0, $o.Length); $c.Close() }')
$p = Start-Process powershell.exe "-NoProfile -ExecutionPolicy Bypass -File `"$PWD\srv.ps1`"" -WindowStyle Hidden -PassThru; Start-Sleep 4
& "$env:SystemRoot\System32\curl.exe" --version | Select-Object -First 1; (Get-Command curl.exe).Source
foreach ($more in '--retry 2 --retry-max-time 30', '') { $a = @("-fsSL --connect-timeout 15 --max-time 30 $more http://127.0.0.1:8123/x" -split '\s+'); $o = & cmd.exe /c "curl.exe $($a -join ' ') 2>&1"; "RESULT '$more': exit $LASTEXITCODE, said: $($o -join ' | ')" }
Stop-Process -Id $p.Id -Force; exit 0
