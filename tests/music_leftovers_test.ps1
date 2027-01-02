# The music engine (ACE-Step) keeps a copy of every song and its words in files of its own, which nobody reads once the song is in
# Studio, and which stay when the song is deleted there. So: a fetched song's copy goes at once, the rest when the engine stops.
# Also what a Clip job that had to be ended leaves (the other endings: clip_private_test.py).
#   powershell -File tests\music_leftovers_test.ps1
# Runs the real functions out of the real scripts on made-up files. No engine is started or stopped.
$ErrorActionPreference = 'Stop'
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
$desk = Join-Path (Split-Path -Parent $PSScriptRoot) 'desktop'
function Load($file, $name) {
    $ast = [System.Management.Automation.Language.Parser]::ParseFile((Join-Path $desk $file), [ref]$null, [ref]$null)
    return $ast.Find({ param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $name }, $true).Extent.Text
}
$Root = Join-Path ([IO.Path]::GetTempPath()) "ns-songs-$([guid]::NewGuid().ToString('N').Substring(0, 8))"; $NorthstarRoot = $Root
$cache = "$Root/audio/ace-step/.cache/acestep"; $songs = "$cache/tmp/api_audio"
function Plant {
    foreach ($d in $songs, "$cache/local_redis", "$cache/triton") { New-Item -ItemType Directory -Force $d | Out-Null }
    foreach ($f in "$songs/one.mp3", "$songs/two.mp3", "$cache/local_redis/cache.db", "$cache/triton/kernel.bin") { [IO.File]::WriteAllText($f, 'la la la') }
}
try {
    . ([scriptblock]::Create((Load 'llm-config.ps1' 'Clear-MusicLeftovers')))
    . ([scriptblock]::Create((Load 'mode.ps1' 'Stop-Others')))
    . ([scriptblock]::Create((Load 'gw/tasks.ps1' 'Tick-Music')))
    function Stop-MagnitudeModel { }
    function Get-Engine($name) { @() }

    # What was there before this version is the owner's to delete: it is put aside, once, and never touched again.
    Plant
    Stop-Others 'llm'
    Check 'the first time, older songs and words are put aside whole, not deleted' ((Test-Path "$cache/before/tmp/api_audio/one.mp3") -and (Test-Path "$cache/before/tmp/api_audio/two.mp3") -and (Test-Path "$cache/before/local_redis/cache.db"))
    Check 'and no longer lie where the engine writes' (-not (Test-Path "$cache/tmp") -and -not (Test-Path "$cache/local_redis"))

    Plant
    Stop-Others 'music'
    Check 'while the music engine stays, its files stay' ((Test-Path "$songs/one.mp3") -and (Test-Path "$cache/local_redis/cache.db"))
    Stop-Others 'llm'
    Check 'once it is stopped, no song and no words are left' (-not (Test-Path "$cache/tmp") -and -not (Test-Path "$cache/local_redis"))
    Check 'what makes its next start quick stays' (Test-Path "$cache/triton/kernel.bin")
    Check 'and what was put aside stays' ((Test-Path "$cache/before/tmp/api_audio/two.mp3") -and (Test-Path "$cache/before/local_redis/cache.db"))

    # Something holds one of them open the first time: nothing may be taken for new and deleted later.
    Remove-Item -Recurse -Force "$cache/before", "$Root/logs"
    Plant
    & { function Move-Item { throw 'in use' }; Stop-Others 'llm' }
    Check 'when they can''t be put aside, they stay where they are' ((Test-Path "$songs/one.mp3") -and (Test-Path "$cache/local_redis/cache.db"))
    Stop-Others 'llm'
    Check 'and are put aside the next time' ((Test-Path "$cache/before/tmp/api_audio/one.mp3") -and (Test-Path "$cache/before/local_redis/cache.db"))

    # A song that is ready: the gateway has just got its bytes.
    Plant
    $Music = 'http://127.0.0.1:8001'; $script:saved = $null
    function Save-Bytes($b, $p, $e) { "2027-01/$p.$e" }
    function NewId($p) { "${p}_1" }
    function NowMs { 1 }
    function Add-Entry($e) { $e }
    function Done-Task($t, $e) { $script:saved = $e }
    function Fail-Task($t, $m) { $script:saved = $m }
    function Song($url) {
        Add-Type -AssemblyName System.Net.Http
        $r = New-Object Net.Http.HttpResponseMessage; $r.Content = New-Object Net.Http.ByteArrayContent (, [byte[]](1, 2, 3))
        return @{ stage = 'downloading'; nextPoll = [DateTime]::MinValue; started = Get-Date; prompt = 'a song'; lyrics = 'la la la'; duration = 30
            http = @{ IsCompleted = $true; Result = $r }; result = @{ metas = @{}; prompt = 'a song'; lyrics = 'la la la' }; audioUrl = $url }
    }
    Tick-Music (Song "/v1/audio?path=$([Uri]::EscapeDataString("$songs/one.mp3"))")
    Check 'the song is in Studio, with its words' ($script:saved.lyrics -eq 'la la la' -and $script:saved.bytes -eq 3)
    Check 'the engine''s own copy of it is gone' (-not (Test-Path "$songs/one.mp3"))
    Check 'and only that one' (Test-Path "$songs/two.mp3")
    $other = "$Root/two.mp3"; [IO.File]::WriteAllText($other, 'not a song of the engine')
    Tick-Music (Song "/v1/audio?path=$([Uri]::EscapeDataString($other))")
    Check 'a file anywhere else is never touched' (Test-Path $other)

    # Clip: a job that had to be ended leaves its database behind, still open until then. The gateway removes it once the job is over.
    . ([scriptblock]::Create((Load 'gw/clip.ps1' 'Clip-DropLeftovers')))
    function Log($m) { }
    $ClipDir = "$Root/clip"; $db = "$ClipDir/home/work/records-1/autoclip.db"; $t = @{ id = 'clip_1'; started = Get-Date; proc = @{ HasExited = $false } }
    New-Item -ItemType Directory -Force (Split-Path -Parent $db) | Out-Null; [IO.File]::WriteAllText($db, 'titles')
    Clip-DropLeftovers $t
    Check 'while a Clip job runs, its database stays' (Test-Path $db)
    $t.proc.HasExited = $true; Clip-DropLeftovers $t
    Check 'a Clip job that had to be ended keeps no database either' (-not (Test-Path (Split-Path -Parent $db)))
} finally { Remove-Item -Recurse -Force $Root -ErrorAction SilentlyContinue }
if ($fails) { Write-Host "music_leftovers_test: $fails failed"; exit 1 } else { Write-Host 'music_leftovers_test: all passed'; exit 0 }
