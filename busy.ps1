# What main and the draft do when GitHub's API refuses.
[IO.File]::WriteAllText("$PWD\srv.ps1", '$s = New-Object Net.Sockets.TcpListener ([Net.IPAddress]::Loopback), 8123; $s.Start(); while ($true) { $c = $s.AcceptTcpClient(); $t = $c.GetStream(); $b = New-Object byte[] 4096; [void]$t.Read($b, 0, 4096); $o = [Text.Encoding]::ASCII.GetBytes("HTTP/1.1 403 Forbidden`r`nContent-Length: 2`r`nConnection: close`r`n`r`n{}"); $t.Write($o, 0, $o.Length); $c.Close() }')
$p = Start-Process powershell.exe "-NoProfile -ExecutionPolicy Bypass -File `"$PWD\srv.ps1`"" -WindowStyle Hidden -PassThru; Start-Sleep 4
$tamper = 'Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem; $z = [IO.Compression.ZipFile]::Open("$new\northstar.zip", "Update"); $s = ($z.Entries | Where-Object FullName -like "*/scripts/install.ps1" | Select-Object -First 1).Open(); [void]$s.Seek(0, "End"); $s.WriteByte(35); $s.Dispose(); $z.Dispose(); '
$at = 'Add-Type -AssemblyName System.IO.Compression.FileSystem'
foreach ($ref in '49fdeefc52a0f2ef96b908f3c30802bdc0cea9cd', 'b8f8be178b1c10072a778d3f882a0e372b12c0d3', '0860004ea8530f905dce9a02cf2ec8af541089ce') {
    "== $ref"; $t = (Invoke-WebRequest -UseBasicParsing "https://raw.githubusercontent.com/TheNeuroDev/Northstar-Studio/$ref/get.ps1").Content.Replace('https://api.github.com/', 'http://127.0.0.1:8123/')
    foreach ($how in 'as it is', 'changed on the way') {
        [IO.File]::WriteAllText("$PWD\g.ps1", $(if ($how -eq 'as it is') { $t } else { $t.Replace($at, $tamper + $at) }))
        $w = [Diagnostics.Stopwatch]::StartNew(); $o = @(& powershell -NoProfile -ExecutionPolicy Bypass -File g.ps1 -Version $ref -Plan 2>&1 | ForEach-Object { "$_" }); "  RESULT $how ($([int]$w.Elapsed.TotalSeconds) s): plan reached=$([bool]($o -match 'Northstar install: plan'))"; $o | Select-Object -First 4 | ForEach-Object { "      $_" }
    }
}
foreach ($ref in '49fdeefc52a0f2ef96b908f3c30802bdc0cea9cd', '0860004ea8530f905dce9a02cf2ec8af541089ce') {
    $t = (Invoke-WebRequest -UseBasicParsing "https://raw.githubusercontent.com/TheNeuroDev/Northstar-Studio/$ref/desktop/tools/install-parts.ps1").Content.Replace('https://api.github.com/', 'http://127.0.0.1:8123/'); [IO.File]::WriteAllText("$PWD\desktop\tools\x.ps1", $t)
    . "$PWD\desktop\tools\x.ps1"; $e = $Engines[0]; $ErrorActionPreference = 'Continue'
    try { $f = if (Get-Command Get-EngineRelease -ErrorAction SilentlyContinue) { Get-EngineRelease $e } else { Find-Release $e.repo $e.main $e.tag }; "  RESULT Chat on $($ref): $($f.rel.tag_name) $($f.main.name)" } catch { "  RESULT Chat on $($ref) fails: $($_.Exception.Message)" }
}
Stop-Process -Id $p.Id -Force; exit 0
