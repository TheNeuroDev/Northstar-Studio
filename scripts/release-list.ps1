# A release's list of files, signed with Northstar's own key. The install line (get.ps1) takes a release only when its list
# is signed with the key written in get.ps1, so a file that someone swapped on GitHub is refused. How a release is made:
# docs\RELEASING.md. The key is RSA 3072 with SHA-256, which every Windows PowerShell can check with nothing installed.
#
#   powershell -ExecutionPolicy Bypass -File scripts\release-list.ps1 key -Out <file>
#       Once, on the owner's own PC. The secret half goes to <file>: it becomes the repo's secret NORTHSTAR_RELEASE_KEY,
#       and a copy is kept away from the PC. The public half is printed as one line, for $Key in get.ps1.
#   ... make -Tag v1.0.0 -Commit <40 characters> -Files <file>,<file> -Out release.json
#       Writes the list and, beside it, release.json.sig. The secret half comes from $env:NORTHSTAR_RELEASE_KEY
#       (.github\workflows\release.yml does this when a release is published).
#   ... check -List release.json -Key <the public line> [-Tag v1.0.0 -Commit <...>] [-Files <file>,<file>]
#       What the install line checks: the signature, then the version, then each file given against the list.
param([Parameter(Position = 0)][ValidateSet('key', 'make', 'check')][string]$Do = 'check', [string]$Out = '', [string]$Tag = '', [string]$Commit = '', [string[]]$Files = @(), [string]$List = '', [string]$Key = '')
$ErrorActionPreference = 'Stop'
$Utf8 = New-Object Text.UTF8Encoding($false)
$Files = @($Files | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim() } | Where-Object { $_ })   # "a,b" arrives as one string through -File
$Sha = [Security.Cryptography.HashAlgorithmName]::SHA256; $Pad = [Security.Cryptography.RSASignaturePadding]::Pkcs1
function Stop-With($t) { Write-Output $t; exit 1 }
function Get-Sum([byte[]]$b) { $h = [Security.Cryptography.SHA256]::Create(); try { return [BitConverter]::ToString($h.ComputeHash($b)).Replace('-', '').ToLower() } finally { $h.Dispose() } }
# The same check as in get.ps1 (tests\release_list_test.ps1 runs both on the same lists).
function Test-Signed([byte[]]$bytes, [byte[]]$sig, [string]$key) {
    try {
        if (-not $key) { return $false }
        $p = New-Object Security.Cryptography.RSAParameters; $p.Modulus = [Convert]::FromBase64String($key); $p.Exponent = [byte[]](1, 0, 1)
        $rsa = try { New-Object Security.Cryptography.RSACng } catch { [Security.Cryptography.RSA]::Create() }
        try { $rsa.ImportParameters($p); return [bool]$rsa.VerifyData($bytes, $sig, [Security.Cryptography.HashAlgorithmName]::SHA256, [Security.Cryptography.RSASignaturePadding]::Pkcs1) } finally { $rsa.Dispose() }
    } catch { return $false }
}

