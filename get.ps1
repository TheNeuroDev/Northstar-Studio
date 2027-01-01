# Gets Northstar from this repo and starts its installer. This is the install line in the README, pasted into PowerShell:
#   irm https://raw.githubusercontent.com/TheNeuroDev/Northstar-Studio/main/get.ps1 | iex
# With options (the installer's own are in scripts\install.ps1):
#   & ([scriptblock]::Create((irm https://raw.githubusercontent.com/TheNeuroDev/Northstar-Studio/main/get.ps1))) -Folder D:\Northstar -With clip
#   ... -Plan            only shows what the installer would do
#   ... -Version v0.1.0  that release (or a branch or commit) instead of the newest release; without any release: main
# What it does, in order: asks GitHub which version is newest, downloads that one commit over HTTPS, compares every file
# with the list GitHub keeps for the commit, puts the files in %LOCALAPPDATA%\Northstar\Setup (replacing what an earlier
# run put there, nothing else) and runs Install.cmd from it. That asks Windows for permission, puts in what Northstar's page
# needs and opens it, which takes seconds; then this window closes. Everything else is installed while you use the page.
# The bar moves with what has really arrived and been checked, never with a clock.
# What the check is worth: docs\INSTALL.md. It needs no Git, and it changes no Windows setting.
# It uses .NET instead of Expand-Archive and Get-FileHash, which Windows PowerShell can't load where scripts are switched
# off (the normal setting of a new Windows). Everything is inside a function, so half a download runs nothing.
param([string]$Version = '', [Parameter(ValueFromRemainingArguments = $true)][object[]]$Options = @())

