# Chat & Code engine setting (llama.cpp or Magnitude): GET/POST /gw/models/engine (desktop\gw\models.ps1) and what
# llm-config.ps1 makes of it: which model each role runs, when Chat and Code share one, what is refused.
# No desktop, no GPU, no Magnitude: fake files in a temp folder.   powershell -File tests\llm_engine_test.ps1
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Web.Extensions
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
$tmp = Join-Path $env:TEMP "ns-engine-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
$cfgDir = Join-Path $tmp 'config'; New-Item -ItemType Directory -Force $cfgDir | Out-Null
$desk = Join-Path (Split-Path -Parent $PSScriptRoot) 'desktop'
. "$desk\llm-config.ps1"
$LlmCfgDir = $cfgDir; $LlmModels = Join-Path $tmp 'models'; $Root = $tmp; $NorthstarRoot = $tmp
$Utf8 = New-Object Text.UTF8Encoding($false); $ModelCache = @{ at = [DateTime]::MinValue; value = $null }
$Profiles = @{}; $Tasks = @{}; $Brand = [ordered]@{ appName = 'Northstar' }
function Log($m) {}
. "$desk\gw\models.ps1"
. "$desk\gw\setup.ps1"   # Set-NorthstarCfg
. "$desk\gw\engines.ps1"   # Model-Names (what /gw/status says); Engine-Running is replaced below
$script:body = @{}; $script:code = 0; $script:answer = $null; $script:llmUp = $false
function Read-Json($ctx) { return $script:body }
function Send-Json($ctx, [int]$code, $obj) { $script:code = $code; $script:answer = $obj }
function Engine-Running { return @{ llm = $script:llmUp } }
$script:here = $true; function Test-OwnerHere($req) { return $script:here }   # who is asking: you at this PC, or another device
function Post($o) { $script:body = $o; [void](Handle-Models @{ Request = $null } 'POST' '/gw/models/engine'); return $script:code }
function Cfg { return $LlmSer.DeserializeObject([IO.File]::ReadAllText("$cfgDir\northstar.json")) }
$ID = 'hf:example/Test-Model-GGUF/Test-Model-Q4_K_M.gguf'

