# Whose Northstar this is, and where that account's folders are (scripts\install.ps1; tools\uninstall.ps1 has a copy of Get-Person in itself).
# Windows' permission can come from another account: when yours has no administrator rights you type an administrator's
# password, and what runs then runs as that administrator. Northstar still belongs to you, not to them.
#   Get-Person 'S-1-5-...' or 'PC\name'   that account
#   Get-Person ''                         whoever is signed in to this desktop (also from a window opened as another
#                                         administrator), else the account this runs as
# @{ sid; name; me (this runs as that account); profile; local; roaming; desktop }
function Get-Person([string]$who) {
    $me = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    if (-not $who) {
        $here = @(Get-CimInstance Win32_Process -Filter "Name='explorer.exe' AND SessionId=$((Get-Process -Id $PID).SessionId)" -ErrorAction SilentlyContinue |
            ForEach-Object { (Invoke-CimMethod -InputObject $_ -MethodName GetOwnerSid -ErrorAction SilentlyContinue).Sid } | Where-Object { $_ } | Select-Object -Unique)
        $who = if ($here.Count -eq 1) { $here[0] } else { $me }
    }
    $sid = if ($who -match '^S-1-[\d-]+$') { $who } else { (New-Object Security.Principal.NTAccount($who)).Translate([Security.Principal.SecurityIdentifier]).Value }
    if ($sid -eq $me) {
        return @{ sid = $sid; name = "$env:USERDOMAIN\$env:USERNAME"; me = $true; profile = $env:USERPROFILE; local = $env:LOCALAPPDATA; roaming = $env:APPDATA; desktop = [Environment]::GetFolderPath('Desktop') }
    }
    $p = [string](Get-ItemProperty -LiteralPath "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList\$sid" -ErrorAction Stop).ProfileImagePath
    # Their Desktop can be somewhere else (OneDrive). Read as it is stored: Windows would fill in this account's folder.
    $k = [Microsoft.Win32.Registry]::Users.OpenSubKey("$sid\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders")
    $d = if ($k) { [string]$k.GetValue('Desktop', '', 'DoNotExpandEnvironmentNames') -replace '^%USERPROFILE%', $p.Replace('$', '$$') }
    if (-not $d -or $d -match '%') { $d = "$p\Desktop" }
    return @{ sid = $sid; name = (New-Object Security.Principal.SecurityIdentifier($sid)).Translate([Security.Principal.NTAccount]).Value; me = $false
        profile = $p; local = "$p\AppData\Local"; roaming = "$p\AppData\Roaming"; desktop = $d }
}
