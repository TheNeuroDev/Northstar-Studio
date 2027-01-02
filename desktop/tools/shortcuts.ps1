# Northstar's own icons: a shortcut on the Desktop and one in the Start menu that open this computer's page in your browser
# (through Explorer). Setup and Manage switch them on and off (gw\setup.ps1, /gw/shortcuts). Nothing makes them unasked.
# "Northstar" can be taken by something else of yours (one that opens another computer's Northstar, or a folder). That one is
# never touched: this computer's then gets a name of its own beside it.
$LinkNames = 'Northstar.lnk', 'Northstar on this computer.lnk'
function Get-LinkDirs { @{ desktop = [Environment]::GetFolderPath('Desktop'); start = [Environment]::GetFolderPath('Programs') } }
# $null = none there, $true = opens this computer's page, $false = something else
function Test-OurLink([string]$l, [int]$port = 1240) {
    if (-not (Test-Path -LiteralPath $l)) { return $null }
    $x = (New-Object -ComObject WScript.Shell).CreateShortcut($l)
    return [bool]($x.TargetPath -like '*\explorer.exe' -and [string]$x.Arguments -match "^http://127\.0\.0\.1:$port(/|$)")
}
function Get-OurLinks([string]$dir, [int]$port = 1240) { @($LinkNames | ForEach-Object { "$dir\$_" } | Where-Object { Test-OurLink $_ $port }) }
# Puts one in $dir or takes it away. Its path, or '' when there is none now.
function Set-OurLink([string]$dir, [bool]$on, [string]$icon, [int]$port = 1240) {
    if (-not $dir) { throw 'Windows did not say where that folder is.' }
    $have = @(Get-OurLinks $dir $port)
    if (-not $on) { foreach ($l in $have) { Remove-Item -LiteralPath $l -Force -ErrorAction Stop }; return '' }
    if ($have) { return $have[0] }
    $free = @($LinkNames | ForEach-Object { "$dir\$_" } | Where-Object { -not (Test-Path -LiteralPath $_) })
    if (-not $free) { throw "$dir has shortcuts of both names already, and they open something else. Rename one of them, then try again." }
    [void][IO.Directory]::CreateDirectory($dir)
    $x = (New-Object -ComObject WScript.Shell).CreateShortcut($free[0])
    $x.TargetPath = "$env:WINDIR\explorer.exe"; $x.Arguments = "http://127.0.0.1:$port/"; $x.IconLocation = "$icon,0"; $x.Description = 'Open Northstar in your browser'; $x.Save()
    return $free[0]
}
