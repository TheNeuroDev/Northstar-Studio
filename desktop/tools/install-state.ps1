# What is being installed, and how far it is: one small file per part in <Engine>\install, written by whoever installs it
# (tools\install-parts.ps1 and the setup scripts it runs) and shown by the page (gw\install.ps1). Dot-sourced by them and by
# scripts\install.ps1. A part without a file was never asked for.
#   <key>.json  {state, text, done, total, error, by}
#     state  waiting | running | ok | failed | off (you left it out, so an update doesn't bring it back)
#            old (files of an older Northstar that nobody has asked for since: a tick brings it up to date)
#     text   what is happening now;  done, total  real bytes, 0 = not known, and then the page shows no percentage
#     by     fingerprint of the setup script that installed it: an update runs it again only when it has changed
$InstallRoot = Split-Path -Parent $PSScriptRoot
$InstallDir = "$InstallRoot\install"
# In the order they are installed. Code needs administrator rights, so it has an installer of its own beside the others.
$InstallParts = [ordered]@{ llm = 'Chat'; image = 'Image and video'; voice = 'Voice'; music = 'Music'; clip = 'Clip'; cad = '3D CAD'; code = 'Code' }
# What each one downloads, keeps on the disk, and needs there while it is installed, in bytes. Measured on clean Windows
# computers on 2026-12-31, each part alone. The page shows the first beside the part's tick and the sum on Next: nothing of it is fetched before that press.
# Models you pick come on top. Measure again when a setup script gets another version of something large.
$InstallSizes = @{
    llm = @(795e6, 1.5e9, 4e9); image = @(983e6, 1.3e9, 4e9); voice = @(3708e6, 6.7e9, 12.5e9); music = @(4190e6, 7e9, 14e9)
    clip = @(3395e6, 4.8e9, 5.5e9); cad = @(350e6, 1.2e9, 1.5e9); code = @(172e6, 0.3e9, 0.5e9)
}
# Room for these parts: what they all keep, and the most that one of them needs besides while it is installed.
function Get-RoomFor([string[]]$keys) { $keep = 0.0; $more = 0.0; foreach ($k in $keys) { $s = $InstallSizes[$k]; $keep += $s[1]; if ($s[2] - $s[1] -gt $more) { $more = $s[2] - $s[1] } }; return [long]($keep + $more) }
Add-Type -AssemblyName System.Web.Extensions
$InstallSer = New-Object System.Web.Script.Serialization.JavaScriptSerializer
$InstallSeen = @{}

