# The window that shows how Northstar is being uninstalled, and says so at the end. The page can't: it stops answering half
# way, because it is Northstar. engine-room\src\manage\uninstall.rs starts this.
#   -Start -Dir <new folder> -Engine <engine folder> [-Models] [-Admin]   copies the uninstaller to that folder in %TEMP% (it
#        deletes the one it came from) and opens the window on the desktop of whoever sits here (at-desk.ps1). Answers { ok, why }.
#   -Dir <that folder>    the window. It counts a few seconds down, in which Cancel stops it before anything has begun, asks Windows for permission, runs uninstall.ps1 with it, and ticks off what that
#        writes into state.jsonl. What became of the question goes into window.txt, a word a line: open, waiting, asking, no, running, closed.
#   -Open <folder>        opens a folder on that desktop.
# The window itself has normal rights: only uninstall.ps1 gets an administrator's.
param([switch]$Start, [string]$Engine, [switch]$Models, [switch]$Admin, [string]$Dir, [string]$Open)
$ErrorActionPreference = 'Stop'
$Utf8 = New-Object Text.UTF8Encoding $false
$Shell = "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe"

# Reads a file that another program is writing into.
function Read-Open([string]$f) { try { $s = [IO.File]::Open($f, 'Open', 'Read', 'ReadWrite'); try { return (New-Object IO.StreamReader($s, $Utf8)).ReadToEnd() } finally { $s.Dispose() } } catch { return '' } }
# What uninstall.ps1 has said so far: { plan, is (key -> now, done, part), end }. A line that is still being written waits for the next look.
function Read-State([string]$text) {
    $r = @{ plan = @(); is = @{}; end = $null }
    $l = @($text -split "`r?`n")
    for ($i = 0; $i -lt $l.Count - 1; $i++) {
        if (-not $l[$i].Trim()) { continue }
        try { $o = $l[$i] | ConvertFrom-Json } catch { continue }
        if ($o.plan) { $r.plan = @($o.plan) } elseif ($o.step) { $r.is[[string]$o.step] = [string]$o.is } elseif ($o.end) { $r.end = $o }
    }
    return $r
}
# The words of each screen: { title, text }.
function Get-Left([int]$sec, [bool]$models) { return "Uninstalling starts in $sec $(if ($sec -eq 1) { 'second' } else { 'seconds' }). $(if ($models) { 'Models are deleted permanently. Your other files are kept.' } else { 'Your files and models are kept.' })" }
function Get-Words([string]$at, $end, [bool]$admin, [string]$why) {
    switch ($at) {
        'wait' { return @{ title = 'Northstar will be uninstalled'; text = '' } }   # its text counts: Get-Left
        'ask' { if ($admin) { return @{ title = 'Starting the uninstaller'; text = '' } }
            return @{ title = 'Administrator permission required'; text = 'Select Yes in the Windows prompt. It names "Windows PowerShell", which runs the uninstaller. If no prompt is visible, select the flashing shield in the taskbar.' } }
        'no' { return @{ title = 'Nothing was changed'; text = $(if ($why) { $why } else { 'Administrator permission was not granted. Northstar remains installed.' }) } }
        'run' { return @{ title = 'Uninstalling Northstar'; text = 'This can take several minutes. Keep the PC on until it finishes.' } }
        'good' {
            if ($end -and $end.found -eq $false) { return @{ title = 'No Northstar was found'; text = 'There is no Northstar in its folder on this PC.' } }
            return @{ title = 'Northstar is uninstalled'; text = $(if (@($end.kept).Count) { 'All its components were removed from this PC. The items that were kept are listed below.' } else { 'All its components were removed from this PC.' }) } }
        'part' { return @{ title = 'Not everything could be removed'; text = 'Northstar no longer runs. Close the programs that use the items below or restart the PC, then delete the items:' } }
        default { return @{ title = 'The uninstaller stopped before completion'; text = 'Parts of Northstar may remain on this PC. Open Northstar and uninstall again. If it no longer opens, run the install line again, then uninstall.' } }
    }
}
if ($MyInvocation.InvocationName -eq '.') { return }   # dot-sourced by tests\uninstall_test.ps1: functions only

