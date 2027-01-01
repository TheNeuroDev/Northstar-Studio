# Dot-sourced by the engine tests: puts made-up engines (engine-room\examples\stand_in.rs) and made-up models where the real ones
# go in a scratch Engine folder.   Put-StandIns <Engine folder> <stand_in.exe>
function Put-StandIns([string]$root, [string]$exe) {
    $u8 = New-Object Text.UTF8Encoding $false
    foreach ($f in 'llama.cpp\llama-server.exe', 'sd\sd-server.exe', 'audio\voice\.venv\Scripts\python.exe', 'audio\speech\.venv\Scripts\python.exe', 'tools\uv\uv.exe') { New-Item -ItemType Directory -Force (Split-Path "$root\$f") | Out-Null; Copy-Item -LiteralPath $exe "$root\$f" -Force }
    New-Item -ItemType Directory -Force "$root\audio\ace-step\.venv", "$root\models", "$root\image-models", "$root\config", "$root\logs" | Out-Null
    foreach ($f in 'models\chat.gguf', 'models\code.gguf', 'image-models\fast.gguf') { [IO.File]::WriteAllText("$root\$f", 'model'); [IO.File]::WriteAllText("$root\$f.done", '') }
    [IO.File]::WriteAllText("$root\config\chat-model.json", (@{ name = 'Made up'; gguf = "$root\models\chat.gguf"; ctx = 8192; cpu_moe = 0 } | ConvertTo-Json), $u8)
    [IO.File]::WriteAllText("$root\config\code-model.json", (@{ name = 'Made up for Code'; gguf = "$root\models\code.gguf"; ctx = 40000; cpu_moe = 0 } | ConvertTo-Json), $u8)
    [IO.File]::WriteAllText("$root\config\models.json", '{"profiles":{"fast":{"label":"FAST","recipe":"r","models":{"diffusion_model":"fast.gguf"}}},"preload":"fast"}', $u8)
}
# How the stand-ins behave from now on, for example @{ load_ms = 8000 }.
function Set-StandIns([string]$root, $does) { foreach ($d in 'llama.cpp', 'sd', 'audio\voice\.venv\Scripts', 'tools\uv') { [IO.File]::WriteAllText("$root\$d\stand-in.json", ($does | ConvertTo-Json -Compress)) } }
