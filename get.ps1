# Gets Northstar from this repo and starts its installer. This is the install line in the README, pasted into PowerShell:
#   irm https://raw.githubusercontent.com/TheNeuroDev/Northstar-Studio/main/get.ps1 | iex
# With options (the installer's own are in scripts\install.ps1):
#   & ([scriptblock]::Create((irm https://raw.githubusercontent.com/TheNeuroDev/Northstar-Studio/main/get.ps1))) -Folder D:\Northstar -Skip clip
#   ... -Plan            only shows what the installer would do
#   ... -Version v0.1.0  that release (or a branch or commit) instead of the newest release; without any release: main
# What it does, in order: asks GitHub which version is newest, downloads that one commit over HTTPS, compares every file
# with the list GitHub keeps for the commit, puts the files in %LOCALAPPDATA%\Northstar\Setup (replacing what an earlier
# run put there, nothing else) and runs Install.cmd from it. That asks Windows for permission, puts in what Northstar's page
# needs and opens it, which takes seconds; then this window closes. Everything else is installed while you use the page.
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
    try {
        if ($env:OS -ne 'Windows_NT') { throw 'Northstar runs on Windows 10 or 11 only.' }

        # Which version: the newest release. No release yet (404) means main; any other trouble stops here.
        $name = $Version
        if (-not $name) {
            try { $name = [string](Invoke-RestMethod "$api/releases/latest").tag_name }
            catch { if ([int]$_.Exception.Response.StatusCode -ne 404) { throw }; $name = 'main' }
        }
        try { $sha = [string]@(Invoke-RestMethod "$api/commits?sha=$([uri]::EscapeDataString($name))&per_page=1")[0].sha }
        catch { if ([int]$_.Exception.Response.StatusCode -ne 404) { throw }; throw "There is no version `"$name`" of Northstar." }
        if ($sha -notmatch '^[0-9a-f]{40}$') { throw 'GitHub gave no answer that makes sense.' }

        Write-Host ''
        Write-Host "Northstar $name ($($sha.Substring(0, 7))), from github.com/$repo"
        Write-Host "  1. Its files (about 3 MB) go to $dir"
        Write-Host '  2. Windows asks for permission: click Yes. (An account without administrator rights needs an administrator''s password.)'
        Write-Host '  3. Northstar opens in your browser, and you are done here. The rest (about 12 GB the first time) is installed while'
        Write-Host '     you use it, without a window. The page shows how far it is and lets you leave parts out. Code gets a Windows account for its agent.'
        Write-Host '  Is Northstar here already? Then its program is updated. Your settings, chats, creations and models stay.'
        Write-Host ''

        foreach ($d in $new, $old) { if (Test-Path -LiteralPath $d) { Remove-Item -LiteralPath $d -Recurse -Force } }
        [void][IO.Directory]::CreateDirectory($new)
        Invoke-WebRequest -UseBasicParsing "https://codeload.github.com/$repo/zip/$sha" -OutFile "$new\northstar.zip"
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        [IO.Compression.ZipFile]::ExtractToDirectory("$new\northstar.zip", "$new\files")
        $got = @([IO.Directory]::GetDirectories("$new\files"))[0]

        # Every file must be the one GitHub lists for this commit, and there must be no others.
        $list = Invoke-RestMethod "$api/git/trees/$sha`?recursive=1"
        $want = @($list.tree | Where-Object { $_.type -eq 'blob' })
        $latin = [Text.Encoding]::GetEncoding(28591)   # one byte = one character, so nothing else changes
        $wrong = @(foreach ($f in $want) {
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
        Write-Host "All $($want.Count) files match GitHub's list for this version."

        if (Test-Path -LiteralPath $dir) {
            try { [IO.Directory]::Move($dir, $old) } catch { throw "$dir is in use. Close the other Northstar installer window and try again." }
        }
        try { [IO.Directory]::Move($got, $dir) } catch { if (Test-Path -LiteralPath $old) { [IO.Directory]::Move($old, $dir) }; throw }
        foreach ($d in $new, $old) { Remove-Item -LiteralPath $d -Recurse -Force -ErrorAction SilentlyContinue }
    } catch {
        $why = $_.Exception.Message
        if ([int]$_.Exception.Response.StatusCode -in 403, 429) { $why = 'GitHub has answered too many questions from your network. Try again in an hour.' }
        Remove-Item -LiteralPath $new -Recurse -Force -ErrorAction SilentlyContinue
        Write-Host "Nothing was installed or changed. $why" -ForegroundColor Yellow
        $global:LASTEXITCODE = 1
        return
    }

    # PowerShell 7 hands its own module folders on to Windows PowerShell, which then can't load its modules.
    $ErrorActionPreference = 'Continue'
    $modules = $env:PSModulePath; $env:PSModulePath = $null
    $o = @($Options | Where-Object { $null -ne $_ } | ForEach-Object { @($_) -join ',' })   # -Skip clip,code arrives as a list
    try { & "$dir\Install.cmd" @o } finally { $env:PSModulePath = $modules }
    # A window opened just for this closes by itself. One that was used for something else before stays.
    if (-not $LASTEXITCODE -and $o -notcontains '-Plan' -and -not @(Get-History).Count -and [Environment]::UserInteractive -and -not [Console]::IsInputRedirected -and $Host.Name -eq 'ConsoleHost') { [Environment]::Exit(0) }
}
Get-Northstar $Version $Options
