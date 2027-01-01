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
# A release also has a list of its files, signed with Northstar's own key ($Signer below, scripts\release-list.ps1). With a
# key written there, a release is used only when its list is signed with that key and names this very version; its program
# (northstar.exe) is compared with the list and put beside Install.cmd, and the installer lets it place Northstar's files.
# A branch or a commit asked for with -Version is no release and has no list.
# The bar moves with what has really arrived and been checked, never with a clock.
# What the checks are worth: docs\INSTALL.md. It needs no Git, and it changes no Windows setting.
# It uses .NET instead of Expand-Archive and Get-FileHash, which Windows PowerShell can't load where scripts are switched
# off (the normal setting of a new Windows). Everything is inside a function, so half a download runs nothing.
param([string]$Version = '', [Parameter(ValueFromRemainingArguments = $true)][object[]]$Options = @())

function Get-Northstar([string]$Version, [object[]]$Options) {
    $ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'
    $repo = 'TheNeuroDev/Northstar-Studio'; $api = "https://api.github.com/repos/$repo"
    $base = "$env:LOCALAPPDATA\Northstar"; $dir = "$base\Setup"; $new = "$base\Setup-new"; $old = "$base\Setup-old"
    # The public half of the key that signs every release's list of files. Empty: no key was made yet, and no list is asked for.
    $Signer = ''
    # Is $sig the signature over $bytes, made with the secret half of $key? (The same check: scripts\release-list.ps1.)
    function Test-Signed([byte[]]$bytes, [byte[]]$sig, [string]$key) {
        try {
            if (-not $key) { return $false }
            $p = New-Object Security.Cryptography.RSAParameters; $p.Modulus = [Convert]::FromBase64String($key); $p.Exponent = [byte[]](1, 0, 1)
            $rsa = try { New-Object Security.Cryptography.RSACng } catch { [Security.Cryptography.RSA]::Create() }
            try { $rsa.ImportParameters($p); return [bool]$rsa.VerifyData($bytes, $sig, [Security.Cryptography.HashAlgorithmName]::SHA256, [Security.Cryptography.RSASignaturePadding]::Pkcs1) } finally { $rsa.Dispose() }
        } catch { return $false }
    }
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
        $name = $Version; $rel = $null
        if (-not $name) {
            try { $rel = Invoke-RestMethod "$api/releases/latest"; $name = [string]$rel.tag_name }
            catch { if ([int]$_.Exception.Response.StatusCode -ne 404) { throw }; $name = 'main' }
        } elseif ($Signer) {   # a release that was asked for by its name has a list too. A branch or a commit is no release (404)
            try { $rel = Invoke-RestMethod "$api/releases/tags/$([uri]::EscapeDataString($name))" } catch { if ([int]$_.Exception.Response.StatusCode -ne 404) { throw } }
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

        # A release: its list of files has to be signed with Northstar's key, and be the list of exactly this version.
        $program = $null; $have = @{}
        if ($Signer -and $rel) {
            foreach ($a in @($rel.assets)) { $have[[string]$a.name] = [string]$a.browser_download_url }
            if (-not $have['release.json'] -or -not $have['release.json.sig']) { throw "Release $name has no signed list of its files, so nothing of it was used." }
            Invoke-WebRequest -UseBasicParsing $have['release.json'] -OutFile "$new\release.json"
            Invoke-WebRequest -UseBasicParsing $have['release.json.sig'] -OutFile "$new\release.json.sig"
            $signed = [IO.File]::ReadAllBytes("$new\release.json")
            $sig = try { [Convert]::FromBase64String([IO.File]::ReadAllText("$new\release.json.sig").Trim()) } catch { [byte[]]@() }
            if (-not (Test-Signed $signed $sig $Signer)) { throw "The list of release $name is not signed with Northstar's key, so nothing of it was used." }
            $l = try { (New-Object Text.UTF8Encoding($false)).GetString($signed) | ConvertFrom-Json } catch { $null }
            if (-not $l -or [string]$l.tag -ne $name -or [string]$l.commit -ne $sha) { throw "The signed list is the list of another version ($([string]$l.tag)), so nothing of it was used." }
            Show-Bar ''; Write-Host "The list of release $name is signed with Northstar's key."; Show-Bar (Get-Bar 0 'Downloading')
            $program = @($l.files | Where-Object { $_.name -eq 'northstar-windows-x64.exe' })[0]
            if ($program -and -not $have[[string]$program.name]) { throw "Release $name lacks the program its signed list names, so nothing of it was used." }
        }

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

        # The release's program, compared with the signed list. The installer finds it beside Install.cmd.
        if ($program) {
            Invoke-WebRequest -UseBasicParsing $have[[string]$program.name] -OutFile "$got\northstar.exe"
            $b = [IO.File]::ReadAllBytes("$got\northstar.exe"); $h = [Security.Cryptography.SHA256]::Create()
            if ($b.Length -ne [long]$program.bytes -or [BitConverter]::ToString($h.ComputeHash($b)).Replace('-', '').ToLower() -ne [string]$program.sha256) {
                throw 'The program is not the file the signed list names, so everything was thrown away. Try again.'
            }
            Write-Host 'Its program (northstar.exe) is the file the signed list names.'
        }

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
