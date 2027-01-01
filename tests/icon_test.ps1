# The star and the name are inside the program: Windows itself is asked how many icons the file has, for its largest one,
# and what it calls the program.
# Runs where the program was just built (the engine room's Windows job); on another system there is nothing to ask.
#   powershell -File tests\icon_test.ps1 -Exe <northstar.exe>
param([Parameter(Mandatory = $true)][string]$Exe)
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { Write-Output 'Only Windows keeps an icon inside a program.'; exit 3 }
$Exe = (Resolve-Path -LiteralPath $Exe).Path
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
Add-Type -Namespace Northstar -Name Shell -MemberDefinition @'
[DllImport("shell32.dll", CharSet = CharSet.Unicode)] public static extern uint ExtractIconEx(string file, int index, IntPtr[] large, IntPtr[] small, uint count);
[DllImport("shell32.dll", CharSet = CharSet.Unicode)] public static extern uint SHDefExtractIcon(string file, int index, uint flags, out IntPtr large, out IntPtr small, uint size);
[DllImport("user32.dll")] public static extern bool DestroyIcon(IntPtr icon);
'@
$n = [Northstar.Shell]::ExtractIconEx($Exe, -1, $null, $null, 0)
Check "Windows finds one icon in the program ($n)" ($n -eq 1)
$plain = [Northstar.Shell]::ExtractIconEx("$env:SystemRoot\System32\where.exe", -1, $null, $null, 0)
Check "(and none in a program that has none: $plain)" ($plain -eq 0)
# The largest size, as Explorer's biggest view asks for it.
$big = [IntPtr]::Zero; $small = [IntPtr]::Zero
$hr = [Northstar.Shell]::SHDefExtractIcon($Exe, 0, 0, [ref]$big, [ref]$small, 256)
Add-Type -AssemblyName System.Drawing
$size = if ($big -ne [IntPtr]::Zero) { ([Drawing.Icon]::FromHandle($big)).Width } else { 0 }
Check "Windows can draw it at 256 points ($size)" ($hr -eq 0 -and $size -eq 256)
foreach ($h in $big, $small) { if ($h -ne [IntPtr]::Zero) { [void][Northstar.Shell]::DestroyIcon($h) } }
# The name: what Task Manager and the firewall's question show in place of the file's name.
$words = (Get-Item -LiteralPath $Exe).VersionInfo
Check "Windows calls the program Northstar ($($words.FileDescription))" ($words.FileDescription -eq 'Northstar')
Check "and knows its product, its file and its version ($($words.ProductName), $($words.OriginalFilename), $($words.FileVersion))" ($words.ProductName -eq 'Northstar' -and $words.OriginalFilename -eq 'northstar.exe' -and $words.FileVersion -match '^\d+\.\d+\.\d+' -and $words.FileMajorPart -ge 1)
if ($fails) { "$fails failed"; exit 1 }
'icon: all ok'; exit 0
