# The icons of Windows that become drawings of ours: by the menu of the dock, by order, and back.
. C:\soleira\out\soleira.ps1
. C:\soleira\out\dock.ps1
function Look($k) { $l = (Config).dock.looks; if ($l) { $l.$k } }
function Key($k) { [Windows.Forms.SendKeys]::SendWait("{$k}"); Start-Sleep -Milliseconds 160 }
CloseFolders; Go 200 600; Open; Until 'the dock is there' { Seats } 8; Start-Sleep 1
See 'icons-0' 260
$s = Seat 'Start'; $e = Seat 'Explorer'; $x = [int](($s[0] + $e[0]) / 2)
Go $x $s[1]; Start-Sleep -Milliseconds 500; Click right; Start-Sleep -Milliseconds 700; See 'icons-1' 520
Key DOWN; Key ENTER; Start-Sleep 1; See 'icons-2' 520
Key RIGHT; Key RIGHT; Key ENTER; Until 'the menu puts a house on Start' { (Look 'start') -eq 'house' }
Start-Sleep 1; See 'icons-3' 520; Key ESC; Go 200 600; Start-Sleep 1; See 'icons-4' 260
Tap 'Trash' right; Start-Sleep -Milliseconds 700; Key UP; Key ENTER; Start-Sleep 1; See 'icons-5' 520
Key RIGHT; Key RIGHT; Key RIGHT; Key ENTER; Until 'and a campfire on the bin' { (Look 'trash') -eq 'campfire' }; Key ESC; Go 200 600; Start-Sleep 1
Order '--icon', 'files=box,start=rocket'; Start-Sleep 1; See 'icons-6' 260
Say 'the order did it' ((Look 'files') -eq 'box' -and (Look 'start') -eq 'rocket')
Tap 'Explorer'; Until 'the box opens the Explorer' { @(Folders).Count -eq 1 } 8; Start-Sleep 1; See 'icons-7' 260; CloseFolders; Go 200 600
Order '--icon', 'files=windows,start=windows,trash=windows'; Start-Sleep 1; See 'icons-8' 260
Say 'and back to the ones of Windows' ((Same 'dock-icons-0' 'dock-icons-8') -lt 400) "$(Same 'dock-icons-0' 'dock-icons-8') points differ"
Diary | Where-Object { $_ -match 'picked|refused|not drawn|slow' }
Quit; Original 'icons-back'; "falls: $(Falls)"
