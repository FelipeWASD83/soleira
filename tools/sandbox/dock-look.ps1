# Photographs the dock in the Sandbox: at rest, under the pointer, with the windows of a program and with a menu.
#   dock-look.ps1 [name=x] [style=dock-frosted] [set=icons=52] [theme=light|dark] [wall=dark|light|text] [open=2] [forms=fifty] [on=Explorer]
. C:\soleira\out\soleira.ps1
$of = @{ name = 'a'; open = 2; on = 'Explorer' }; $args | ForEach-Object { $k, $v = $_ -split '=', 2; $of[$k] = $v }
. C:\soleira\out\dock.ps1
$was = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize').SystemUsesLightTheme
if ($of.theme) { Theme ([int]($of.theme -eq 'light')) }
if ($of.wall) { $v = Start-Process $exe -ArgumentList 'wall', $of.wall, 'seconds=40' -PassThru -WindowStyle Hidden; Start-Sleep 2 }
for ($i = 0; $i -lt [int]$of.open; $i++) { Start-Process explorer.exe @('C:\Windows', 'C:\Users', 'C:\')[$i % 3]; Start-Sleep -Milliseconds 900 }
if ($of.forms) { [void](Window $of.forms 30); Start-Sleep 3 }
Go 200 200
Open; Start-Sleep 4
if ($of.style) { $a = @('--style', $of.style); if ($of.set) { $a += '--set', $of.set }; Order $a; Start-Sleep 3 }
See "$($of.name)-rest" 260
$s = Seat $of.on
"$($of.on) is at $s"
Go $s[0] $s[1]; Start-Sleep -Milliseconds 330; See "$($of.name)-tip" 420
Start-Sleep -Milliseconds 900; See "$($of.name)-peek" 520
Click 'right'; Start-Sleep -Milliseconds 900; See "$($of.name)-menu" 820
[Windows.Forms.SendKeys]::SendWait('{ESC}'); Go 200 200; Start-Sleep 1
Quit; CloseFolders; Go 200 200; if ($of.theme) { Theme $was; Start-Sleep 2 }; Start-Sleep 1; Original "$($of.name)-back"
"falls: $(Falls)"
Diary
