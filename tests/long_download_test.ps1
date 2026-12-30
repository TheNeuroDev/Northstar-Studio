# A model of several files is switched on however long the download takes: the real Tick-Tasks, Tick-ModelDownload and the
# three "last file is in" functions, with files that ended up to 45 minutes apart. Finished tasks used to be dropped after
# 30 minutes, so the count never came out. No desktop, no network:   powershell -File tests\long_download_test.ps1
$ErrorActionPreference = 'Stop'
$fails = 0
function Check($name, $ok) { if ($ok) { Write-Host "  ok   $name" } else { Write-Host "  FAIL $name"; $script:fails++ } }
$gw = Join-Path (Split-Path -Parent $PSScriptRoot) 'desktop\gw'
$fn = { param($file, [string[]]$names) $a = [Management.Automation.Language.Parser]::ParseFile((Resolve-Path (Join-Path $gw $file)), [ref]$null, [ref]$null); ($names | ForEach-Object { $n = $_; $f = $a.Find({ param($x) $x -is [Management.Automation.Language.FunctionDefinitionAst] -and $x.Name -eq $n }, $true); if ($f) { $f.Extent.Text } }) -join "`n" }
. ([scriptblock]::Create((& $fn 'tasks.ps1' 'Dl-GroupRuns', 'Tick-Tasks', 'Done-Task', 'Fail-Task')))
. ([scriptblock]::Create((& $fn 'models.ps1' 'Tick-ModelDownload', 'Use-FinishedModel', 'Model-Parts')))
. ([scriptblock]::Create((& $fn 'picker.ps1' 'Finish-PickerInstall')))
. ([scriptblock]::Create((& $fn 'picker-audio.ps1' 'Finish-AudioPick')))
function Log {}; function Notify {}; function Energy-Close {}; function Update-OcModels {}
function Set-LlmModel($role, $full) { [void]$script:On.Add("$role $([IO.Path]::GetFileName($full))") }
function Add-ImageProfile($key) { [void]$script:On.Add("image $key") }
function Use-AudioPick($p) { [void]$script:On.Add("audio $($p.label)") }
$dir = Join-Path ([IO.Path]::GetTempPath()) "northstar-long-dl-$PID"; New-Item -ItemType Directory -Force -Path $dir | Out-Null
$Tasks = @{}; $InstalledCache = @{}; $ModelCache = @{}; $PickerPending = @{}; $AudioPending = @{}
function Add-Dl($id, $leaf, $extra) {
    $t = @{ id = $id; kind = 'model'; kind2 = 'image'; status = 'running'; started = Get-Date; name = $leaf; full = (Join-Path $dir $leaf); sync = @{ total = 10; bytes = 1; stage = 'downloading' } }
    foreach ($k in $extra.Keys) { $t[$k] = $extra[$k] }; $Tasks[$id] = $t
}
function End-Dl($id) { $t = $Tasks[$id]; [IO.File]::WriteAllText($t.full, 'x'); [IO.File]::WriteAllText("$($t.full).done", ''); $t.sync.finished = $true }
function Later($min) { foreach ($t in @($Tasks.Values)) { if ($t.finished) { $t.finished = $t.finished.AddMinutes(-$min) } }; Tick-Tasks }   # that much time goes by
try {
    foreach ($c in @('Chat model', 'group', 'chat big-00001-of-00002.gguf'), @('picture model', 'picker', 'image pic'), @('voice model', 'apicker', 'audio Voice')) {
        $Tasks.Clear(); $script:On = New-Object Collections.ArrayList; $PickerPending['g1'] = @{ count = 3; key = 'pic'; label = 'Pic'; feature = 'image' }; $AudioPending['g1'] = @{ count = 3; feature = 'voice'; pick = @{ label = 'Voice' } }
        $more = @{ $c[1] = 'g1' }; if ($c[1] -eq 'group') { $more['use'] = @('chat'); $more['files'] = 3; $more['kind2'] = 'llm' }
        Add-Dl 'a' 'big-00002-of-00002.gguf' $more; Add-Dl 'c' 'vision.gguf' $more; Add-Dl 'other' 'other.gguf' @{}
        $more['main'] = $true; Add-Dl 'b' 'big-00001-of-00002.gguf' $more
        End-Dl 'a'; End-Dl 'other'; Tick-Tasks; Later 45; $early = $On.Count; End-Dl 'c'; Tick-Tasks; Later 45
        Check "$($c[0]): the last file still downloads after 90 minutes, nothing is switched on yet" (-not $early -and -not $On.Count -and $Tasks.ContainsKey('a'))
        Check "$($c[0]): a finished download of something else is still cleared" (-not $Tasks.ContainsKey('other'))
        End-Dl 'b'; Tick-Tasks
        Check "$($c[0]): switched on when the last file is in ($On)" ("$On" -eq $c[2])
        Later 31; Check "$($c[0]): then its finished downloads are cleared too" (-not $Tasks.Count)
    }
} finally { Remove-Item -LiteralPath $dir -Recurse -Force -ErrorAction SilentlyContinue }
if ($fails) { Write-Host "long_download_test: $fails failed"; exit 1 } else { Write-Host 'long_download_test: all passed'; exit 0 }
