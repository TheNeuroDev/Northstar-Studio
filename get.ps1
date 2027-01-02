# Gets Northstar from this repo and starts its installer. This is the install line in the README, pasted into PowerShell:
#   irm https://raw.githubusercontent.com/TheNeuroDev/Northstar-Studio/main/get.ps1 | iex
# With options (the installer's own are in scripts\install.ps1):
#   & ([scriptblock]::Create((irm https://raw.githubusercontent.com/TheNeuroDev/Northstar-Studio/main/get.ps1))) -Folder D:\Northstar -With clip
#   ... -Plan            only shows what the installer would do
#   ... -Version v0.1.0  that release (or a branch or commit) instead of the newest release; without any release: main
# What it does, in order: asks GitHub which version is newest, downloads that one commit over HTTPS, compares every file
# with the list of that commit (files.sha256, fetched apart from the download; only what runs on a PC is in either), puts the files in %LOCALAPPDATA%\Northstar\Setup (replacing what an earlier
# run put there, nothing else) and runs Install.cmd from it. That asks Windows for permission, puts in what Northstar's page
# needs and opens it, which takes seconds; then this window closes. Everything else is installed while you use the page.
# A release also has a list of its files, signed with Northstar's own key ($Signer below, scripts\release-list.ps1). With a
# key written there, a release is used only when its list is signed with that key and names this very version; its program
# (northstar.exe) is compared with the list and put beside Install.cmd, and the installer lets it place Northstar's files.
# A branch or a commit asked for with -Version is no release and has no list.
# GitHub's API answers only so many questions an hour for everyone behind one internet address, so none of this needs it. It
# is asked only for a version that has no such list, or whose list doesn't fit; without its answer nothing is installed then.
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
    # The fingerprint of a file with these bytes: SHA-256 as in files.sha256, or git's own (SHA-1) as in GitHub's API.
    function Get-Id([byte[]]$b, [bool]$git) {
        $s = if ($git) { [Security.Cryptography.SHA1]::Create() } else { [Security.Cryptography.SHA256]::Create() }
        $h = [Text.Encoding]::ASCII.GetBytes($(if ($git) { "blob $($b.Length)`0" } else { '' }))
        [void]$s.TransformBlock($h, 0, $h.Length, $h, 0); [void]$s.TransformFinalBlock($b, 0, $b.Length)
        return [BitConverter]::ToString($s.Hash).Replace('-', '').ToLower()
    }
    # A text from GitHub, $null when there is no such thing.
    function Get-Text([string]$url) {
        $c = New-Object Net.WebClient; $c.Encoding = [Text.Encoding]::UTF8
        try { return $c.DownloadString($url) } catch { if ([int]$_.Exception.GetBaseException().Response.StatusCode -eq 404) { return $null }; throw } finally { $c.Dispose() }
    }
    # A file of a release, as it is, $null when the release doesn't have it.
    function Get-Bytes([string]$url) {
        $c = New-Object Net.WebClient
        try { return , $c.DownloadData($url) } catch { if ([int]$_.Exception.GetBaseException().Response.StatusCode -eq 404) { return $null }; throw } finally { $c.Dispose() }
    }
    # An answer of GitHub's API, $null when it refuses or can't answer now.
    function Ask([string]$url) {
        try { return Invoke-RestMethod $url -TimeoutSec 20 } catch { $c = [int]$_.Exception.Response.StatusCode; if ($c -in 0, 403, 429 -or $c -ge 500) { return $null }; throw }
    }
    # The first file in $got that isn't the one in $want (path = fingerprint), is missing or is one too many. '' = all are right.
    function Find-Wrong([string]$got, [hashtable]$want, [bool]$git, [string]$sha) {
        $latin = [Text.Encoding]::GetEncoding(28591); $done = 0   # one byte = one character, so nothing else changes
        foreach ($p in [IO.Directory]::GetFiles($got, '*', 'AllDirectories')) {
            if ($done++ % 20 -eq 0) { Show-Bar (Get-Bar (0.7 + 0.3 * $done / $want.Count) "Checking: $done of $($want.Count) files") }
            $f = $p.Substring($got.Length + 1).Replace('\', '/'); $id = $want[$f]; if (-not $id) { return $f }
            $b = try { [IO.File]::ReadAllBytes($p) } catch { throw (Get-Denied $f $_) }; $t = $latin.GetString($b)
            if ($f -eq 'desktop/VERSION' -and $t -match '^([0-9a-f]{7,40})[\w ,:/.>-]*\s*$' -and $sha.StartsWith($Matches[1])) { continue }   # GitHub writes the commit into this one
            # .cmd files are packed with Windows line endings.
            if ((Get-Id $b $git) -ne $id -and (Get-Id $latin.GetBytes($t.Replace("`r`n", "`n")) $git) -ne $id) { return $f }
        }
        foreach ($f in $want.Keys) { if (-not [IO.File]::Exists("$got\$f")) { return "$f is missing" } }; return ''
    }
    # What to say when a file can't be written or read. Refused (5), or called a virus (225, 226): said in plain words, with its name.
    function Get-Denied([string]$file, $err) {
        $e = $err.Exception.GetBaseException(); if (($e.HResult -band 0xFFFF) -notin 5, 225, 226) { return $e }
        return "This PC blocked one of Northstar's files: $file. Most likely that was your antivirus: its messages say why."
    }
    # One line that is written over, and gone when its work is done. (The same two are in scripts\start-install.ps1.)
    function Get-Bar([double]$part, [string]$text) { $n = [int][Math]::Floor(24 * [Math]::Max(0.0, [Math]::Min(1.0, $part))); return '[' + ([string][char]0x2588 * $n) + ([string][char]0x2591 * (24 - $n)) + "] $text" }
    function Show-Bar([string]$t) { if ($Host.Name -ne 'ConsoleHost' -or [Console]::IsOutputRedirected) { return }; $w = [Math]::Max(20, [Math]::Min(110, [Console]::WindowWidth - 1)); if ($t.Length -gt $w) { $t = $t.Substring(0, $w) }; Write-Host ("`r" + $t.PadRight($w) + $(if (-not $t) { "`r" })) -NoNewline }
    try {
        if ($env:OS -ne 'Windows_NT') { throw 'Northstar runs on Windows 10 or 11 only.' }

        Show-Bar (Get-Bar 0 'Asking GitHub for the version')
        # Which version: the newest release, where GitHub's page for it leads. It leads to the list when there is none yet: main.
        $name = $Version
        if (-not $name) {
            $q = [Net.WebRequest]::Create("https://github.com/$repo/releases/latest"); $q.Method = 'HEAD'; $q.AllowAutoRedirect = $false
            $a = $q.GetResponse(); $to = [string]$a.Headers['Location']; $a.Dispose()
            $name = if ($to -match '/releases/tag/([^/?#]+)$') { [uri]::UnescapeDataString($Matches[1]) } elseif ($to -match '/releases/?$') { 'main' } else { throw 'GitHub gave no answer that makes sense.' }
        }
        # Its commit: git's own list of branches and tags. (The one with ^{} is the commit a signed tag stands for.)
        $none = "There is no version `"$name`" of Northstar."
        $sha = if ($name -match '^[0-9a-f]{40}$') { $name } else {
            $m = [regex]::Matches([string](Get-Text "https://github.com/$repo/info/refs?service=git-upload-pack"), "(?m)([0-9a-f]{40}) refs/(?:heads|tags)/$([regex]::Escape($name))(\^\{\})?`$")
            [string]@($m | Sort-Object { $_.Groups[2].Length } -Descending | ForEach-Object { $_.Groups[1].Value })[0]
        }
        if (-not $sha -and $name -match '^[0-9a-f]{7,39}$') {   # the first letters of a commit: only the API knows
            try { $a = Ask "$api/commits/$name" } catch { throw $none }
            if (-not $a) { throw 'GitHub has answered too many questions from your network. Give the whole commit, or try again in an hour.' }; $sha = [string]$a.sha
        }
        if ($sha -notmatch '^[0-9a-f]{40}$') { throw $none }

        Show-Bar ''
        Write-Host ''
        Write-Host "Northstar $name ($($sha.Substring(0, 7))), from github.com/$repo"
        Show-Bar (Get-Bar 0 'Downloading')
        [void][IO.Directory]::CreateDirectory($base)
        foreach ($d in @([IO.Directory]::GetDirectories($base, 'Setup-new*')) + $old) { if (Test-Path -LiteralPath $d) { Remove-Item -LiteralPath $d -Recurse -Force -ErrorAction SilentlyContinue } }
        if (Test-Path -LiteralPath $new) { $new += "-$([DateTime]::Now.Ticks)" }   # an antivirus still holds what it blocked there
        [void][IO.Directory]::CreateDirectory($new)

        # A release: its list of files has to be signed with Northstar's key, and be the list of exactly this version. The newest
        # release is one, and so is every name like v1.0.0: no such name is ever taken without its signed list.
        $program = $null; $of = "https://github.com/$repo/releases/download/$([uri]::EscapeDataString($name))"
        if ($Signer -and (-not $Version -and $name -ne 'main' -or $name -match '^v\d+\.\d+\.\d+')) {
            $signed = Get-Bytes "$of/release.json"; $sig = Get-Bytes "$of/release.json.sig"
            if (-not $signed -or -not $sig) { throw "Release $name has no signed list of its files, so nothing of it was used." }
            $sig = try { [Convert]::FromBase64String([Text.Encoding]::ASCII.GetString($sig).Trim()) } catch { [byte[]]@() }
            if (-not (Test-Signed $signed $sig $Signer)) { throw "The list of release $name is not signed with Northstar's key, so nothing of it was used." }
            $l = try { (New-Object Text.UTF8Encoding($false)).GetString($signed) | ConvertFrom-Json } catch { $null }
            if (-not $l -or [string]$l.tag -ne $name -or [string]$l.commit -ne $sha) { throw "The signed list is the list of another version ($([string]$l.tag)), so nothing of it was used." }
            Show-Bar ''; Write-Host "The list of release $name is signed with Northstar's key."; Show-Bar (Get-Bar 0 'Downloading')
            $program = @($l.files | Where-Object { $_.name -eq 'northstar-windows-x64.exe' })[0]
        }

        # GitHub doesn't say how big the packed file is: about 1.2 MB.
        $at = 0; $buf = New-Object byte[] 65536
        try { $web = [Net.WebRequest]::Create("https://codeload.github.com/$repo/zip/$sha").GetResponse() }
        catch { if ([int]$_.Exception.GetBaseException().Response.StatusCode -eq 404) { throw $none }; throw }
        $in = $web.GetResponseStream(); $out = [IO.File]::Create("$new\northstar.zip")
        try { while ($n = $in.Read($buf, 0, $buf.Length)) { $out.Write($buf, 0, $n); $at += $n; Show-Bar (Get-Bar (0.7 * [Math]::Min(1.0, $at / 1.2e6)) ('Downloading: {0:0.0} MB' -f ($at / 1e6))) } } finally { $out.Dispose(); $web.Dispose() }
        # GitHub writes the commit at the end of the file.
        $b = [IO.File]::ReadAllBytes("$new\northstar.zip"); $id = [Text.Encoding]::ASCII.GetString($b, [Math]::Max(0, $b.Length - 40), [Math]::Min(40, $b.Length))
        if ($id -ne $sha) { throw 'The download did not arrive whole, or is another version, so it was thrown away. Try again.' }
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $zip = [IO.Compression.ZipFile]::OpenRead("$new\northstar.zip"); $had = @{}
        try {
            foreach ($z in $zip.Entries) {
                if ($z.FullName.EndsWith('/')) { continue }; if ($z.FullName -match '(^|/)\.\.(/|$)|[:\\]') { throw 'The download is not one of GitHub''s, so it was thrown away.' }
                $p = "$new\files\$($z.FullName.Replace('/', '\'))"
                try { [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($p)); [IO.Compression.ZipFileExtensions]::ExtractToFile($z, $p) } catch { throw (Get-Denied ($z.FullName -replace '^[^/]+/') $_) }
                $had[($z.FullName -replace '^[^/]+/')] = $true
            }
        } finally { $zip.Dispose() }
        $got = @([IO.Directory]::GetDirectories("$new\files"))[0]

        # Every file must be the one this commit's list names, and there must be no others. The list comes from another address
        # than the download, and has to be the one in it. A version from before there was one has only GitHub's own list, and
        # so has one whose list was forgotten in a change.
        $wrong = 'no list'; $want = @{}; $text = Get-Text "https://raw.githubusercontent.com/$repo/$sha/files.sha256"
        foreach ($l in "$text".Split("`n")) { if ($l -match '^([0-9a-f]{64})  (.+)$') { $want[$Matches[2]] = $Matches[1] } }
        if ($want.Count) { $want['files.sha256'] = Get-Id ([Text.Encoding]::UTF8.GetBytes($text)) $false; $wrong = Find-Wrong $got $want $false $sha }
        if ($wrong) {
            $runs = '^(desktop/|scripts/(start-)?install\.ps1$|(Uni|I)nstall\.cmd$)'   # GitHub's own list has what isn't packed too: only these must be there
            $list = Ask "$api/git/trees/$sha`?recursive=1"
            if ($list -and -not $list.truncated) { $want = @{}; foreach ($f in $list.tree) { if ($f.type -eq 'blob' -and ($f.path -match $runs -or [IO.File]::Exists("$got\$($f.path)"))) { $want[[string]$f.path] = [string]$f.sha } }; $wrong = Find-Wrong $got $want $true $sha }
            elseif ($wrong -eq 'no list') { throw 'GitHub is too busy to list this version''s files, so they can''t be checked. Try again in an hour.' }
        }
        if ($wrong -match '^(.+) is missing$' -and $had[$Matches[1]]) { throw "One of Northstar's files is gone right after it arrived: $($Matches[1]). Most likely that was your antivirus: its messages say why." }
        if ($wrong) { throw "The download is not what GitHub lists for this version ($wrong), so it was thrown away. Try again." }
        Show-Bar ''
        Write-Host "All $($want.Count) files match GitHub's list for this version."

        # The release's program, compared with the signed list. The installer finds it beside Install.cmd.
        if ($program) {
            $b = Get-Bytes "$of/northstar-windows-x64.exe"
            if (-not $b) { throw "Release $name lacks the program its signed list names, so nothing of it was used." }
            if ($b.Length -ne [long]$program.bytes -or (Get-Id $b $false) -ne [string]$program.sha256) { throw 'The program is not the file the signed list names, so everything was thrown away. Try again.' }
            try { [IO.File]::WriteAllBytes("$got\northstar.exe", $b) } catch { throw (Get-Denied 'northstar.exe' $_) }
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
