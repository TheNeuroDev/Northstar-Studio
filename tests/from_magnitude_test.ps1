# A computer that ran Chat and Code on Magnitude goes on with llama.cpp by itself (desktop\gw\models.ps1 Move-FromMagnitude): never without a
# model when there is one, what Northstar had started of it is ended and nothing else, and the page has one thing to say until its OK.
# No GPU, no Magnitude: fake files and programs in a temp folder.   powershell -File tests\from_magnitude_test.ps1
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Web.Extensions
$fails = 0
function Check($name, $ok, $got = '') { if ($ok) { "  ok   $name" } else { "  FAIL $name   $got"; $script:fails++ } }
$tmp = Join-Path $env:TEMP "ns-mag-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
$cfgDir = "$tmp\config"; New-Item -ItemType Directory -Force $cfgDir, "$tmp\models", "$tmp\logs", "$tmp\tools", "$tmp\llama.cpp", "$tmp\away" | Out-Null
$desk = Join-Path (Split-Path -Parent $PSScriptRoot) 'desktop'
. "$desk\llm-config.ps1"
$LlmCfgDir = $cfgDir; $LlmModels = "$tmp\models"; $Root = $tmp; $NorthstarRoot = $tmp
$Utf8 = New-Object Text.UTF8Encoding($false); $ModelCache = @{ at = [DateTime]::MinValue; value = $null }
$Profiles = @{}; $Tasks = @{}; $Brand = [ordered]@{ appName = 'Northstar' }
function Log($m) { $script:logged = $m }
. "$desk\gw\models.ps1"
. "$desk\gw\setup.ps1"   # Set-NorthstarCfg
function Update-OcModels {}
function Read-Json($ctx) { return @{} }
function Send-Json($ctx, [int]$code, $obj) { $script:code = $code; $script:answer = $obj }
function Put($f, $t) { [IO.File]::WriteAllText("$tmp\$f", $t, $Utf8) }
function Cfg { return $LlmSer.DeserializeObject([IO.File]::ReadAllText("$cfgDir\northstar.json")) }
$OLD = '{"publicHost":"pc.example.ts.net","_engine_readme":"x","llmEngine":"magnitude","magnitude":{"chat":"hf:a/b/Mag-Q4.gguf","quitForGpu":true}}'
function Move($settings) { Put 'config\northstar.json' $settings; $script:NorthstarCfg = Get-NorthstarCfg; $script:logged = ''; Move-FromMagnitude }
function Models([string]$chat, [string]$code) { foreach ($r in @('chat', $chat), @('code', $code)) { if ($r[1]) { Put "config\$($r[0])-model.json" (@{ gguf = $r[1]; ctx = 65536 } | ConvertTo-Json) } else { Remove-Item "$cfgDir\$($r[0])-model.json" -ErrorAction SilentlyContinue } } }
function Gguf($role) { (Get-LlmCfg $role).gguf }
$procs = @(); $a = "$tmp\models\A.gguf"; $b = "$tmp\models\B.gguf"
try {
    Put 'llama.cpp\llama-server.exe' ''; foreach ($f in 'A.gguf', 'B.gguf') { Put "models\$f" 'model'; Put "models\$f.done" '' }; (Get-Item $a).LastWriteTime = (Get-Date).AddDays(-3)

    Models $a $b; Move '{"publicHost":"pc.example.ts.net"}'
    Check 'nothing happens on a computer that never had it' (-not $logged -and -not (Cfg)['engineNote'] -and (Cfg)['publicHost'])
    Move '{"llmEngine":"llama","magnitude":{"chat":""}}'; Check 'or that had llama.cpp chosen' (-not (Cfg)['engineNote'])

    # What each role runs before the move is made: an old setting has no say in it.
    Put 'config\northstar.json' $OLD; $c = Get-LlmCfg 'chat'; Check 'an old setting changes no model' ($c.gguf -eq $a -and (Get-LlmSig $c) -like "*|$a|*" -and $c.ctx -eq 65536)
    Move $OLD; $n = Cfg
    Check 'your own models stay' ((Gguf 'chat') -eq $a -and (Gguf 'code') -eq $b)
    Check 'one plain sentence, with the model that runs now' ($n['engineNote'] -eq 'Magnitude is no longer part of Northstar, so Chat and Code now run on llama.cpp (A).') $n['engineNote']
    Check 'the old settings are out, the rest is kept' (-not $n.ContainsKey('llmEngine') -and -not $n.ContainsKey('magnitude') -and -not $n.ContainsKey('_engine_readme') -and $n['publicHost'] -eq 'pc.example.ts.net')
    $script:logged = ''; Move-FromMagnitude; Check 'only once' (-not $logged)
    [void](Handle-Models $null 'POST' '/gw/models/note'); Check 'and gone with the OK' ($script:code -eq 200 -and -not (Cfg).ContainsKey('engineNote') -and (Cfg)['publicHost'])

    Models '' $b; Move $OLD; Check 'no model for Chat: Code''s' ((Gguf 'chat') -eq $b -and (Cfg)['engineNote'] -match '\(B\)')
    Models $a ''; Move $OLD; Check 'no model for Code: Chat''s' ((Gguf 'code') -eq $a)
    Models '' ''; Move $OLD; Check 'neither: the one that was downloaded last' ((Gguf 'chat') -eq $b -and (Gguf 'code') -eq $b)
    Models "$tmp\models\gone.gguf" "$tmp\models\gone.gguf"; Remove-Item "$b.done"; Put 'models\B.gguf.part' ''; Move $OLD; Check 'a file that is gone, and one that is half there' ((Gguf 'chat') -eq $a) (Gguf 'chat')
    Get-ChildItem "$tmp\models" | Remove-Item; Models '' ''; Move $OLD; Check 'no model at all: it says what to do' ((Cfg)['engineNote'] -match 'Add a model for Chat in Manage')
    Remove-Item "$tmp\llama.cpp\llama-server.exe"; Move $OLD; Check 'no llama.cpp: it says what to do' ((Cfg)['engineNote'] -match 'Install\.cmd')

    # What still runs from before.
    foreach ($f in 'magnitude.exe', 'away\magnitude.exe') { Copy-Item "$env:SystemRoot\System32\PING.EXE" "$tmp\$f" }
    Put 'tools\magnitude-bridge.ps1' 'Start-Sleep 300'; Put 'away\magnitude-bridge.ps1' 'Start-Sleep 300'
    $run = { param($exe, $x) $p = Start-Process $exe -ArgumentList $x -WindowStyle Hidden -PassThru; $script:procs += $p; $p }
    $bridge = & $run 'powershell.exe' "-NoProfile -ExecutionPolicy Bypass -File `"$tmp\tools\magnitude-bridge.ps1`""; $theirs = & $run 'powershell.exe' "-NoProfile -ExecutionPolicy Bypass -File `"$tmp\away\magnitude-bridge.ps1`""
    $mag = & $run "$tmp\magnitude.exe" '-n 300 127.0.0.1'; Put 'logs\magnitude-started.txt' (Get-Date).ToString('s'); Start-Sleep -Seconds 1
    Move '{"llmEngine":"llama"}'; Start-Sleep -Seconds 1
    Check 'what Northstar started is ended, also when llama.cpp was chosen since' ($bridge.HasExited -and $mag.HasExited) "$($bridge.HasExited) $($mag.HasExited)"
    Check 'the same name from elsewhere is not' (-not $theirs.HasExited)
    Check 'once: the mark is gone' (-not (Test-Path "$tmp\logs\magnitude-started.txt"))
    $own = & $run "$tmp\away\magnitude.exe" '-n 300 127.0.0.1'; Put 'logs\magnitude-started.txt' (Get-Date).AddHours(-5).ToString('s'); Move $OLD; Start-Sleep -Seconds 1
    Check 'one that you opened yourself stays open, and the page says so' (-not $own.HasExited -and (Cfg)['engineNote'] -match 'still open on your computer') (Cfg)['engineNote']
} finally { foreach ($p in $procs) { if (-not $p.HasExited) { $p.Kill() } }; Start-Sleep -Milliseconds 500; Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }
if ($fails) { "from_magnitude_test: $fails failed"; exit 1 } else { 'from_magnitude_test: all passed'; exit 0 }
