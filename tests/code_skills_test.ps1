# Code skills (Code > Settings): name checks, save/read/delete of your own skills, built-in listing and overrides
# (llm-config.ps1 Test-SkillName, Set-Skill, Get-SkillText, Get-Skills, Get-SkillDesc).
# No desktop, no GPU: powershell -NoProfile -ExecutionPolicy Bypass -File tests\code_skills_test.ps1
$ErrorActionPreference = 'Stop'
. (Join-Path (Split-Path -Parent $PSScriptRoot) 'desktop\llm-config.ps1')
$tmp = Join-Path $env:TEMP ("northstar-skills-test-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force "$tmp\skills" | Out-Null          # built-ins (the repo's skills\ folder)
New-Item -ItemType Directory -Force "$tmp\config\skills" | Out-Null   # the user's own (config\skills)
$NorthstarRoot = $tmp; $AgentSkillsDir = "$tmp\config\skills"
$opsMd = @"
---
name: northstar-ops
description: How Northstar works.
---
# Ops
"@
[IO.File]::WriteAllText("$tmp\skills\northstar-ops.md", $opsMd, (New-Object Text.UTF8Encoding $false))
$fails = 0
function Check($name, $ok) { if ($ok) { Write-Host "  ok   $name" } else { Write-Host "  FAIL $name"; $script:fails++ } }
try {
    Check 'good name accepted' ((Test-SkillName 'my-deploy') -eq '')
    Check 'name with a dot-dot refused' ((Test-SkillName '../evil') -ne '')
    Check 'name with a slash refused' ((Test-SkillName 'a/b') -ne '')
    Check 'empty name refused' ((Test-SkillName '') -ne '')
    Check 'name starting with a dash refused' ((Test-SkillName '-x') -ne '')

    Check 'save a skill' ((Set-Skill 'my-deploy' "Use when deploying.`nSteps: 1, 2, 3.") -eq '')
    Check 'skill file written' (Test-Path -LiteralPath "$AgentSkillsDir\my-deploy\SKILL.md")
    Check 'empty skill refused' ((Set-Skill 'blank' '   ') -ne '')
    Check 'oversized skill refused' ((Set-Skill 'big' ('x' * 100001)) -ne '')
    Check 'bad name refused on save' ((Set-Skill '../x' 'text') -ne '')
    Check 'bad name made no folder' (-not (Test-Path -LiteralPath "$tmp\config\x"))

    $t = Get-SkillText 'my-deploy'
    Check 'read the skill back' ($t.error -eq '' -and $t.text -like '*Use when deploying*')
    Check 'reading a missing skill errors' ((Get-SkillText 'nope').error -ne '')

    $sk = Get-Skills
    $names = @($sk | ForEach-Object { $_.name })
    Check 'built-in listed' ($names -contains 'northstar-ops')
    Check 'user skill listed' ($names -contains 'my-deploy')
    $ops = $sk | Where-Object { $_.name -eq 'northstar-ops' }
    Check 'built-in not editable' ($ops.editable -eq $false -and $ops.source -eq 'northstar')
    Check 'built-in description from frontmatter' ($ops.description -eq 'How Northstar works.')
    $mine = $sk | Where-Object { $_.name -eq 'my-deploy' }
    Check 'user skill editable' ($mine.editable -eq $true -and $mine.source -eq 'yours')

    [void](Set-Skill 'northstar-ops' 'My own ops notes.')
    $sk = Get-Skills
    Check 'override keeps one entry' (@($sk | Where-Object { $_.name -eq 'northstar-ops' }).Count -eq 1)
    $ops = $sk | Where-Object { $_.name -eq 'northstar-ops' }
    Check 'override is the user version' ($ops.source -eq 'yours' -and $ops.overrides -eq $true -and $ops.editable -eq $true)

    Check 'delete a skill' ((Remove-Skill 'my-deploy') -eq '')
    Check 'skill folder gone' (-not (Test-Path -LiteralPath "$AgentSkillsDir\my-deploy"))
    Check 'deleting a missing skill errors' ((Remove-Skill 'my-deploy') -ne '')
    Check 'deleting an override removes only the user copy' ((Remove-Skill 'northstar-ops') -eq '')
    $ops = Get-Skills | Where-Object { $_.name -eq 'northstar-ops' }
    Check 'built-in is back after the override is deleted' ($ops.source -eq 'northstar' -and $ops.overrides -eq $false)
} finally { Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue }
if ($fails) { Write-Host "code_skills_test: $fails failed"; exit 1 } else { Write-Host 'code_skills_test: all passed'; exit 0 }