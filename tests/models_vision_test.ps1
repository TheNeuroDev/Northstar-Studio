# Vision projector files (desktop\llm-config.ps1, gw\models.ps1): Test-VisionFile recognises a projector by name (*mmproj*) or by a
# GGUF header architecture of 'clip' (so a "(Vision)"-named file counts), Model-List flags them, and Set-LlmModel
# attaches the projector that belongs to a model - and never borrows another model's projector.
# No desktop, no GPU: fake GGUF headers in a temp folder.   powershell -File tests\models_vision_test.ps1
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Web.Extensions
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
$tmp = Join-Path $env:TEMP "ns-vision-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
$models = Join-Path $tmp 'models'; $cfgDir = Join-Path $tmp 'config'
New-Item -ItemType Directory $models | Out-Null; New-Item -ItemType Directory $cfgDir | Out-Null

# A minimal GGUF whose general.architecture is $arch: Gguf-Arch reads the magic, version, tensor count, key count,
# then the first key/value pair, so this is all a projector or model file needs for the tests.
function New-Gguf($path, $arch) {
    $ms = New-Object IO.MemoryStream; $w = New-Object IO.BinaryWriter $ms
    $w.Write([Text.Encoding]::ASCII.GetBytes('GGUF')); $w.Write([uint32]3); $w.Write([uint64]0); $w.Write([uint64]1)
    $key = [Text.Encoding]::UTF8.GetBytes('general.architecture'); $w.Write([uint64]$key.Length); $w.Write($key)
    $w.Write([uint32]8); $val = [Text.Encoding]::UTF8.GetBytes($arch); $w.Write([uint64]$val.Length); $w.Write($val)
    $w.Flush(); [IO.File]::WriteAllBytes($path, $ms.ToArray()); $w.Dispose(); $ms.Dispose()
}
# The files this test needs: a 2-part model with a "(Vision)" projector, a second model with no projector, and an
# mmproj-named projector. Part 2 of the split is there so Model-Parts sees the whole model.
$modelA = Join-Path $models 'ExampleChatModel-00001-of-00002.gguf'
$modelB = Join-Path $models 'ExampleChatModel-00002-of-00002.gguf'
$modelV = Join-Path $models 'ExampleChatModel (Vision).gguf'
$otherA = Join-Path $models 'ExampleChat-00001-of-00002.gguf'
$mm = Join-Path $models 'mmproj-F16.gguf'
New-Gguf $modelA 'examplearch'; New-Gguf $modelB 'examplearch'; New-Gguf $modelV 'clip'; New-Gguf $otherA 'examplearch'; New-Gguf $mm 'clip'
# Outside the models folder: a *mmproj*-named file whose header is NOT clip (proves the name branch on its own), and
# a non-GGUF file (must never count).
$nameOnly = Join-Path $tmp 'some-mmproj.gguf'; New-Gguf $nameOnly 'llama'
$txt = Join-Path $tmp 'notes.txt'; [IO.File]::WriteAllText($txt, 'not a model')

# What gateway.ps1 gives the module (llm-config.ps1 first for Get-LlmCfg/Read-LlmFile, then point it at the temp folders).
. (Join-Path (Split-Path -Parent $PSScriptRoot) 'desktop\llm-config.ps1')
$LlmCfgDir = $cfgDir; $LlmModels = $models; $Root = $tmp; $NorthstarRoot = $tmp
$Utf8 = New-Object Text.UTF8Encoding($false); $ModelCache = @{ at = [DateTime]::MinValue; value = $null }
function Log($m) {}
. (Join-Path (Split-Path -Parent $PSScriptRoot) 'desktop\gw\models.ps1')
function Update-OcModels {}   # would start mode.ps1

try {
    # Test-VisionFile: the two ways a file is recognised, and what is never a projector.
    Check 'a "(Vision)"-named file with a clip header is a projector' (Test-VisionFile $modelV)
    Check 'an mmproj-named clip file is a projector' (Test-VisionFile $mm)
    Check 'a *mmproj* name counts even without a clip header' (Test-VisionFile $nameOnly)
    Check 'a model file (examplearch header) is not a projector' (-not (Test-VisionFile $modelA))
    Check 'the other model file is not a projector' (-not (Test-VisionFile $otherA))
    Check 'a non-GGUF file is not a projector' (-not (Test-VisionFile $txt))

    # Model-List flags projectors so the page groups them under their model and hides their Use buttons.
    # It returns its array as one unit (return ,$array, so the JSON writer never sees pipeline-wrapped items), so
    # assign it directly - the same way the gateway does - not inside @(...), which would collect that one array.
    $list = Model-List 'llm'; $byName = @{}; foreach ($f in $list) { $byName[[string]$f.name] = $f }
    Check 'the list shows the model files, not the second split part' ($list.Count -eq 4)
    Check 'the vision file is flagged' ($byName['ExampleChatModel (Vision).gguf'].vision -eq $true)
    Check 'the mmproj file is flagged' ($byName['mmproj-F16.gguf'].vision -eq $true)
    Check 'a model file is not flagged' ($byName['ExampleChatModel-00001-of-00002.gguf'].vision -eq $false)
    Check 'the other model file is not flagged' ($byName['ExampleChat-00001-of-00002.gguf'].vision -eq $false)

    # Set-LlmModel: picking a model brings its own projector along (longest shared name prefix, >= 16 characters).
    $r = Set-LlmModel 'code' $modelA
    Check 'picking the model attaches its (Vision) projector' ($r.mmproj -eq $modelV)
    Check 'the saved config records the projector' ((Read-LlmFile 'code')['mmproj'] -eq $modelV)
    # What was tuned for the old model goes with it, its flags and its place: 99 layers in memory for a model that fits on the card is slow.
    Set-LlmFileSetting 'code' 'cpu_moe' 99; Set-LlmFileSetting 'code' 'extra_args' '--moe-cache-mib 4352 -ub 1024'
    $same = Set-LlmModel 'code' $modelA; Check 'picking the same model again keeps what was tuned' ($same.cpu_moe -eq 99 -and $same.extra_args -match '4352')
    # A different model must not borrow it: the other model shares only "ExampleChat" (11 characters) with the projector.
    $r2 = Set-LlmModel 'code' $otherA
    Check 'picking another model does not borrow a projector it does not share a name with' ($r2.mmproj -eq '')
    Check 'another model starts without them: llama.cpp places it' ($r2.cpu_moe -eq -1 -and -not $r2.extra_args)
    Check 'the saved config clears the projector for the new model' (-not (Read-LlmFile 'code')['mmproj'])
} finally { Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue }
if ($fails) { Write-Host "models_vision_test: $fails failed"; exit 1 } else { Write-Host 'models_vision_test: all passed'; exit 0 }