function Get-Northstar([string]$Version, [object[]]$Options) {
    $ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'
    $repo = 'TheNeuroDev/Northstar-Studio'; $api = "https://api.github.com/repos/$repo"
    $base = "$env:LOCALAPPDATA\Northstar"; $dir = "$base\Setup"; $new = "$base\Setup-new"; $old = "$base\Setup-old"
    # Git's own fingerprint (SHA-1) of a file with these bytes, to compare with GitHub's list.
    function Get-BlobId([byte[]]$b) {
        $s = [Security.Cryptography.SHA1]::Create(); $h = [Text.Encoding]::ASCII.GetBytes("blob $($b.Length)`0")
        [void]$s.TransformBlock($h, 0, $h.Length, $h, 0); [void]$s.TransformFinalBlock($b, 0, $b.Length)
        return [BitConverter]::ToString($s.Hash).Replace('-', '').ToLower()
    }
    # One line that is written over, and gone when its work is done. (The same two are in scripts\start-install.ps1.)
    function Get-Bar([double]$part, [string]$text) { $n = [int][Math]::Floor(24 * [Math]::Max(0.0, [Math]::Min(1.0, $part))); return '[' + ([string][char]0x2588 * $n) + ([string][char]0x2591 * (24 - $n)) + "] $text" }
    function Show-Bar([string]$t) { if ($Host.Name -ne 'ConsoleHost' -or [Console]::IsOutputRedirected) { return }; $w = [Math]::Max(20, [Math]::Min(110, [Console]::WindowWidth - 1)); if ($t.Length -gt $w) { $t = $t.Substring(0, $w) }; Write-Host ("`r" + $t.PadRight($w) + $(if (-not $t) { "`r" })) -NoNewline }
    try {
        if ($env:OS -ne 'Windows_NT') { throw 'Northstar runs on Windows 10 or 11 only.' }

        Show-Bar (Get-Bar 0 'Asking GitHub for the version')
        # Which version: the newest release. No release yet (404) means main; any other trouble stops here.
        $name = $Version
        if (-not $name) {
            try { $name = [string](Invoke-RestMethod "$api/releases/latest").tag_name }
            catch { if ([int]$_.Exception.Response.StatusCode -ne 404) { throw }; $name = 'main' }
        }
        try { $sha = [string]@(Invoke-RestMethod "$api/commits?sha=$([uri]::EscapeDataString($name))&per_page=1")[0].sha }
        catch { if ([int]$_.Exception.Response.StatusCode -ne 404) { throw }; throw "There is no version `"$name`" of Northstar." }
        if ($sha -notmatch '^[0-9a-f]{40}$') { throw 'GitHub gave no answer that makes sense.' }

        Show-Bar ''
        Write-Host ''
        Write-Host "Northstar $name ($($sha.Substring(0, 7))), from github.com/$repo"
        Show-Bar (Get-Bar 0 'Downloading')
        foreach ($d in $new, $old) { if (Test-Path -LiteralPath $d) { Remove-Item -LiteralPath $d -Recurse -Force } }
        [void][IO.Directory]::CreateDirectory($new)
        $list = Invoke-RestMethod "$api/git/trees/$sha`?recursive=1"
        $want = @($list.tree | Where-Object { $_.type -eq 'blob' })
        # GitHub doesn't say how big the packed file is: about 45% of what it lists.
        $size = 0.45 * ($want | Measure-Object size -Sum).Sum; $at = 0; $buf = New-Object byte[] 65536
        $web = [Net.WebRequest]::Create("https://codeload.github.com/$repo/zip/$sha").GetResponse(); $in = $web.GetResponseStream(); $out = [IO.File]::Create("$new\northstar.zip")
        try { while ($n = $in.Read($buf, 0, $buf.Length)) { $out.Write($buf, 0, $n); $at += $n; Show-Bar (Get-Bar (0.7 * [Math]::Min(1.0, $at / [Math]::Max(1.0, $size))) ('Downloading: {0:0.0} MB' -f ($at / 1e6))) } } finally { $out.Dispose(); $web.Dispose() }
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        [IO.Compression.ZipFile]::ExtractToDirectory("$new\northstar.zip", "$new\files")
        $got = @([IO.Directory]::GetDirectories("$new\files"))[0]

        # Every file must be the one GitHub lists for this commit, and there must be no others.
        $latin = [Text.Encoding]::GetEncoding(28591)   # one byte = one character, so nothing else changes
        $done = 0
        $wrong = @(foreach ($f in $want) {
            if ($done++ % 20 -eq 0) { Show-Bar (Get-Bar (0.7 + 0.3 * $done / $want.Count) "Checking: $done of $($want.Count) files") }
            $p = Join-Path $got $f.path
            if (-not [IO.File]::Exists($p)) { $f.path; continue }
            $b = [IO.File]::ReadAllBytes($p)
            if ($f.path -eq 'desktop/VERSION') { if ($latin.GetString($b) -match '^([0-9a-f]{7,40})\b' -and $sha.StartsWith($Matches[1])) { continue } }   # GitHub writes the commit into this one
            if ((Get-BlobId $b) -eq $f.sha) { continue }
            if ((Get-BlobId $latin.GetBytes($latin.GetString($b).Replace("`r`n", "`n"))) -eq $f.sha) { continue }   # .cmd files are packed with Windows line endings
            $f.path
        })
        if ($list.truncated -or -not $want.Count -or $wrong.Count -or @([IO.Directory]::GetFiles($got, '*', 'AllDirectories')).Count -ne $want.Count) {
            throw "The download is not what GitHub lists for this version$(if ($wrong.Count) { " ($($wrong[0]))" }), so it was thrown away. Try again."
        }
        Show-Bar ''
        Write-Host "All $($want.Count) files match GitHub's list for this version."

        if (Test-Path -LiteralPath $dir) {
            try { [IO.Directory]::Move($dir, $old) } catch { throw "$dir is in use. Close the other Northstar installer window and try again." }
        }
        try { [IO.Directory]::Move($got, $dir) } catch { if (Test-Path -LiteralPath $old) { [IO.Directory]::Move($old, $dir) }; throw }
        foreach ($d in $new, $old) { Remove-Item -LiteralPath $d -Recurse -Force -ErrorAction SilentlyContinue }
    } catch {
        $e = $_.Exception; if ($e -is [Management.Automation.MethodInvocationException] -and $e.InnerException) { $e = $e.InnerException }; $why = $e.Message; Show-Bar ''
        if ([int]$e.Response.StatusCode -in 403, 429) { $why = 'GitHub has answered too many questions from your network. Try again in an hour.' }
        Remove-Item -LiteralPath $new -Recurse -Force -ErrorAction SilentlyContinue
        Write-Host "Nothing was installed or changed. $why" -ForegroundColor Yellow
        $global:LASTEXITCODE = 1
        return
    }

    # PowerShell 7 hands its own module folders on to Windows PowerShell, which then can't load its modules.
    $ErrorActionPreference = 'Continue'
    $modules = $env:PSModulePath; $env:PSModulePath = $null
    $o = @($Options | Where-Object { $null -ne $_ } | ForEach-Object { @($_) -join ',' })   # -With clip,code arrives as a list
    try { & "$dir\Install.cmd" @o } finally { $env:PSModulePath = $modules }
    # A window opened just for this closes by itself. One that was used for something else before stays.
    if (-not $LASTEXITCODE -and $o -notcontains '-Plan' -and -not @(Get-History).Count -and [Environment]::UserInteractive -and -not [Console]::IsInputRedirected -and $Host.Name -eq 'ConsoleHost') { [Environment]::Exit(0) }
}
Get-Northstar $Version $Options
