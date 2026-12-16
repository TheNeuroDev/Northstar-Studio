# Locks a new Code project's OpenCode settings for the agent user (Protect-CodeProject in llm-config.ps1).
# The gateway starts this in the background after it creates or imports a project.
param([Parameter(Mandatory = $true)][string]$Dir)
$Root = Split-Path -Parent $PSScriptRoot
. "$Root\llm-config.ps1"
Protect-CodeProject $Dir
