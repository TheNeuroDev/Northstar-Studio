# Northstar: Syncthing state of the "northstar" mirror folder on this machine (read-only).
$h = @{ 'X-API-Key' = ([xml](Get-Content "$env:LOCALAPPDATA\Syncthing\config.xml")).configuration.gui.apikey }; $b = 'http://127.0.0.1:8384/rest'
foreach ($p in (Invoke-RestMethod "$b/system/connections" -Headers $h).connections.PSObject.Properties) {
    '{0} connected={1} addr={2} type={3}' -f $p.Name.Substring(0, 7), $p.Value.connected, $p.Value.address, $p.Value.type }
# Mirrors set up before the 2026-12-10 rename kept the folder id "lumen" (only its label changed), so fall back to it.
$ids = @((Invoke-RestMethod "$b/config/folders" -Headers $h).id)
$id = if ($ids -contains 'northstar') { 'northstar' } elseif ($ids -contains 'lumen') { 'lumen' } else { 'northstar' }
$f = Invoke-RestMethod "$b/db/status?folder=$id" -Headers $h
'state={0} local={1} files global={2} needFiles={3} needMB={4:N0} errors={5} pullErrors={6}' -f $f.state, $f.localFiles, $f.globalFiles, $f.needFiles, ($f.needBytes / 1MB), $f.errors, $f.pullErrors