try {
    [IO.File]::WriteAllText("$cfgDir\northstar.json", '{"publicHost":"pc.example.ts.net"}'); $NorthstarCfg = Get-NorthstarCfg
    [IO.File]::WriteAllText("$cfgDir\chat-model.json", '{"gguf":"C:\\Northstar\\Engine\\models\\chat.gguf","ctx":65536}')
    $c = Get-LlmCfg 'chat'
    Check 'llama.cpp is the default engine' ((Get-LlmEngine).engine -eq 'llama' -and $c.engine -eq 'llama' -and (Get-LlmSig $c) -like '*chat.gguf*')
    [void](Handle-Models $null 'GET' '/gw/models/engine')
    Check 'GET answers the setting and its defaults' ($script:code -eq 200 -and $script:answer.engine -eq 'llama' -and $script:answer.magnitude.port -eq 10100 -and $script:answer.magnitude.quitForGpu -and $script:answer.magnitude.loadTimeoutSec -eq 900)

    Check 'Magnitude without a model ID is refused' ((Post @{ engine = 'magnitude' }) -eq 400 -and (Cfg)['llmEngine'] -ne 'magnitude')
    foreach ($bad in @{ engine = 'ollama' }, @{ magnitude = @{ chat = 'has space' } }, @{ magnitude = @{ chat = 'a"b' } }, @{ magnitude = @{ code = 'x&del' } },
                     @{ magnitude = @{ exe = 'magnitude.exe' } }, @{ magnitude = @{ exe = 'C:\x\m.exe" & calc' } }, @{ magnitude = @{ port = 8099 } },
                     @{ magnitude = @{ port = 'x' } }, @{ magnitude = @{ loadTimeoutSec = 30 } }, @{ magnitude = 'yes' }) {
        Check "refused: $($bad | ConvertTo-Json -Compress)" ((Post $bad) -eq 400)
    }

    $script:here = $false
    Check "another device can't point Magnitude at another program, but can change the rest" ((Post @{ magnitude = @{ exe = 'C:\x\magnitude.exe' } }) -eq 403 -and (Post @{ magnitude = @{ loadTimeoutSec = 900 } }) -eq 200)
    $script:here = $true
    $script:llmUp = $true
    Check 'Magnitude with a model ID is saved' ((Post @{ engine = 'magnitude'; magnitude = @{ chat = " $ID "; code = ''; quitForGpu = $false; loadTimeoutSec = 1200 } }) -eq 200)
    $n = Cfg
    Check 'next to what was there' ($n['publicHost'] -eq 'pc.example.ts.net' -and $n['llmEngine'] -eq 'magnitude' -and $n['magnitude']['chat'] -eq $ID -and -not $n['magnitude']['quitForGpu'] -and $n['magnitude']['loadTimeoutSec'] -eq 1200)
    Check 'the answer says a model is loaded, so the page offers a reload' ($script:answer.loaded -and $script:answer.engine -eq 'magnitude')
    $ch = Get-LlmCfg 'chat'; $co = Get-LlmCfg 'code'
    Check 'Chat runs the Magnitude ID, under a readable name' ($ch.engine -eq 'magnitude' -and $ch.mag_model -eq $ID -and $ch.name -eq 'Test-Model-Q4_K_M')
    Check 'Code with no ID of its own shares Chat''s model (no reload between them)' ($co.mag_model -eq $ID -and (Get-LlmSig $ch) -eq (Get-LlmSig $co) -and (Get-LlmSig $ch) -eq "magnitude|$ID")
    Check 'the llama.cpp settings are kept for switching back' ($ch.gguf -eq 'C:\Northstar\Engine\models\chat.gguf' -and $ch.ctx -eq 65536)
    $ModelCache.at = [DateTime]::MinValue; Check 'the status says which engine runs' ((Model-Names).engine -eq 'magnitude' -and (Model-Names).same)

    [void](Post @{ magnitude = @{ code = 'local:Coder-Q4_K_M:0123456789ab' } })
    $co = Get-LlmCfg 'code'
    Check 'a Code model of its own is a different model' ($co.mag_model -like 'local:*' -and (Get-LlmSig $co) -ne (Get-LlmSig (Get-LlmCfg 'chat')) -and $co.name -eq 'Coder-Q4_K_M')
    Check 'and saving it kept the other settings' ((Cfg)['magnitude']['chat'] -eq $ID -and (Cfg)['magnitude']['loadTimeoutSec'] -eq 1200)

    # A hand edit that would break the command line is ignored, not used.
    $n = Cfg; $n['magnitude']['chat'] = 'x" & calc'; $n['magnitude']['port'] = 70000; $n['magnitude']['exe'] = 'notepad'
    [IO.File]::WriteAllText("$cfgDir\northstar.json", $LlmSer.Serialize($n))
    $e = Get-LlmEngine; Check 'a bad hand-edited ID, port or path falls back' ($e.chat -eq '' -and $e.port -eq 10100 -and $e.exe -eq '')

    $exe = Join-Path $tmp 'magnitude.exe'; [IO.File]::WriteAllText($exe, '')
    Check 'magnitude.exe: the path set is used when it exists, never another' ((Find-MagnitudeExe $exe) -eq $exe -and (Find-MagnitudeExe (Join-Path $tmp 'gone.exe')) -eq '')
    Check 'readable names for IDs' ((Get-MagnitudeLabel 'hf:o/r/A-B-Q8_0.gguf') -eq 'A-B-Q8_0' -and (Get-MagnitudeLabel 'local:My-Model-Q4:abcdef012345') -eq 'My-Model-Q4' -and (Get-MagnitudeLabel 'gemma-4-e4b-it-qat:gguf:q4') -eq 'gemma-4-e4b-it-qat:gguf:q4')

    $script:llmUp = $false
    Check 'back to llama.cpp' ((Post @{ engine = 'llama' }) -eq 200 -and -not $script:answer.loaded)
    $ch = Get-LlmCfg 'chat'
    Check 'llama.cpp runs the model file again' ($ch.engine -eq 'llama' -and (Get-LlmSig $ch) -like '*|C:*chat.gguf|*' -and $ch.name -like '*chat')
} finally { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }
if ($fails) { "llm_engine_test: $fails failed"; exit 1 } else { 'llm_engine_test: all passed'; exit 0 }
