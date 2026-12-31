# The Start menu of glass: how long until it is of glass, over a wallpaper and over a window full of text, and in the end nothing left.
if ($args -contains 'dark') { $dark = $true }
. C:\soleira\out\soleira.ps1
. C:\soleira\out\dock.ps1
if ($dark) { Theme 0; Start-Sleep 2 }
function Has($what) { @(Diary | Where-Object { $_ -match $what }).Count }
function Mine { (Front) -eq 'Soleira.Menu' }
$falls = Falls; $of = if ($dark) { 'dark' } else { 'light' }
Go 200 200; Open; Until 'the dock is there' { Seats } 8; Order '--style', 'dock-glass'; Until 'its card is ready' { Has 'menu: a card' } 20; Start-Sleep 1
Tap 'Start'; Until 'it opens' { Mine } 3; Until 'and becomes glass' { Has 'menu: glass after' } 3; Start-Sleep -Milliseconds 900; See "glass-$of-paper" 1000
$id = (Get-CimInstance Win32_Process -Filter "Name='Soleira.exe'" | Where-Object CommandLine -match '--menu').ProcessId; $p = Get-Process -Id $id; $c = $p.TotalProcessorTime; Start-Sleep 3; $p.Refresh(); "still and open: $([math]::Round(($p.TotalProcessorTime - $c).TotalMilliseconds / 30, 1)) % of a core, $([int]($p.PrivateMemorySize64 / 1MB)) MB"
[Windows.Forms.SendKeys]::SendWait('{ESC}'); Until 'it closes' { -not (Mine) } 2; Start-Sleep -Milliseconds 600
# text behind it, black on white: the worst there is
$colors = if ($dark) { 'White', 'Black' } else { 'Black', 'White' }
$page = "Add-Type -A System.Windows.Forms; `$f = New-Object Windows.Forms.Form; `$f.WindowState = 'Maximized'; `$l = New-Object Windows.Forms.Label; `$l.Dock = 'Fill'; `$l.Font = New-Object Drawing.Font('Segoe UI', 13); `$l.BackColor = '$($colors[0])'; `$l.ForeColor = '$($colors[1])'; `$l.Text = 'Behind the glass there is a page of text, line after line of it. ' * 160; `$f.Controls.Add(`$l); `$f.Show(); `$f.Hide(); [Windows.Forms.Application]::Run(`$f)"
$w1 = Start-Process powershell -PassThru -WindowStyle Hidden -ArgumentList '-EncodedCommand', ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($page))); Start-Sleep 3
See "glass-$of-behind" 1000
$n = Has 'menu: glass after'; Tap 'Start'; Until 'it opens over the text' { (Has 'menu: glass after') -gt $n } 4; Start-Sleep -Milliseconds 900; See "glass-$of-text" 1000
[Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep -Milliseconds 500; Stop-Process $w1 -Force; Start-Sleep -Milliseconds 400
$c = Config; $c | Add-Member -Force start ([pscustomobject]@{ own = $true; key = $true; glass = $false }); [IO.File]::WriteAllText("$env:USERPROFILE\.soleira\config.json", ($c | ConvertTo-Json -Depth 9))
$n = Has 'menu: glass after'; $o = Has 'menu: open'; Tap 'Start'; Until 'turned off, it opens' { (Has 'menu: open') -gt $o } 3; Start-Sleep 1; Say 'and stays frosted' ((Has 'menu: glass after') -eq $n); See "glass-$of-off" 1000
Quit; Say 'the Explorer never fell' ((Falls) -eq $falls)
if ($dark) { Theme 1 }
Diary | Where-Object { $_ -match 'menu:|slow' } | Select-Object -Last 14
