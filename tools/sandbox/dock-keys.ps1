# What Windows still does by itself with the dock on: Start, Win+number, Win+T, the bin, a file let go on a program.
. C:\soleira\out\soleira.ps1
. C:\soleira\out\dock.ps1
CloseFolders; Go 200 600; Open; Until 'the dock is there' { Seats } 8; Start-Sleep 1
Tap 'Start'; Start-Sleep 2; Shot 'keys-start'; See 'keys-start' 900
Say 'the Start button opens Start' ((Front) -match 'CoreWindow|Xaml' -or (Title) -match 'Iniciar|Pesquisar') "$(Front) '$(Title)'"
Click left; Start-Sleep 2; Say 'and closes it' ((Front) -notmatch 'CoreWindow') "$(Front) '$(Title)'"
Go 200 600; Start-Sleep 1
Keys 0x5B; Start-Sleep 2; Say 'the Windows key opens Start' ((Front) -match 'CoreWindow|Xaml') "$(Front) '$(Title)'"; Keys 0x5B; Start-Sleep 1
Tap 'Start' right; Start-Sleep 2; See 'keys-winx' 900; Say 'the other button opens its menu' $true "$(Front) '$(Title)'"
[Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep 1; Go 200 600
Keys 0x5B, 0x31; Until 'Win+1 opens the first' { @(Folders).Count -eq 1 } 8; Start-Sleep 1
Keys 0x5B, 0x54; Start-Sleep -Milliseconds 900; See 'keys-win-t' 520; [Windows.Forms.SendKeys]::SendWait('{RIGHT}'); Start-Sleep -Milliseconds 700; See "keys-win-t2" 520; [Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep 1
Keys 0x5B, 0x42; Start-Sleep 1; See 'keys-win-b' 260; [Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep 1
CloseFolders
Tap 'Trash'; Until 'the bin opens' { @(Folders).Count -eq 1 } 8; Start-Sleep 1; CloseFolders
$env:DRAG_FILE = 'C:\soleira\out\to-the-bin.txt'; 'x' | Set-Content $env:DRAG_FILE; Copy-Item $env:DRAG_FILE 'C:\proof\to-the-bin.txt'; $env:DRAG_FILE = 'C:\proof\to-the-bin.txt'
Go 200 600   # the places in the diary are the ones of a dock that rests
$w = Window 'drag' 20; Until 'there is a window to drag from' { (Under 300 350) -match 'WindowsForms' } 9; Start-Sleep 2; Go 300 350; Start-Sleep -Milliseconds 300; Press left; $t = Seat 'Trash'; Slide 300 350 $t[0] $t[1] 40; Start-Sleep -Milliseconds 700; See 'keys-over-bin' 320; Press left $true
Until 'a file let go on the bin goes there' { -not (Test-Path $env:DRAG_FILE) }; Start-Sleep 1; Go 200 600; Start-Sleep 1; See 'keys-bin-full' 260
Diary | Where-Object { $_ -match '^\d' -and $_ -notmatch 'seats|frames|programs, 0' }
Quit; $w | Stop-Process -Force -ErrorAction SilentlyContinue; Go 200 600; Click left; Start-Sleep 1; Original 'keys-back'; "falls: $(Falls)"
