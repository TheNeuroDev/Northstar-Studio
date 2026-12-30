$ErrorActionPreference = 'Continue'
$repo = Split-Path -Parent $PSScriptRoot; $ns = 'C:\Northstar'; $eng = "$ns\Engine"
New-Item -ItemType Directory -Force -Path $eng, "$ns\Studio", "$ns\Chats", "$ns\Code\proj" | Out-Null
Copy-Item -Path "$repo\desktop\*" -Destination $eng -Recurse -Force
New-Item -ItemType Directory -Force -Path "$eng\logs", "$eng\secrets", "$eng\config", "$eng\tools\opencode" | Out-Null
Copy-Item "$env:SystemRoot\System32\where.exe" "$eng\tools\opencode\opencode.exe"
$s = [IO.File]::ReadAllText("$eng\tools\setup-agent-user.ps1")
$a = $s.IndexOf('# 4. Everything else'); $b = $s.IndexOf('# 5. The scheduled task')
[IO.File]::WriteAllText("$eng\tools\setup-a.ps1", $s.Substring(0, $a) + $s.Substring($b))
$c = $s.IndexOf('foreach ($d in $deny) {')
[IO.File]::WriteAllText("$eng\tools\setup-b.ps1", $s.Substring(0, $c) + $s.Substring($b))
[IO.File]::WriteAllText("$eng\tools\agent-sandbox-probe.ps1", @'
function T($n, [scriptblock]$b) { try { $r = & $b; "ok   $n $r" } catch { "FAIL $n"; $_.Exception.ToString() -split "`n" | Select-Object -First 12 } }
$ErrorActionPreference = 'Stop'
whoami /priv
foreach ($p in 'C:\', 'C:\Northstar', 'C:\Northstar\Engine', 'C:\Northstar\Engine\agent', 'C:\Northstar\Engine\agent\home', 'C:\Northstar\Code', 'C:\Northstar\Code\proj') {
    T "list $p" { @([IO.Directory]::GetFileSystemEntries($p)).Count }; T "Get-Item $p" { (Get-Item -LiteralPath $p).Name } }
foreach ($d in 'C:\Northstar\Engine\agent\home', 'C:\Northstar\Code\proj') {
    "---- $d"
    T 'net delete' { [IO.File]::WriteAllText("$d\a.txt", 'x'); [IO.File]::Delete("$d\a.txt") }
    T 'cmd del' { [IO.File]::WriteAllText("$d\b.txt", 'x'); cmd /c del "$d\b.txt" 2>&1; Test-Path "$d\b.txt" }
    T 'Remove-Item' { [IO.File]::WriteAllText("$d\c.txt", 'x'); Remove-Item -LiteralPath "$d\c.txt" }
    T 'Remove-Item -Force' { [IO.File]::WriteAllText("$d\d.txt", 'x'); Remove-Item -LiteralPath "$d\d.txt" -Force }
    T 'Remove-Item relative' { Set-Location $d; [IO.File]::WriteAllText("$d\e.txt", 'x'); Remove-Item e.txt }
    T 'Remove-Item folder' { New-Item -ItemType Directory "$d\f" | Out-Null; Remove-Item -LiteralPath "$d\f" }
    T 'Get-Item' { [IO.File]::WriteAllText("$d\g.txt", 'x'); (Get-Item "$d\g.txt").Name }
    T 'Move-Item' { Move-Item "$d\g.txt" "$d\h.txt" }
    T 'pwsh7' { & 'C:\Program Files\PowerShell\7\pwsh.exe' -NoProfile -c "Set-Content '$d\i.txt' x; Remove-Item '$d\i.txt'" 2>&1 }
    icacls "$d\c.txt"
}
"RESULT PASS"
'@)
foreach ($x in 'a', 'b') { "==== setup-$x"; & powershell -NoProfile -ExecutionPolicy Bypass -File "$eng\tools\setup-$x.ps1" 2>&1 | ForEach-Object { "$_" } }
exit 1
