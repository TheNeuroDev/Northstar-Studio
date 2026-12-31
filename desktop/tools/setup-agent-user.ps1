# Puts Northstar Code's agent in its own Windows user, so Windows keeps it inside the Code folder: its file tools,
# its shell commands and its add-ons alike. Run once, in an administrator PowerShell (again any time: it repairs).
#   powershell -ExecutionPolicy Bypass -File C:\Northstar\Engine\tools\setup-agent-user.ps1
# What it does (tools\uninstall.ps1 undoes all of it):
#   1. a standard Windows user "NorthstarAgent" ("Northstar Agent"), hidden from the sign-in screen, random password
#      nobody knows (the scheduled task keeps it), allowed to run scheduled tasks ("log on as a batch job")
#   2. locks Northstar's folders (engine, Studio, Chats, Data, Code and the folder that holds them) to SYSTEM,
#      Administrators and you: Windows' default lets every account on the PC change folders made at the top of a drive
#   3. the agent may change only the Code folder's projects and its own folder (<engine>\agent\home); it may read
#      OpenCode, its config (<engine>\agent\config) and Northstar's OpenCode settings (%ProgramData%\opencode),
#      which it can't change
#   4. your other drives, the other folders at the top of the system drive and the shared Public user folder get a "deny"
#      for the agent only, and so does anything made at the top of the system drive later. Windows writes that rule onto
#      every file below, which takes minutes on a full drive (it says so while it works).
#   5. scheduled task "Northstar Code Agent" starts OpenCode as the agent (mode.ps1 code / ocsync use it)
#   6. moves OpenCode's chats (a copy; the old folder stays) and runs the break-out test (tools\agent-sandbox-test.ps1).
#      Code stays off from the first change here until every probe of that test passes (config\agent-wall.json).
# What the wall promises: the agent can't open, list or change anything on this PC's drives except the Code projects,
# its own folder, the extra folders you gave it, and what Windows itself lets every account use (it reads Windows and
# Program Files; in ProgramData and Windows\Temp any account may add files of its own). It can see the names at the top of the system drive, but not make anything there. What it can't
# promise: a drive without Windows permissions (exFAT, FAT32: most memory cards and sticks), and a file or folder that
# carries its own permission for every user. The first kind is named here and in Code > Settings.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$Root = Split-Path -Parent $PSScriptRoot
. "$Root\llm-config.ps1"
if (-not ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'Run this in an administrator PowerShell (right-click PowerShell > Run as administrator).'
}
$sys = $env:SystemDrive.TrimEnd('\') + '\'
function Say($t) { Write-Output "  $t" }
$before = Get-AgentWall
$redo = -not $before -or $before['state'] -ne 'ok'   # a set-up that stopped half way: write every rule again
Set-AgentWall 'unfinished' 'its set-up stopped half way'

# Who owns Northstar: the user the gateway task runs as (else whoever runs this).
$owner = "$env:USERDOMAIN\$env:USERNAME"
$gt = Get-ScheduledTask -TaskName 'Northstar Gateway' -ErrorAction SilentlyContinue
if ($gt -and $gt.Principal.UserId) { $owner = $gt.Principal.UserId; if ($owner -notmatch '\\') { $owner = "$env:COMPUTERNAME\$owner" } }
$ownerSid = (New-Object Security.Principal.NTAccount($owner)).Translate([Security.Principal.SecurityIdentifier]).Value
Write-Output "Northstar owner: $owner"

# 1. The user.
Add-Type -AssemblyName System.Web
$pw = [Web.Security.Membership]::GeneratePassword(40, 8)
$sec = ConvertTo-SecureString $pw -AsPlainText -Force
if (Get-LocalUser -Name $AgentUser -ErrorAction SilentlyContinue) { Set-LocalUser -Name $AgentUser -Password $sec; Say "user ${AgentUser}: exists (new password)" }
else {
    New-LocalUser -Name $AgentUser -Password $sec -FullName 'Northstar Agent' -Description 'Runs the Northstar Code agent' -PasswordNeverExpires -UserMayNotChangePassword | Out-Null
    Add-LocalGroupMember -SID 'S-1-5-32-545' -Member $AgentUser   # Users (standard account; never Administrators)
    Say "user ${AgentUser}: created"
}
$sid = (New-Object Security.Principal.NTAccount($AgentUser)).Translate([Security.Principal.SecurityIdentifier]).Value
$k = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon\SpecialAccounts\UserList'
New-Item -Path $k -Force | Out-Null; New-ItemProperty -Path $k -Name $AgentUser -Value 0 -PropertyType DWord -Force | Out-Null
. "$PSScriptRoot\agent-lsa.ps1"
$e = [NsLsa]::Set($sid, 'SeBatchLogonRight', $true); if ($e) { throw "could not allow $AgentUser to run scheduled tasks (error $e)" }
$sb = [ordered]@{ user = $AgentUser; sid = $sid; owner = $owner; ownerSid = $ownerSid; created = (Get-Date).ToString('s'); denied = @(); granted = @(); refused = @(); seen = @() }
$old = Get-AgentSandbox
if ($old) { $sb.created = $old['created']; if ($old['denied']) { $sb.denied = @($old['denied']) }; if ($old['granted']) { $sb.granted = @($old['granted']) }; if ($old['seen']) { $sb.seen = @($old['seen']) } }

# Stop OpenCode while its folders change.
$wasRunning = [bool](Get-Process opencode -ErrorAction SilentlyContinue)
Get-ScheduledTask -TaskName $AgentTask -ErrorAction SilentlyContinue | Stop-ScheduledTask -ErrorAction SilentlyContinue
Get-Process opencode -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue

# 2. Lock Northstar's folders.
$paths = Get-NorthstarPaths
$eng = (Get-Item -LiteralPath $NorthstarRoot).FullName
$t = (Get-Item -LiteralPath $NorthstarRoot).Target; if ($t) { $eng = @($t)[0] }   # an older setup's C:\AI may be a junction to the real folder
New-Item -ItemType Directory -Force -Path $paths.data | Out-Null   # made now: a folder that comes later would be open to the agent
$roots = @($eng, $paths.code, $paths.studio, $paths.chats, $paths.data) | ForEach-Object { [IO.Path]::GetFullPath($_).TrimEnd('\') } | Select-Object -Unique
$parent = Split-Path $roots[0]
if ($parent -and ($roots | Where-Object { (Split-Path $_) -ne $parent }).Count -eq 0 -and $parent.Length -gt 3 -and $parent -notlike "$env:SystemDrive\Users*") { $roots = @($parent) }
foreach ($r in $roots) {
    if (-not (Test-Path -LiteralPath $r)) { continue }
    icacls $r /inheritance:r /grant:r (Get-AclOwnerOnly $sb $true $null) /Q | Out-Null
    # Explicit grants further down to Everyone, Authenticated Users, Users or Interactive (the agent is in some of them).
    & { $ErrorActionPreference = 'Continue'; icacls "$r\*" /remove:g '*S-1-1-0' '*S-1-5-11' '*S-1-5-32-545' '*S-1-5-4' /T /C /Q 2>$null | Out-Null }
    Say "locked $r to SYSTEM, Administrators and $owner"
}

# 3. What the agent may use.
New-Item -ItemType Directory -Force -Path $AgentDir | Out-Null
icacls $AgentDir /inheritance:r /grant:r (Get-AclOwnerOnly $sb $true 'RX') /Q | Out-Null
New-Item -ItemType Directory -Force -Path "$AgentConfigDir\opencode", $AgentHome, $paths.code | Out-Null
icacls $AgentHome /grant "*${sid}:(OI)(CI)M" /Q | Out-Null
Copy-Item -LiteralPath "$PSScriptRoot\agent-launch.ps1" "$AgentDir\launch.ps1" -Force
# Projects: change anything inside them; the Code folder itself only listed (new projects come from Northstar).
icacls $paths.code /grant "*${sid}:(OI)(CI)(IO)M" "*${sid}:RX" /Q | Out-Null
# OpenCode itself (and the sign-in gate's copy of it are not needed by the agent).
icacls "$Root\tools\opencode" /grant "*${sid}:(OI)(CI)RX" /Q | Out-Null
# PowerShell looks at every folder above a file before it deletes or moves one, so its Remove-Item fails with "Access is
# denied" in a folder the agent may change when one above it answers nothing at all. Let the agent see that those folders
# exist (their attributes, on that folder only): it still can't list or open anything in them.
foreach ($d in $AgentHome, $paths.code, "$Root\tools\opencode") {
    for ($up = Split-Path ([IO.Path]::GetFullPath($d)); $up -and $up.Length -gt 3; $up = Split-Path $up) {
        if (@((Get-Acl -LiteralPath $up).GetAccessRules($true, $false, [Security.Principal.SecurityIdentifier]) | Where-Object { $_.IdentityReference.Value -eq $sid }).Count) { continue }
        icacls $up /grant "*${sid}:(RA,S)" /Q | Out-Null; $sb.seen += $up
    }
}
Say "agent may change: $($paths.code) (projects), $AgentHome; may read: $AgentDir, $Root\tools\opencode"
Say "OpenCode settings folder locked: $(Lock-OcSystemDir) (Northstar writes it; the agent may only read it)"

# 4. Everything else at the top of the drives.
$skip = @('Windows', 'Program Files', 'Program Files (x86)', 'ProgramData', 'Users', '$Recycle.Bin', 'System Volume Information', 'Recovery', 'PerfLogs', 'Documents and Settings', '$WinREAgent', 'OneDriveTemp')
$deny = New-Object System.Collections.ArrayList
foreach ($x in Get-ChildItem -LiteralPath $sys -Force -Directory -ErrorAction SilentlyContinue) {
    if ($x.Name -in $skip -or $x.LinkType) { continue }   # Windows' own folders; links (an older C:\AI) point into locked folders
    $full = $x.FullName.TrimEnd('\')
    if ($roots | Where-Object { $full -eq $_ -or $_.StartsWith("$full\") -or $full.StartsWith("$_\") }) { continue }
    [void]$deny.Add($full)
}
foreach ($dv in Get-AgentDrives) { if ($dv.FileSystem -in 'NTFS', 'ReFS') { [void]$deny.Add($dv.DeviceID + '\') } }   # llm-config.ps1; the others: see the end
[void]$deny.Add("$env:SystemDrive\Users\Public")
# The top of the system drive itself: Windows lets every account make files and folders there, and a folder made there
# later inherits that. The agent gets no files or folders of its own there, and an inherited deny on everything below
# that doesn't keep its own permissions (Windows, Program Files, ProgramData and Users do, so they stay readable).
# A drive's top folder has no parent, yet some PCs mark its entries "inherited": rewriting its list (icacls does) then
# drops them all, locking everyone out. So turn them into plain entries first, and add the denies in the same write.
$RootDeny = {
    param($root, $sid, $whole)
    $ErrorActionPreference = 'Stop'
    $acl = Get-Acl -LiteralPath $root
    if (@($acl.Access | Where-Object { $_.IsInherited }).Count) { $acl.SetAccessRuleProtection($true, $true) }
    $id = New-Object Security.Principal.SecurityIdentifier($sid)
    $all = [Security.AccessControl.InheritanceFlags]'ContainerInherit, ObjectInherit'
    # The top folder: nothing may be made there, and on another drive not listed either. That the drive exists stays visible
    # (its attributes): Northstar may be on it, see above. Everything below: nothing at all.
    $top = 'WriteData, AppendData, WriteExtendedAttributes, WriteAttributes'
    if ($whole) { $top += ', ReadData, ReadExtendedAttributes, ExecuteFile, DeleteSubdirectoriesAndFiles, Delete, ChangePermissions, TakeOwnership' }
    $acl.PurgeAccessRules($id)
    $acl.AddAccessRule((New-Object Security.AccessControl.FileSystemAccessRule($id, 'ReadAttributes, Synchronize', 'None', 'None', 'Allow')))
    $acl.AddAccessRule((New-Object Security.AccessControl.FileSystemAccessRule($id, $top, 'None', 'None', 'Deny')))
    $acl.AddAccessRule((New-Object Security.AccessControl.FileSystemAccessRule($id, 'FullControl', $all, 'InheritOnly', 'Deny')))
    [IO.Directory]::SetAccessControl($root, $acl)
    $chk = (Get-Acl -LiteralPath $root).Access
    if (-not ($chk | Where-Object { $_.AccessControlType -eq 'Allow' -and $_.IdentityReference.Translate([Security.Principal.SecurityIdentifier]).Value -eq 'S-1-5-32-544' })) { throw "$root lost its Administrators entry: stop and repair it" }
}
$FolderDeny = { param($d, $sid) $o = & icacls.exe $d /deny "*${sid}:(OI)(CI)F" /Q 2>&1; if ($LASTEXITCODE) { throw "$($o | Select-Object -Last 1)" } }
# Runs one of these and says every half minute that it still works: a full drive takes minutes, and silence reads as stuck.
function Long($what, [scriptblock]$do, $a) {
    $ps = [powershell]::Create(); $t = [Diagnostics.Stopwatch]::StartNew()
    try {
        [void]$ps.AddScript($do.ToString()); foreach ($x in $a) { [void]$ps.AddArgument($x) }
        $h = $ps.BeginInvoke()
        while (-not $h.AsyncWaitHandle.WaitOne(30000)) { Say "  still working on $what ($([math]::Round($t.Elapsed.TotalMinutes, 1)) min)" }
        [void]$ps.EndInvoke($h)
        if ($t.Elapsed.TotalSeconds -ge 5) { Say "  $what done ($([int]$t.Elapsed.TotalSeconds) s)" }
    } finally { $ps.Dispose() }
}
# Still there from a set-up that passed its test: not written again.
if ($redo -or -not (Test-AgentDeny $sys $sid)) { Say "keeping the agent out of $sys (Windows writes the rule onto every file: minutes on a full drive)"; Long $sys $RootDeny @($sys, $sid, $false) }
if ($sb.denied -notcontains $sys) { $sb.denied += $sys }
# Links there that lead into Northstar (an older setup's C:\AI link) inherit that deny on the link itself: let the agent through.
foreach ($x in Get-ChildItem -LiteralPath $sys -Force -Directory -ErrorAction SilentlyContinue | Where-Object { $_.LinkType }) {
    $tg = [IO.Path]::GetFullPath(@($x.Target)[0]).TrimEnd('\')
    if ($roots | Where-Object { $tg -eq $_ -or $tg.StartsWith("$_\") }) {
        # An allow next to the inherited deny was not enough (OpenCode's stat of the link got EPERM): keep the link's
        # other entries but stop it inheriting, drop the deny, and let the agent read it.
        icacls $x.FullName /L /inheritance:d /Q | Out-Null
        icacls $x.FullName /L /remove:d "*$sid" /Q | Out-Null
        icacls $x.FullName /L /grant "*${sid}:RX" /Q | Out-Null
    }
}
$given = @(foreach ($g in $sb.granted) { if ($g) { ([string]$g['path']).TrimEnd('\') } })
foreach ($d in $deny) {
    if ($given -contains $d.TrimEnd('\')) { continue }   # you gave it to the agent (Code > Settings): mode.ps1 looks after its rules
    # A folder that takes all its permissions from the top of the drive has the rule by now: writing it twice only takes twice as long.
    $drive = $d.Length -le 3
    if (-not (Test-AgentDeny $d $sid) -or ($redo -and $drive)) {
        if ($drive) { Say "keeping the agent out of $d" }
        try { if ($drive) { Long $d $RootDeny @($d, $sid, $true) } else { Long $d $FolderDeny @($d, $sid) } } catch { Say "could not add the rule on ${d}: $($_.Exception.GetBaseException().Message)" }
        if (-not (Test-AgentDeny $d $sid)) { $sb.refused += $d; continue }
    }
    if ($sb.denied -notcontains $d) { $sb.denied += $d }
}
Say "agent denied: $($sb.denied -join ', ')"

# 5. The scheduled task (the password is given to Task Scheduler only).
$a = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$AgentDir\launch.ps1`""
$s = New-ScheduledTaskSettingsSet -ExecutionTimeLimit 0 -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -MultipleInstances IgnoreNew
Register-ScheduledTask -TaskName $AgentTask -Action $a -Settings $s -User $AgentUser -Password $pw -RunLevel Limited -Force | Out-Null
$pw = $null; $sec = $null
# With the fence switched off the agent runs as you, without your administrator rights (S4U: no password stored). Windows
# lets an administrator make such a task only for himself: for another account it is one that runs while they are signed in.
$as = if ($ownerSid -eq [Security.Principal.WindowsIdentity]::GetCurrent().User.Value) { 'S4U' } else { 'Interactive' }
Register-ScheduledTask -TaskName $AgentTaskOwner -Action $a -Settings $s -Principal (New-ScheduledTaskPrincipal -UserId $owner -LogonType $as -RunLevel Limited) -Force | Out-Null
Say "tasks: $AgentTask, $AgentTaskOwner"

# 6. OpenCode's chats move along (copied; the old folder stays as a backup).
$oldData = Join-Path ([Environment]::GetFolderPath('UserProfile')) '.local\share\opencode'
if ($owner -ne "$env:USERDOMAIN\$env:USERNAME") { $oldData = "$env:SystemDrive\Users\$($owner.Split('\')[-1])\.local\share\opencode" }
if ((Test-Path -LiteralPath $oldData) -and -not (Test-Path -LiteralPath "$AgentHome\data\opencode")) {
    robocopy $oldData "$AgentHome\data\opencode" /E /NFL /NDL /NJH /NJS /NP /R:1 /W:1 | Out-Null
    icacls "$AgentHome\data" /reset /T /C /Q | Out-Null
    Say "copied OpenCode's chats from $oldData"
}
Save-AgentSandbox $sb
Write-Output "ok: $AgentUser set up"

# Write OpenCode's settings, try to break out, and only then start it again if it ran.
& powershell -NoProfile -ExecutionPolicy Bypass -File "$Root\mode.ps1" ocsync
& powershell -NoProfile -ExecutionPolicy Bypass -File "$PSScriptRoot\agent-sandbox-test.ps1"
if ($LASTEXITCODE -ne 0) { Write-Output 'The break-out test failed, so Code stays off (see the FAIL lines above). Run this again once they are fixed.'; exit 1 }
if ($wasRunning) { & powershell -NoProfile -ExecutionPolicy Bypass -File "$Root\mode.ps1" workspace }
exit 0
