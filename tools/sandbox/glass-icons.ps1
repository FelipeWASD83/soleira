# The icons in glass and as they are, changed with the dock on the screen.
. C:\soleira\out\soleira.ps1
. C:\soleira\out\dock.ps1
Go 200 200; Open; Until 'the dock is there' { Seats } 8
Order @('--style', 'dock-glass', '--glass-icons', 'on'); Start-Sleep 3; See 'icons-glass' 160
Order @('--glass-icons', 'off'); Start-Sleep 3; See 'icons-plain' 160
Order @('--glass-icons', 'on', '--icon', 'start=house'); Start-Sleep 3; See 'icons-house' 160
Quit; Start-Sleep 1; Original 'icons-back'
"falls: $(Falls)"
