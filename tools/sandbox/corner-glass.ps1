# The glass and the size that only the corner of the clock has: photos to look at, and what the piece in the Explorer answered.
. C:\soleira\out\soleira.ps1
. C:\soleira\out\dock.ps1
$falls = Falls
function Corner($n, [string[]]$a) { Order $a; Start-Sleep -Milliseconds 1000; See "own-$n" 110; $l = @(Diary | Where-Object { $_ -match 'tray: Some' })[-1]; "$n $($l -replace '^.*tray: Some', '')" }
Go 200 200; Open; Until 'the dock is there' { Seats } 8; Start-Sleep 1
Corner 'dock' '--style', 'dock-glass'
Corner 'space' '--set', 'default=1,tray-space=14'
Corner 'tight' '--set', 'default=1,tray-space=-6,tray-pad=26,tray-tail=26'
Corner 'red' '--set', 'default=1,tray-color=#8a2a20,tray-opacity=0.8'
Corner 'clear' '--set', 'default=1,tray-clear=1,tray-blur=0,tray-refraction=2,tray-shine=2'
Corner 'milk' '--set', 'default=1,tray-blur=30,tray-refraction=0,tray-shine=0'
Corner 'big' '--set', 'default=1,tray-scale=2', '--hide', 'keyboard,clock,date,bell,desktop'
Corner 'big-space' '--set', 'default=1,tray-scale=2,tray-space=10,tray-tail=12', '--hide', 'keyboard,clock,date,bell,desktop'
Corner 'halo' '--set', 'default=1,tray-glass=off'
Corner 'no-halo' '--set', 'default=1,tray-glass=off,tray-halo=0', '--hide', 'none'
Quit; Original 'own-quit'
Say 'the Explorer never fell' ((Falls) -eq $falls)
Diary | Where-Object { $_ -match 'failed [1-9]|error|panick' } | Select-Object -Last 5