if ($Start -or $Open) {
    . "$PSScriptRoot\at-desk.ps1"
    $a = [ordered]@{ ok = $false; why = '' }
    if ($Open) { $a.why = Start-AtDesk "$env:SystemRoot\explorer.exe" "`"$Open`"" }
    else {
        if ($Dir -notmatch '^[A-Za-z]:\\.*\\northstar-uninstall-run-\w+$') { throw "not a folder for this: $Dir" }   # uninstall.ps1 knows by that name what it must not end
        $run = $Dir; [void][IO.Directory]::CreateDirectory($run)
        foreach ($f in 'uninstall.ps1', 'uninstall-window.ps1') { Copy-Item -LiteralPath "$PSScriptRoot\$f" "$run\$f" }
        [IO.File]::WriteAllText("$run\start.json", (@{ engine = $Engine; models = [bool]$Models; admin = [bool]$Admin } | ConvertTo-Json), $Utf8)
        foreach ($f in 'state.jsonl', 'window.txt') { [IO.File]::WriteAllText("$run\$f", '') }
        # conhost --headless: no black window beside it.
        $a.why = Start-AtDesk "$env:SystemRoot\System32\conhost.exe" "--headless `"$Shell`" -NoProfile -ExecutionPolicy Bypass -STA -File `"$run\uninstall-window.ps1`" -Dir `"$run`"" -High:$Admin
        if (-not $a.why) {
            for ($i = 0; $i -lt 250 -and -not (Read-Open "$run\window.txt"); $i++) { Start-Sleep -Milliseconds 100 }
            if (-not (Read-Open "$run\window.txt")) { [IO.File]::WriteAllText("$run\late", ''); $a.why = 'The window did not open within 25 seconds.' }   # one that comes later closes again by itself
        }
    }
    $a.ok = -not $a.why
    try { [Console]::OutputEncoding = $Utf8 } catch {}
    [Console]::Out.WriteLine(($a | ConvertTo-Json -Compress)); exit 0
}

# ---- The window ----
$conf = [IO.File]::ReadAllText("$Dir\start.json") | ConvertFrom-Json
Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase
$xaml = @'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
  Title="Northstar" Width="580" SizeToContent="Height" WindowStartupLocation="CenterScreen" WindowStyle="None" ResizeMode="CanMinimize"
  Background="#0f0f15" Foreground="#f4f1ec" FontFamily="Segoe UI" FontSize="16" Topmost="True" UseLayoutRounding="True">
  <Window.Resources>
    <Style TargetType="Button">
      <Setter Property="Foreground" Value="#f4f1ec"/><Setter Property="Background" Value="#24242e"/><Setter Property="BorderBrush" Value="#3a3a46"/>
      <Setter Property="FontSize" Value="15"/><Setter Property="Padding" Value="18,0"/><Setter Property="MinHeight" Value="44"/><Setter Property="Margin" Value="0,0,10,0"/>
      <Setter Property="Template"><Setter.Value>
        <ControlTemplate TargetType="Button">
          <Border x:Name="b" Background="{TemplateBinding Background}" BorderBrush="{TemplateBinding BorderBrush}" BorderThickness="1" CornerRadius="12" Padding="{TemplateBinding Padding}">
            <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center"/>
          </Border>
          <ControlTemplate.Triggers>
            <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="b" Property="Opacity" Value="0.85"/></Trigger>
            <Trigger Property="IsKeyboardFocused" Value="True"><Setter TargetName="b" Property="BorderBrush" Value="#f4f1ec"/></Trigger>
          </ControlTemplate.Triggers>
        </ControlTemplate>
      </Setter.Value></Setter>
    </Style>
  </Window.Resources>
  <Border BorderBrush="#3a3a46" BorderThickness="1" Padding="32,28,32,28">
    <DockPanel>
      <StackPanel DockPanel.Dock="Top" Orientation="Horizontal" Margin="0,0,0,18">
        <Path Width="24" Height="24" Stretch="Uniform" Data="M 12,1.5 L 14.1,8.9 L 21.5,11 L 14.1,13.1 L 12,20.5 L 9.9,13.1 L 2.5,11 L 9.9,8.9 Z">
          <Path.Fill><LinearGradientBrush StartPoint="0,0" EndPoint="1,1"><GradientStop Color="#ffb46b" Offset="0"/><GradientStop Color="#ff5d8f" Offset="0.5"/><GradientStop Color="#8d6bff" Offset="1"/></LinearGradientBrush></Path.Fill>
        </Path>
        <TextBlock Text="Northstar" FontWeight="SemiBold" FontSize="17" Margin="10,0,0,0" VerticalAlignment="Center"/>
      </StackPanel>
      <StackPanel DockPanel.Dock="Bottom" Orientation="Horizontal" Margin="0,22,0,0" x:Name="buttons">
        <Button x:Name="again" Content="Try again" Visibility="Collapsed"/>
        <Button x:Name="cancel" Content="Cancel" Visibility="Collapsed"/>
        <Button x:Name="files" Content="Open my files" Visibility="Collapsed"/>
        <Button x:Name="shut" Content="Close" Visibility="Collapsed" IsCancel="True"/>
      </StackPanel>
      <ScrollViewer VerticalScrollBarVisibility="Auto" Focusable="False">
        <StackPanel>
          <TextBlock x:Name="title" FontSize="26" FontWeight="SemiBold" TextWrapping="Wrap"/>
          <TextBlock x:Name="text" Foreground="#c9c5d0" TextWrapping="Wrap" Margin="0,8,0,0" LineHeight="24"/>
          <StackPanel x:Name="steps" Margin="0,16,0,0"/>
          <StackPanel x:Name="list"/>
        </StackPanel>
      </ScrollViewer>
    </DockPanel>
  </Border>
</Window>
'@
$win = [Windows.Markup.XamlReader]::Parse($xaml)
$win.MaxHeight = [Windows.SystemParameters]::WorkArea.Height - 24
$U = @{}; foreach ($n in 'title', 'text', 'steps', 'list', 'buttons', 'again', 'cancel', 'files', 'shut') { $U[$n] = $win.FindName($n) }
$S = @{ at = ''; proc = $null; rows = @{}; gone = 0; end = $null; why = ''; sec = 8 }
function Put-Word([string]$w) { try { [IO.File]::AppendAllText("$Dir\window.txt", "$w`n", $Utf8) } catch {} }
function New-Words([string]$t, [double]$size, [string]$color) { $x = New-Object Windows.Controls.TextBlock; $x.Text = $t; $x.FontSize = $size; $x.Foreground = $color; $x.TextWrapping = 'Wrap'; $x.VerticalAlignment = 'Center'; return $x }
function Fade-In($x) { try { $x.BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Object Windows.Media.Animation.DoubleAnimation(0, 1, (New-Object Windows.Duration([TimeSpan]::FromMilliseconds(220)))))) } catch {} }
# One part: its sign and its words. The signs: a dot, a ring while it goes on, a tick, an exclamation mark.
$Signs = @{ '' = @([string][char]0x00B7, '#8a8594', 'waiting'); now = @([string][char]0x25CB, '#ffb46b', 'in progress'); done = @([string][char]0x2713, '#7fd6a2', 'done'); part = @('!', '#ffb46b', 'incomplete') }
function Set-Step([string]$key, [string]$is) {
    $r = $S.rows[$key]; if (-not $r -or $r.is -eq $is) { return }
    $r.is = $is; $s = $Signs[$is]; if (-not $s) { return }
    $r.sign.Text = $s[0]; $r.sign.Foreground = $s[1]; $r.words.Foreground = $(if ($is) { '#f4f1ec' } else { '#a19daa' }); Fade-In $r.sign
    [Windows.Automation.AutomationProperties]::SetName($r.words, "$($r.words.Text): $($s[2])")
}
function Add-Steps($plan) {
    foreach ($p in $plan) {
        $g = New-Object Windows.Controls.DockPanel; $g.Margin = '0,5,0,5'
        $sign = New-Words '' 18 '#8a8594'; $sign.Width = 30; $sign.FontWeight = 'Bold'; [Windows.Controls.DockPanel]::SetDock($sign, 'Left')
        $words = New-Words ([string]$p.text) 16 '#a19daa'
        [void]$g.Children.Add($sign); [void]$g.Children.Add($words); [void]$U.steps.Children.Add($g)
        $S.rows[[string]$p.key] = @{ sign = $sign; words = $words; is = 'none' }; Set-Step ([string]$p.key) ''
    }
}
# Words, and a place that can be marked and copied.
function Add-Place([string]$name, [string]$path, [string]$note = '') {
    $b = New-Object Windows.Controls.StackPanel; $b.Margin = '0,14,0,0'
    if ($name) { $x = New-Words $name 16 '#f4f1ec'; $x.FontWeight = 'SemiBold'; [void]$b.Children.Add($x) }
    if ($note) { [void]$b.Children.Add((New-Words $note 15 '#c9c5d0')) }
    if ($path) {
        $d = New-Object Windows.Controls.DockPanel; $d.Margin = '0,6,0,0'
        $c = New-Object Windows.Controls.Button; $c.Content = 'Copy'; $c.MinHeight = 34; $c.FontSize = 13; $c.Padding = '12,0'; $c.Margin = '10,0,0,0'; $c.Tag = $path; [Windows.Controls.DockPanel]::SetDock($c, 'Right')
        [Windows.Automation.AutomationProperties]::SetName($c, "Copy $path")
        $c.Add_Click({ param($from) try { [Windows.Clipboard]::SetText([string]$from.Tag); $from.Content = 'Copied' } catch { $from.Content = 'Select it and press Ctrl+C' } })
        $t = New-Object Windows.Controls.TextBox; $t.Text = $path; $t.IsReadOnly = $true; $t.TextWrapping = 'Wrap'; $t.BorderThickness = 0; $t.Background = '#07070a'; $t.Foreground = '#c9c5d0'; $t.FontFamily = 'Consolas'; $t.FontSize = 14; $t.Padding = '10,7'; $t.VerticalContentAlignment = 'Center'
        [void]$d.Children.Add($c); [void]$d.Children.Add($t); [void]$b.Children.Add($d)
    }
    [void]$U.list.Children.Add($b)
}
function Show-Button([string]$n, [bool]$is) { $U[$n].Visibility = $(if ($is) { 'Visible' } else { 'Collapsed' }) }
function Show-Screen([string]$at) {
    if ($S.at -eq $at) { return }
    $S.at = $at; $w = Get-Words $at $S.end ([bool]$conf.admin) $S.why
    $U.title.Text = $w.title; $U.text.Text = $w.text; Fade-In $U.title; Fade-In $U.text
    $over = $at -notin 'wait', 'ask', 'run'; $e = $S.end
    Show-Button 'again' ($at -eq 'no'); Show-Button 'cancel' ($at -eq 'wait'); Show-Button 'shut' $over; Show-Button 'files' ($over -and $e -and [bool]$e.home)
    $U.list.Children.Clear(); $U.steps.Visibility = $(if ($at -in 'run', 'good') { 'Visible' } else { 'Collapsed' })
    if ($at -eq 'part') { foreach ($x in @($e.left)) { Add-Place $(if ($x.path) { '' } else { [string]$x.what }) ([string]$x.path) "$(([string]$x.why).Substring(0, 1).ToUpper())$(([string]$x.why).Substring(1))." }; if (@($e.kept).Count) { [void]$U.list.Children.Add((New-Words "`nThese items were kept:" 16 '#c9c5d0')) } }
    if ($e) { foreach ($x in @($e.kept)) { Add-Place ([string]$x.name) ([string]$x.path) } }
    if ($over -and $at -ne 'no') { $log = if ($e) { [string]$e.log } else { "$Dir\state.jsonl" }; $x = New-Words "`nLog: $log" 13 '#a19daa'; [void]$U.list.Children.Add($x) }
    if ($over) { [void]$win.Activate(); [void]$U[$(if ($at -eq 'no') { 'again' } else { 'shut' })].Focus() }
}
function Ask-Windows {
    $S.why = ''; Show-Screen 'ask'; try { [IO.File]::WriteAllText("$Dir\state.jsonl", '') } catch {}; Put-Word 'asking'
    $i = New-Object Diagnostics.ProcessStartInfo $Shell
    $i.Arguments = "-NoProfile -NonInteractive -ExecutionPolicy Bypass -File `"$Dir\uninstall.ps1`" -Root `"$($conf.engine)`" -State `"$Dir\state.jsonl`" -Yes$(if ($conf.models) { ' -DeleteModels' })"
    $i.UseShellExecute = $true; $i.Verb = 'runas'; $i.WindowStyle = 'Hidden'; $i.WorkingDirectory = $env:TEMP
    $i.ErrorDialog = $true; $i.ErrorDialogParentHandle = (New-Object Windows.Interop.WindowInteropHelper($win)).Handle   # so that Windows' question comes to the front
    $win.Topmost = $false
    try { $S.proc = [Diagnostics.Process]::Start($i); Put-Word 'running'; Show-Screen 'run'; $timer.Start() }
    catch {
        $x = $_.Exception.GetBaseException()
        if ($x.NativeErrorCode -ne 1223) { $S.why = "Windows did not start the uninstaller: $($x.Message) Northstar remains installed." }   # 1223: No was pressed
        Put-Word 'no'; Show-Screen 'no'
    }
}
$timer = New-Object Windows.Threading.DispatcherTimer; $timer.Interval = [TimeSpan]::FromMilliseconds(300)
$win.Add_SizeChanged({ $w = [Windows.SystemParameters]::WorkArea; $win.Top = [Math]::Max($w.Top, $w.Top + ($w.Height - $win.ActualHeight) / 2) })   # it grew: in the middle again
$timer.Add_Tick({ try { Look-Again } catch { $timer.Stop(); Put-Word "error $($_.Exception.Message)"; $S.at = ''; try { Show-Screen 'stopped' } catch { $win.Close() } } })
function Look-Again {
    $r = Read-State (Read-Open "$Dir\state.jsonl")
    if ($r.plan.Count -and -not $S.rows.Count) { Add-Steps $r.plan }
    foreach ($k in @($r.is.Keys)) { Set-Step $k $r.is[$k] }
    if ($r.end) {
        $timer.Stop(); $S.end = $r.end
        if ([string]$r.end.end -eq 'no') { $S.end = $null; $S.why = [string]$r.end.why; Put-Word 'no'; Show-Screen 'no' } else { Show-Screen ([string]$r.end.end) }
        return
    }
    # It ended without its last word. (A program of another account may not say whether it still runs.)
    $over = try { $S.proc.HasExited } catch { $false }
    if ($over) { $S.gone++; if ($S.gone -gt 10) { $timer.Stop(); Show-Screen 'stopped' } }
}
# Whatever asked for this, somebody at this PC can still stop it: nothing has begun while the seconds count.
$down = New-Object Windows.Threading.DispatcherTimer; $down.Interval = [TimeSpan]::FromSeconds(1)
$down.Add_Tick({ $S.sec--; if ($S.sec -gt 0) { $U.text.Text = Get-Left $S.sec ([bool]$conf.models) } else { $down.Stop(); Ask-Windows } })
function Stop-Count { $down.Stop(); if ($S.at -eq 'wait') { $S.why = 'Uninstalling was canceled. Northstar remains installed.'; Put-Word 'no'; Show-Screen 'no' } }
$U.cancel.Add_Click({ Stop-Count })
$win.Add_PreviewKeyDown({ param($from, $key) if ($key.Key -eq 'Escape' -and $S.at -eq 'wait') { $key.Handled = $true; Stop-Count } })
$win.Add_Closing({ $down.Stop() })
$U.again.Add_Click({ Ask-Windows })
$U.shut.Add_Click({ $win.Close() })
$U.files.Add_Click({ if ($S.end -and $S.end.home) { Start-Process "$env:SystemRoot\explorer.exe" "`"$($S.end.home)`"" } })
$win.Add_MouseLeftButtonDown({ try { $win.DragMove() } catch {} })
$win.Add_ContentRendered({ if (Test-Path -LiteralPath "$Dir\late") { $win.Close(); return }; Put-Word 'open'; [void]$win.Activate(); [void]$U.cancel.Focus(); Put-Word 'waiting'; $down.Start() })
Show-Screen 'wait'; $U.text.Text = Get-Left $S.sec ([bool]$conf.models)
[void]$win.ShowDialog()
Put-Word 'closed'
# Its own folder goes with it, once nothing needs it any more. The uninstaller has read its files whole.
if ($S.at -in 'wait', 'no', 'good', 'part') {
    foreach ($f in 'uninstall.ps1', 'uninstall-window.ps1', 'start.json', 'state.jsonl', 'window.txt', 'late') { try { [IO.File]::Delete("$Dir\$f") } catch {} }
    try { [IO.Directory]::Delete($Dir, $false) } catch {}
}