# A file is being written the moment it is read now and then: look again, then go by what it said before.
function Get-InstallPart([string]$key) {
    $f = "$InstallDir\$key.json"
    for ($i = 0; $i -lt 3; $i++) {
        if (-not [IO.File]::Exists($f)) { $InstallSeen.Remove($key); return $null }
        try { $d = $InstallSer.DeserializeObject([IO.File]::ReadAllText($f)); if ($d -and $d['state']) { $InstallSeen[$key] = $d; return $d } } catch {}
        Start-Sleep -Milliseconds 15
    }
    return $InstallSeen[$key]
}
function Set-InstallPart([string]$key, [string]$state, [string]$text = '', [long]$done = 0, [long]$total = 0, [string]$err = '') {
    $old = Get-InstallPart $key
    $d = [ordered]@{ state = $state; text = $text; done = $done; total = $total; error = $err; by = $(if ($state -eq 'ok') { Get-InstallBy $key } elseif ($old) { [string]$old['by'] } else { '' }) }
    [void][IO.Directory]::CreateDirectory($InstallDir)
    for ($i = 0; $i -lt 10; $i++) { try { [IO.File]::WriteAllText("$InstallDir\$key.json", $InstallSer.Serialize($d)); return } catch { Start-Sleep -Milliseconds 30 } }
}
function Get-InstallBy([string]$key) {
    $s = @{ voice = 'setup-audio.ps1'; music = 'setup-audio.ps1'; clip = 'setup-clip.ps1'; cad = 'setup-cad.ps1' }[$key]
    if (-not $s) { return '' }
    $h = [Security.Cryptography.SHA256]::Create(); try { return [BitConverter]::ToString($h.ComputeHash([IO.File]::ReadAllBytes("$PSScriptRoot\$s")), 0, 8).Replace('-', '') } finally { $h.Dispose() }
}
# Is its program on the disk? (Not: is it finished. A part still being installed can have its folder already.)
function Test-InstallPart([string]$key) {
    $r = $InstallRoot
    return [bool]$(switch ($key) {
        'llm' { Test-Path -LiteralPath "$r\llama.cpp\llama-server.exe" }
        'image' { Test-Path -LiteralPath "$r\sd\sd-server.exe" }
        'voice' { (Test-Path -LiteralPath "$r\audio\voice\.venv\Scripts\python.exe") -and (Test-Path -LiteralPath "$r\audio\speech\.venv\Scripts\python.exe") }
        'music' { (Test-Path -LiteralPath "$r\audio\ace-step\.venv") -and (Test-Path -LiteralPath "$r\tools\ffmpeg\bin\ffmpeg.exe") }
        'clip' { Test-Path -LiteralPath "$r\clip\.venv\Scripts\autoclip.exe" }
        'cad' { Test-Path -LiteralPath "$r\cad\.venv\Scripts\python.exe" }
        'code' { Test-Path -LiteralPath "$r\tools\opencode\opencode.exe" }
    })
}
# Windows 11's Smart App Control: switched on, it blocks every program without a signature that Microsoft doesn't know yet, and
# no single one can be let through. Most engines are such programs. 1 = on (0 off, 2 only watching): learn.microsoft.com,
# "Test your app with Smart App Control".
function Test-SmartAppControl { return (Get-ItemProperty -LiteralPath 'HKLM:\SYSTEM\CurrentControlSet\Control\CI\Policy' -ErrorAction SilentlyContinue).VerifiedAndReputablePolicyState -eq 1 }
# Does an installer run right now? Each one holds a name in Windows for as long as it lives ($kind: parts | code), so a
# computer that was switched off half way is told apart from one that is still busy.
function Get-InstallLockName([string]$kind) { "Global\NorthstarInstall-$kind" }
function Test-Installer([string]$kind) {
    try { [Threading.Mutex]::OpenExisting((Get-InstallLockName $kind)).Dispose(); return $true }
    catch [UnauthorizedAccessException] { return $true }   # it is there, and belongs to an administrator
    catch { return $false }
}