switch ($Do) {
    'key' {
        if (-not $Out) { Stop-With 'Say where the secret half goes: -Out <file>.' }
        if (Test-Path -LiteralPath $Out) { Stop-With "$Out is already there. A key that signed a release must never be replaced by accident: move it away first if you mean to." }
        $rsa = New-Object Security.Cryptography.RSACryptoServiceProvider 3072
        try {
            $p = $rsa.ExportParameters($false)
            if ([Convert]::ToBase64String($p.Exponent) -ne 'AQAB') { Stop-With 'This PC made a key of an unusual kind. Nothing was written.' }
            [IO.File]::WriteAllText($Out, $rsa.ToXmlString($true), $Utf8)
            Write-Output "The secret half is in $Out. Whoever has it can sign a release as Northstar:"
            Write-Output '  1. Store its text as the repository secret NORTHSTAR_RELEASE_KEY (GitHub: Settings > Secrets and variables > Actions).'
            Write-Output '  2. Keep one copy away from this PC, then delete the file here.'
            Write-Output 'The public half, for $Key in get.ps1 (one line, safe to show anyone):'
            Write-Output ([Convert]::ToBase64String($p.Modulus))
        } finally { $rsa.Dispose() }
    }
    'make' {
        if ($Tag -notmatch '^v\d+\.\d+\.\d+[0-9A-Za-z.-]*$') { Stop-With "-Tag must be a version like v1.0.0, not '$Tag'." }
        if ($Commit -notmatch '^[0-9a-f]{40}$') { Stop-With '-Commit must be the full commit (40 characters).' }
        if (-not $Files.Count -or -not $Out) { Stop-With 'Name the files (-Files) and where the list goes (-Out).' }
        if (-not $env:NORTHSTAR_RELEASE_KEY) { Stop-With 'The key is missing: NORTHSTAR_RELEASE_KEY is empty. Nothing was written. (docs\RELEASING.md says how the key is made.)' }
        $rows = @(foreach ($f in $Files) {
            if (-not (Test-Path -LiteralPath $f -PathType Leaf)) { Stop-With "$f is not a file. Nothing was written." }
            $b = [IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $f).ProviderPath)
            [ordered]@{ name = (Split-Path -Leaf $f); bytes = $b.Length; sha256 = (Get-Sum $b) }
        })
        if (@($rows | ForEach-Object { $_.name.ToLower() } | Sort-Object -Unique).Count -ne $rows.Count) { Stop-With 'Two files have the same name. Nothing was written.' }
        $text = ([ordered]@{ northstar = 1; tag = $Tag; commit = $Commit; files = $rows } | ConvertTo-Json -Depth 5).Replace("`r`n", "`n") + "`n"
        $bytes = $Utf8.GetBytes($text)
        $rsa = New-Object Security.Cryptography.RSACryptoServiceProvider
        try {
            try { $rsa.FromXmlString($env:NORTHSTAR_RELEASE_KEY) } catch { Stop-With 'NORTHSTAR_RELEASE_KEY is not a key made by "release-list.ps1 key". Nothing was written.' }
            if ($rsa.PublicOnly) { Stop-With 'NORTHSTAR_RELEASE_KEY holds only the public half. Nothing was written.' }
            $sig = $rsa.SignData($bytes, $Sha, $Pad)
            $pub = [Convert]::ToBase64String($rsa.ExportParameters($false).Modulus)
        } finally { $rsa.Dispose() }
        if (-not (Test-Signed $bytes $sig $pub)) { Stop-With 'The signature that was just made does not check. Nothing was written.' }
        [IO.File]::WriteAllBytes($Out, $bytes); [IO.File]::WriteAllText("$Out.sig", [Convert]::ToBase64String($sig), $Utf8)
        Write-Output "$Out lists $($rows.Count) file$(if ($rows.Count -ne 1) { 's' }) of $Tag, and $Out.sig signs it."
    }
    'check' {
        if (-not $List -or -not (Test-Path -LiteralPath $List -PathType Leaf)) { Stop-With 'Name the list: -List release.json.' }
        $bytes = [IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $List).ProviderPath)
        $sig = try { [Convert]::FromBase64String([IO.File]::ReadAllText("$List.sig").Trim()) } catch { [byte[]]@() }
        if (-not (Test-Signed $bytes $sig $Key)) { Stop-With "$List is not signed with this key." }
        $l = try { $Utf8.GetString($bytes) | ConvertFrom-Json } catch { $null }
        if (-not $l -or ($Tag -and $l.tag -ne $Tag) -or ($Commit -and $l.commit -ne $Commit)) { Stop-With "$List is signed, but it is the list of another version ($($l.tag), $($l.commit))." }
        foreach ($f in $Files) {
            $row = @($l.files | Where-Object { $_.name -eq (Split-Path -Leaf $f) })[0]
            $b = if (Test-Path -LiteralPath $f -PathType Leaf) { [IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $f).ProviderPath) } else { $null }
            if (-not $row -or $null -eq $b -or $b.Length -ne $row.bytes -or (Get-Sum $b) -ne $row.sha256) { Stop-With "$(Split-Path -Leaf $f) is not the file this list names." }
        }
        Write-Output "$List is signed with this key: $($l.tag), $(@($l.files).Count) file$(if (@($l.files).Count -ne 1) { 's' })$(if ($Files.Count) { ", and the $($Files.Count) given match$(if ($Files.Count -eq 1) { 'es' })" })."
    }
}
exit 0
