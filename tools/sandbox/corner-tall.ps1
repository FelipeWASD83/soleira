# The glass of the corner until the height of the dock: photos, and it has to go away with the dock when a window has text under it.
if ($args -contains 'dark') { $dark = $true }
. C:\soleira\out\soleira.ps1
. C:\soleira\out\dock.ps1
if ($dark) { Theme 0; Start-Sleep 2 }
$falls = Falls
function Tall($n, [string[]]$a) { Order $a; Start-Sleep -Milliseconds 1100; See "tall-$n" 130 }
Go 200 200; Open; Until 'the dock is there' { Seats } 8; Order '--style', 'dock-glass'; Start-Sleep 1
$one = 'default=1,icons=39,tray-scale=1.1'
Tall '46' '--set', "$one,tray-height=46", '--hide', 'keyboard,clock,date,bell,desktop'
Tall '55' '--set', "$one,tray-height=55"
Tall 'dock' '--set', "$one,tray-height=110"
Tall 'small' '--set', "$one,tray-height=110,tray-lift=-6"
Tall 'big-icons' '--set', 'default=1,icons=60,tray-scale=1.6,tray-height=110'
Tall 'two' '--set', 'default=1,tray-height=110', '--hide', 'none'
Tall 'gap' '--set', 'default=1,tray-height=110,gap=20,height=60'
$c = Config; $c.dock | Add-Member -Force onlyCovering $true; [IO.File]::WriteAllText("$env:USERPROFILE\.soleira\config.json", ($c | ConvertTo-Json -Depth 9))
Order '--set', "$one,tray-height=110"; Start-Sleep 1
$w = Start-Process powershell -PassThru -WindowStyle Hidden -ArgumentList "-ExecutionPolicy Bypass -File $out\window.ps1 text 16"
Start-Sleep 6; See 'tall-window' 130; Start-Sleep 5; See 'tall-gone' 130; $w.WaitForExit(12000) | Out-Null; Start-Sleep 2; See 'tall-back' 130
Quit; Original 'tall-quit'; Say 'the Explorer never fell' ((Falls) -eq $falls)
if ($dark) { Theme 1 }
Diary | Where-Object { $_ -match 'failed [1-9]|error|panick' } | Select-Object -Last 5