# ---- For the setup scripts: download and run things, and say how far it is ----
# $env:NORTHSTAR_PART: the part being installed. Not set (you ran a setup script yourself): nothing is written down.
function Say-Install([string]$text, [long]$done = 0, [long]$total = 0) { if ($env:NORTHSTAR_PART) { Set-InstallPart $env:NORTHSTAR_PART 'running' $text $done $total } }
# The size of a file that is still being written (the folder's own list only learns it when the file is closed).
function Get-SizeNow([string]$f) { try { $s = [IO.File]::Open($f, 'Open', 'Read', 'ReadWrite, Delete'); try { return $s.Length } finally { $s.Dispose() } } catch { return [long]0 } }
# Downloads $url to $dest with curl.exe. One that was cut off goes on where it stopped, when the server gives a size.
function Get-File([string]$url, [string]$dest, [string]$text, [long]$bytes = 0) {
    [void][IO.Directory]::CreateDirectory((Split-Path $dest))
    if (-not $bytes) { foreach ($l in @(& curl.exe -sIL --max-time 30 $url)) { if ($l -match '^HTTP/') { $bytes = 0 } elseif ($l -match '^content-length:\s*(\d+)') { $bytes = [long]$Matches[1] } } }
    $have = Get-SizeNow $dest
    if ($bytes -and $have -eq $bytes) { return }
    if (-not $bytes -or $have -gt $bytes) { Remove-Item -LiteralPath $dest -Force -ErrorAction SilentlyContinue }
    Say-Install $text $(if ($bytes) { $have } else { 0 }) $bytes
    $p = Start-Process -FilePath curl.exe -ArgumentList "-L --fail -s -S --connect-timeout 30 --speed-limit 1000 --speed-time 60 --retry 3 $(if ($bytes) { '-C - ' })-o `"$dest`" `"$url`"" -NoNewWindow -PassThru -RedirectStandardError "$dest.err"
    $null = $p.Handle   # or its exit code is lost
    while (-not $p.WaitForExit(1000)) { Say-Install $text (Get-SizeNow $dest) $bytes }
    $said = [string](Get-Content -LiteralPath "$dest.err" -ErrorAction SilentlyContinue | Select-Object -Last 1); Remove-Item -LiteralPath "$dest.err" -Force -ErrorAction SilentlyContinue
    if (-not $p.ExitCode) { return }
    if ($p.ExitCode -in 5, 6, 7, 18, 28, 35, 52, 55, 56, 92) { throw "The download was cut off. Check this computer's internet connection, then try again: it goes on where it stopped. ($(([uri]$url).Host), curl $($p.ExitCode))" }
    if ($p.ExitCode -eq 23) { throw "The download could not be saved. Is $(Split-Path -Qualifier $dest) full?" }
    throw "The download failed: $said ($url)"
}
# Runs a program with its output in $log and says how far it is: from uv's own lines ("Downloading torch (2.3GiB)",
# "Downloaded torch"), or from the size of the folder $grow, which it downloads into. Its exit code.
function Invoke-Setup([string]$exe, [string]$arguments, [string]$cwd, [string]$text, [string]$log, [string]$grow = '') {
    [void][IO.Directory]::CreateDirectory($InstallDir); $o = "$InstallDir\run-$PID.out"; $e = "$InstallDir\run-$PID.err"
    Say-Install $text
    $p = Start-Process -FilePath $exe -ArgumentList $arguments -WorkingDirectory $cwd -NoNewWindow -PassThru -RedirectStandardOutput $o -RedirectStandardError $e; $null = $p.Handle
    $read = { try { $s = [IO.File]::Open($e, 'Open', 'Read', 'ReadWrite, Delete'); try { (New-Object IO.StreamReader $s).ReadToEnd() } finally { $s.Dispose() } } catch { '' } }
    while (-not $p.WaitForExit(1000)) {
        if ($grow) { Say-Install $text ([long](Get-ChildItem -LiteralPath $grow -Recurse -File -Force -ErrorAction SilentlyContinue | ForEach-Object { Get-SizeNow $_.FullName } | Measure-Object -Sum).Sum) }
        else { $u = Get-UvProgress (& $read); if ($u) { Say-Install "$text$($u.text)" $u.done $u.total } }
    }
    $all = @(Get-Content -LiteralPath $o -ErrorAction SilentlyContinue) + @(Get-Content -LiteralPath $e -ErrorAction SilentlyContinue)
    Add-Content -LiteralPath $log -Value (@("> $exe $arguments") + @($all | Select-Object -Last 25) + "exit $($p.ExitCode)")
    $script:SetupSaid = [string]($all | Where-Object { $_ -match '\S' } | Select-Object -Last 1); $script:SetupAll = ($all | Select-Object -Last 25) -join "`n"
    Remove-Item -LiteralPath $o, $e -Force -ErrorAction SilentlyContinue
    return $p.ExitCode
}
# What a program's own words come to, for the page. '' = nothing it can name: its words are in the log.
function Get-SetupWhy([string]$t) {
    if ($t -match '(?i)os error 112\b|no space left|not enough space|disk is full') { return 'The drive is full. ' }
    if ($t -match '(?i)os error 4551\b|application control policy') { return 'Windows blocked one of its programs. ' }
    if ($t -match '(?i)os error (5|32)\b|access is denied|being used by another process') { return 'A file is in use: close what uses it, or restart the computer. ' }
    if ($t -match '(?i)dns error|timed out|error sending request|connection (was )?(reset|refused|closed|aborted)|failed to (fetch|download)') { return 'The download was cut off: check the internet connection. ' }
    return ''
}
# Every feature runs on a Python of Northstar's own (<Engine>\tools\python), never on one that happens to be on this computer.
# uv takes the computer's when it finds one, such as the Microsoft Store's. That one is a link in your user folder which doesn't
# start from the task that installs, and it goes when you remove it, and every feature built on it goes with it.
# $venv: an environment built on another Python is thrown away here, so the setup script makes it again.
function Use-OwnPython([string]$venv = '') {
    $env:UV_PYTHON_INSTALL_DIR = "$InstallRoot\tools\python"; $env:UV_CACHE_DIR = "$InstallRoot\tools\uv-cache"; $env:UV_PYTHON_PREFERENCE = 'only-managed'
    foreach ($n in 'UV_PYTHON', 'UV_SYSTEM_PYTHON', 'UV_PYTHON_DOWNLOADS', 'VIRTUAL_ENV', 'PYTHONHOME', 'PYTHONPATH') { Remove-Item "env:$n" -ErrorAction SilentlyContinue }
    if (-not $venv -or -not [IO.File]::Exists("$venv\pyvenv.cfg")) { return }
    $from = if ([IO.File]::ReadAllText("$venv\pyvenv.cfg") -match '(?m)^home\s*=\s*(.+?)\s*$') { $Matches[1] } else { '' }
    if ($from -match '\\tools\\python\\([^\\]+)\\?$' -and [IO.File]::Exists("$InstallRoot\tools\python\$($Matches[1])\python.exe") -and [IO.File]::Exists("$from\python.exe")) { return }
    try { Remove-Item -LiteralPath $venv -Recurse -Force -ErrorAction Stop } catch { throw "Its old files in $venv are in use. Restart the computer, then try again." }
}
# For uv: no version of a package that is younger than a month. Hardly a file in these packages has a signature, so on a PC with Windows'
# Smart App Control each one gets in only once Microsoft knows it, and a new one can be blocked. It also keeps out a harmful version, which
# is mostly found and taken down within days. The date itself and not "30 days": a uv that was here before may not know those words.
# Not for PyTorch's own list (setup-audio.ps1), which doesn't say how old its files are; those are pinned.
function Get-OldEnough { return "--exclude-newer $([DateTime]::UtcNow.AddDays(-30).ToString('yyyy-MM-ddTHH:mm:ss', [Globalization.CultureInfo]::InvariantCulture))Z" }
# The same, and it stops in plain words when it fails.
function Invoke-SetupOk([string]$exe, [string]$arguments, [string]$cwd, [string]$text, [string]$log, [string]$grow = '') {
    if (Invoke-Setup $exe $arguments $cwd $text $log $grow) { throw "It stopped at this step: $text. $(Get-SetupWhy $script:SetupAll)Try again goes on from there. The details are in $log" }
}
# uv keeps a second copy of everything it downloads (about 12 GB of disk with Voice and Music in). A part that is in doesn't need it, and the
# next one shares next to nothing with it, so it goes. It stays when a part failed: trying again then goes on from there.
function Clear-SetupCache { $c = "$InstallRoot\tools\uv-cache"; if ([IO.Directory]::Exists($c)) { & cmd.exe /d /c "rd /s /q `"$c`"" 2>$null } }
# uv starts all its big downloads together and names each with its size, then says when one is in.
function Get-UvProgress([string]$t) {
    $size = @{ KiB = 1KB; MiB = 1MB; GiB = 1GB }; $on = [ordered]@{}; $done = [long]0; $total = [long]0
    foreach ($m in [regex]::Matches($t, '(?m)^\s*(Downloading|Downloaded) (\S+)(?: \(([\d.]+)([KMG]iB)\))?\s*$')) {
        $n = $m.Groups[2].Value
        if ($m.Groups[1].Value -eq 'Downloading') { if ($m.Groups[4].Success) { $on[$n] = [long]([double]::Parse($m.Groups[3].Value, [Globalization.CultureInfo]::InvariantCulture) * $size[$m.Groups[4].Value]); $total += $on[$n] } }
        elseif ($on.Contains($n)) { $done += $on[$n]; $on.Remove($n) }
    }
    if (-not $total) { return $null }
    if (-not $on.Count) { return @{ text = ', unpacking'; done = 0; total = 0 } }
    $big = @($on.Keys | Sort-Object { $on[$_] } -Descending)[0]
    # One file is most of it (torch): uv never says how much of a file is in, so its size is said and the bar only moves,
    # instead of standing still for minutes.
    if ($on[$big] * 2 -gt $total) { return @{ text = ": $big ($(([double]$on[$big] / 1e9).ToString('0.0', [Globalization.CultureInfo]::InvariantCulture)) GB)"; done = 0; total = 0 } }
    return @{ text = ": $big"; done = $done; total = $total }
}
