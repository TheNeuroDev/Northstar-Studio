param([string]$Source = 'https://www.youtube.com/watch?v=aqz-KE-bpKQ', [switch]$Link, [int]$Wait = 20, [string]$Root = 'C:\Northstar\Engine')   # -Root: the Northstar folder (desktopRoot)
# Cancel test for Clip mode: start clip_run.py the way the gateway does, cancel mid-fetch, time the stop,
# then check for leftover processes and files. Run on the Data Center.
$ProgressPreference = 'SilentlyContinue'
$ClipDir = "$Root\clip"; $Home2 = "$ClipDir\home"
$id = 'canceltest' + (Get-Random)
$status = "$Home2\status-$id.json"; $log = "$env:TEMP\$id.log"
$up = $null
if ($Link) { $up = "$ClipDir\uploads\up$id"; New-Item -ItemType Directory -Force $up | Out-Null }
$before = @{}; foreach ($s in 'media', 'work', 'exports') { $before[$s] = @(Get-ChildItem "$Home2\$s" -Directory -EA SilentlyContinue | % Name) }
$ffDir = "$Root\tools\ffmpeg\bin"   # same as $ClipFf in desktop\gw\clip.ps1
$psi = New-Object Diagnostics.ProcessStartInfo
$psi.FileName = "$env:SystemRoot\System32\cmd.exe"
$psi.Arguments = "/d /c `"`"$ClipDir\.venv\Scripts\python.exe`" -I -u -X utf8 `"$Root\tools\clip_run.py`" --status `"$status`" --count 1 >`"$log`" 2>&1`""
$psi.UseShellExecute = $false; $psi.CreateNoWindow = $true; $psi.WorkingDirectory = $ClipDir
$psi.EnvironmentVariables['NORTHSTAR_CLIP_SOURCE'] = $Source
if ($Link) { $psi.EnvironmentVariables['NORTHSTAR_CLIP_LINK_DIR'] = $up }
$psi.EnvironmentVariables['AUTOCLIP_HOME'] = $Home2
$psi.EnvironmentVariables['HF_HOME'] = "$ClipDir\hf"; $psi.EnvironmentVariables['HF_HUB_OFFLINE'] = '1'
$psi.EnvironmentVariables['AUTOCLIP_OPENAI_KEY'] = 'local'
$psi.EnvironmentVariables['PATH'] = "$ffDir;$ClipDir\.venv\Scripts;" + $psi.EnvironmentVariables['PATH']
$p = [Diagnostics.Process]::Start($psi)
$t0 = Get-Date
while (((Get-Date) - $t0).TotalSeconds -lt $Wait -and -not $p.HasExited) { Start-Sleep -Milliseconds 500 }
$msg = try { (Get-Content $status -Raw | ConvertFrom-Json).message } catch { '?' }
$newMedia = @(Get-ChildItem "$Home2\media" -Directory -EA SilentlyContinue | ? { $_.Name -notin $before['media'] })
$mb = if ($newMedia) { [Math]::Round(((Get-ChildItem $newMedia.FullName -Recurse -File -EA SilentlyContinue | Measure Length -Sum).Sum) / 1MB, 1) } elseif ($up) { [Math]::Round(((Get-ChildItem $up -File -EA SilentlyContinue | Measure Length -Sum).Sum) / 1MB, 1) } else { 0 }
"before cancel: exited=$($p.HasExited) message='$msg' downloaded=$mb MB"
$kids = @(Get-CimInstance Win32_Process | ? { $_.CommandLine -like "*$id*" -or $_.Name -in 'ffmpeg.exe' } | % { "$($_.Name)#$($_.ProcessId)" })
"processes before cancel: $($kids -join ', ')"
$c0 = Get-Date
[IO.File]::WriteAllText("$status.cancel", 'cancel')
$p.WaitForExit(30000) | Out-Null
"stopped after cancel: $($p.HasExited) in $([Math]::Round(((Get-Date) - $c0).TotalSeconds, 1)) s"
Start-Sleep -Milliseconds 500
$st = try { Get-Content $status -Raw | ConvertFrom-Json } catch { $null }
"final status: $($st.status) / $($st.error)"
$left = @(Get-CimInstance Win32_Process | ? { $_.CommandLine -like "*$id*" -or $_.Name -eq 'ffmpeg.exe' } | % { "$($_.Name)#$($_.ProcessId)" })
"leftover processes: $(if ($left) { $left -join ', ' } else { 'none' })"
$lf = foreach ($s in 'media', 'work', 'exports') { Get-ChildItem "$Home2\$s" -Directory -EA SilentlyContinue | ? { $_.Name -notin $before[$s] } | % { "$s\$($_.Name)" } }
"leftover folders: $(if ($lf) { $lf -join ', ' } else { 'none' })"
if ($up) { "link download folder files: $(@(Get-ChildItem $up -File -EA SilentlyContinue).Count)"; Remove-Item $up -Recurse -Force -EA SilentlyContinue }
"log tail: " + ((Get-Content $log -Tail 3 -EA SilentlyContinue) -join ' | ')
Remove-Item $status, "$status.cancel", $log -Force -EA SilentlyContinue
