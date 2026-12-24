# Model rename (desktop\gw\models.ps1, POST /gw/models/rename): renaming the model Chat and Code use must re-point both
# settings, also when that model has no vision file (mmproj ""). That case used to stop after the first setting, so
# Code kept pointing at a file that no longer existed.
# No desktop, no GPU: fake files in a temp folder.   powershell -File tests\models_rename_test.ps1
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Web.Extensions
$fails = 0
function Check($name, $ok) { if ($ok) { "  ok   $name" } else { "  FAIL $name"; $script:fails++ } }
$tmp = Join-Path ([IO.Path]::GetTempPath()) "ns-rename-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
$models = Join-Path $tmp 'models'; $cfgDir = Join-Path $tmp 'config'
New-Item -ItemType Directory $models | Out-Null; New-Item -ItemType Directory $cfgDir | Out-Null

. (Join-Path (Split-Path -Parent $PSScriptRoot) 'desktop\llm-config.ps1')
$LlmCfgDir = $cfgDir; $LlmModels = $models; $Root = $tmp; $NorthstarRoot = $tmp
$Utf8 = New-Object Text.UTF8Encoding($false); $ModelCache = @{ at = [DateTime]::MinValue; value = $null }
function Log($m) {}
. (Join-Path (Split-Path -Parent $PSScriptRoot) 'desktop\gw\models.ps1')
$script:OcLists = 0
function Update-OcModels { $script:OcLists++ }   # would start mode.ps1
# What the gateway's http.ps1 gives the route, cut down to what this test needs (the path guard has its own test).
function Inside($base, $rel) { return (Join-Path $base $rel) }
$script:Req = $null; $script:Res = $null
function Read-Json($ctx) { return $script:Req }
function Send-Json($ctx, $code, $obj) { $script:Res = @{ code = $code; body = $obj } }
function Rename($path, $to) {
    $script:Req = @{ kind = 'llm'; path = $path; to = $to }; $script:Res = $null
    try { [void](Handle-Models $null 'POST' '/gw/models/rename') } catch { $script:Res = @{ code = 'threw'; body = "$_" } }
    return $script:Res
}
function Set-Role($role, $cfg) { [IO.File]::WriteAllText("$LlmCfgDir\$role-model.json", ($cfg | ConvertTo-Json), $Utf8) }

try {
    # Chat and Code both use a model with no vision file: their settings name the file and no mmproj.
    $m = Join-Path $models 'ExampleModel.gguf'; [IO.File]::WriteAllText($m, 'x')
    Set-Role 'chat' ([ordered]@{ gguf = $m }); Set-Role 'code' ([ordered]@{ gguf = $m })
    $r = Rename 'ExampleModel.gguf' 'Renamed'
    $new = Join-Path $models 'Renamed.gguf'
    Check 'the rename answers 200' ($r.code -eq 200)
    Check 'the file is renamed' ((Test-Path -LiteralPath $new) -and -not (Test-Path -LiteralPath $m))
    Check 'Chat points at the new name' ((Get-LlmCfg 'chat').gguf -eq $new)
    Check 'Code points at the new name' ((Get-LlmCfg 'code').gguf -eq $new)
    Check 'OpenCode''s model list is written again with the new name' ($script:OcLists -eq 1)

    # A model with a vision file: renaming the vision file re-points mmproj, and the model stays.
    $v = Join-Path $models 'ExampleModel-mmproj.gguf'; [IO.File]::WriteAllText($v, 'x')
    Set-Role 'chat' ([ordered]@{ gguf = $new; mmproj = $v }); Set-Role 'code' ([ordered]@{ gguf = $new })
    $r = Rename 'ExampleModel-mmproj.gguf' 'Renamed-mmproj'
    $v2 = Join-Path $models 'Renamed-mmproj.gguf'
    Check 'renaming the vision file answers 200' ($r.code -eq 200)
    Check 'Chat''s vision file points at the new name' ((Get-LlmCfg 'chat').mmproj -eq $v2)
    Check 'Chat''s model is unchanged' ((Get-LlmCfg 'chat').gguf -eq $new)
    Check 'Code still has no vision file' ((Get-LlmCfg 'code').mmproj -eq '')
} finally { Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue }
if ($fails) { Write-Host "models_rename_test: $fails failed"; exit 1 } else { Write-Host 'models_rename_test: all passed'; exit 0 }
