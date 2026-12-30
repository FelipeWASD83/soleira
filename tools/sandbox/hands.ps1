# The hand of a person on the dock: clicks, menus, windows, dragging, files. Only in the Sandbox.
. C:\soleira\out\soleira.ps1
. C:\soleira\out\dock.ps1
CloseFolders
$before = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Taskband' -ErrorAction SilentlyContinue).Favorites -join ','
Go 200 200; Open; Until 'the dock is there' { Seats } 8
Start-Sleep 1
"-- one window"
Tap 'Explorer'; Until 'a click opens a program' { @(Folders).Count -eq 1 -and (Front) -eq 'CabinetWClass' } 8
Start-Sleep 1
$one = [N.M]::GetForegroundWindow()
Click left; Until 'another one puts it away' { [N.M]::IsIconic($one) }
Start-Sleep -Milliseconds 500; Click left; Until 'and another brings it back' { -not [N.M]::IsIconic($one) -and [N.M]::GetForegroundWindow() -eq $one }
"-- many windows"
Start-Sleep -Milliseconds 500; Click middle; Until 'the middle button opens another window' { @(Folders).Count -eq 2 } 8
Start-Sleep 1; $two = [N.M]::GetForegroundWindow()
Click left; Until 'with two, a click goes to the other' { $f = [N.M]::GetForegroundWindow(); $f -ne $two -and (Front) -eq 'CabinetWClass' }
Start-Sleep -Milliseconds 500; Click left; Until 'and comes back' { [N.M]::GetForegroundWindow() -eq $two }
"-- their pictures"
Go 200 600; Start-Sleep 1; $s = Seat 'Explorer'; Go $s[0] $s[1]; Start-Sleep 1; See 'hands-peek' 520
$y = $s[1] - 190
Say 'the pictures take the mouse' ((Under ($s[0] - 100) $y) -eq 'SoleiraHand') (Under ($s[0] - 100) $y)
Slide $s[0] $s[1] ($s[0] - 100) $y 10; Start-Sleep -Milliseconds 300; See 'hands-hot' 520
$was = [N.M]::GetForegroundWindow(); Click left; Start-Sleep -Milliseconds 700; $a = [N.M]::GetForegroundWindow()
Go 200 600; Start-Sleep 1; Go $s[0] $s[1]; Start-Sleep 1; Slide $s[0] $s[1] ($s[0] + 100) $y 10; Click left; Start-Sleep -Milliseconds 700; $b = [N.M]::GetForegroundWindow()
Say 'each picture brings its own window' ($a -ne $b -and (Front) -eq 'CabinetWClass') "$a $b"
Go 200 600; Start-Sleep 1; Go $s[0] $s[1]; Start-Sleep 1; Slide $s[0] $s[1] ($s[0] + 100) $y 10; Click middle
Until 'the middle button on a picture closes it' { @(Folders).Count -eq 1 }
"-- order and place"
Go 200 600; Start-Sleep 1
$e = Seat 'MSEdge'; $s = Seat 'Explorer'
Go $s[0] $s[1]; Start-Sleep -Milliseconds 300; Press left; Slide $s[0] $s[1] ($e[0] + 25) ($e[1] - 20); See 'hands-drag' 420; Start-Sleep -Milliseconds 200; Press left $true
Until 'dragging changes the order' { ((Config).dock.pins.id -join ' ') -eq 'MSEdge Microsoft.Windows.Explorer' }
Start-Sleep -Milliseconds 800; Go 200 600; Start-Sleep 1; See 'hands-order' 260
$e = Seat 'MSEdge'; Go $e[0] $e[1]; Start-Sleep -Milliseconds 300; Press left; Slide $e[0] $e[1] ($e[0] - 60) ($e[1] - 320); See 'hands-off' 520; Press left $true
Until 'dragging it out lets it go' { ((Config).dock.pins.id -join ' ') -eq 'Microsoft.Windows.Explorer' }
Go 200 600; Start-Sleep 1; Say 'and it is not there' (-not (Seat 'MSEdge')); See 'hands-gone' 260
$now = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Taskband' -ErrorAction SilentlyContinue).Favorites -join ','
Say 'what is pinned on the bar of Windows did not change' ($now -eq $before)
"-- a menu with the keyboard"
Tap 'Explorer' right; Start-Sleep -Milliseconds 700; See 'hands-menu' 820
[Windows.Forms.SendKeys]::SendWait('{UP}{UP}'); Start-Sleep -Milliseconds 200; [Windows.Forms.SendKeys]::SendWait('{ENTER}')
Until 'the line above the last closes the window' { @(Folders).Count -eq 0 }
"-- the click goes through beside it"
Go 200 600; Start-Sleep 1; $s = Seat 'Start'; $t = Seat 'Trash'
$p = "$($s[0] - 90) $($t[0] + 90)"; Say 'to the sides and above there is nothing of ours' (-not ((Under ($s[0] - 90) $s[1]) + (Under ($t[0] + 90) $s[1]) + (Under $s[0] ($s[1] - 80)) -match 'Soleira')) "$(Under ($s[0] - 90) $s[1]) $(Under $s[0] ($s[1] - 80))"
Say 'and on it there is' ((Under $s[0] $s[1]) -eq 'SoleiraHand')
"falls: $(Falls)"
Diary | Where-Object { $_ -notmatch 'seats|frames|programs, 0' }
CloseFolders; Quit; Go 200 600; Start-Sleep 1; Original 'hands-back'
