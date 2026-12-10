# Code add-ons (MCP): address/name checks and what OpenCode gets (llm-config.ps1 Test-McpAddon, Build-OcMcp).
# No desktop, no GPU: powershell -NoProfile -ExecutionPolicy Bypass -File tests\code_mcp_test.ps1
$ErrorActionPreference = 'Stop'
. (Join-Path (Split-Path -Parent $PSScriptRoot) 'desktop\llm-config.ps1')
$tmp = Join-Path $env:TEMP ("northstar-mcp-test-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force "$tmp\secrets" | Out-Null
$NorthstarRoot = $tmp; $CodeGithubToken = "$tmp\secrets\github-token.txt"
$fails = 0
function Check($name, $ok) { if ($ok) { Write-Host "  ok   $name" } else { Write-Host "  FAIL $name"; $script:fails++ } }
try {
    $cs = [ordered]@{ websearch = $true; webfetch = $true; bash = 'ask'; github = $false; mcp = [ordered]@{} }
    $cs.mcp['context7'] = [ordered]@{ type = 'remote'; url = $CodeMcpCatalog['context7'].url; oauth = $false; enabled = $true }
    $cs.mcp['my-docs'] = [ordered]@{ type = 'remote'; url = 'https://docs.example.com/mcp'; oauth = $false; enabled = $true }
    $cs.mcp['tool'] = [ordered]@{ type = 'local'; command = @('x.exe'); enabled = $false }

    Check 'good https address' ((Test-McpAddon 'new-one' 'https://a.example.com/mcp' $cs) -eq '')
    Check 'http on this PC is fine' ((Test-McpAddon 'loc' 'http://127.0.0.1:9000/mcp' $cs) -eq '')
    Check 'plain http elsewhere refused' ((Test-McpAddon 'x' 'http://a.example.com/mcp' $cs) -ne '')
    Check 'user:password in address refused' ((Test-McpAddon 'x' 'https://user:secret@mcp.example.test/mcp' $cs) -ne '')
    Check 'file: address refused' ((Test-McpAddon 'x' 'file:///C:/Windows' $cs) -ne '')
    Check 'not an address refused' ((Test-McpAddon 'x' 'npx some-server' $cs) -ne '')
    Check 'bad name refused' ((Test-McpAddon '1 bad name' 'https://a.example.com' $cs) -ne '')
    Check 'github name taken' ((Test-McpAddon 'github' 'https://a.example.com' $cs) -ne '')
    Check 'existing name refused' ((Test-McpAddon 'my-docs' 'https://a.example.com' $cs) -ne '')

    $b = Build-OcMcp $cs
    Check 'github entry always written, off without token' ($b.mcp.Contains('github') -and $b.mcp['github'].enabled -eq $false)
    Check 'built-in add-on tools run freely' ($b.perm['context7_*'] -eq 'allow')
    Check 'own add-on tools ask first' ($b.perm['my-docs_*'] -eq 'ask')
    Check 'local add-on tools ask first' ($b.perm['tool_*'] -eq 'ask')
    Check 'built-in only when the address matches' (-not (Test-McpBuiltin 'context7' @{ url = 'https://evil.example.com/mcp' }))
    Check 'no key, no header' (-not $b.mcp['my-docs'].Contains('headers') -and $b.env.Count -eq 0)

    Set-Content "$tmp\secrets\mcp-my-docs-token.txt" 'k' -Encoding ascii
    $b = Build-OcMcp $cs
    Check 'key file adds a Bearer header from the environment' ($b.mcp['my-docs'].headers.Authorization -eq 'Bearer {env:NORTHSTAR_MCP_TOKEN_MY_DOCS}')
    Check 'key variable points at the file' ($b.env['NORTHSTAR_MCP_TOKEN_MY_DOCS'] -eq "$tmp\secrets\mcp-my-docs-token.txt")
    Check 'settings entry not changed by the build' (-not $cs.mcp['my-docs'].Contains('headers'))
    Check 'key value never in the config' (($LlmSer.Serialize($b.mcp)) -notmatch '"k"')

    $cs.mcp.Remove('my-docs')
    $b = Build-OcMcp $cs
    Check 'removed add-on is gone' (-not $b.mcp.Contains('my-docs') -and -not $b.perm.Contains('my-docs_*'))
} finally { Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue }
if ($fails) { Write-Host "code_mcp_test: $fails failed"; exit 1 } else { Write-Host 'code_mcp_test: all passed'; exit 0 }
