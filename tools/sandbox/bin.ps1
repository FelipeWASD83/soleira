# A file dragged from another program and let go on the bin, five times.
. C:\soleira\out\soleira.ps1
. C:\soleira\out\dock.ps1
CloseFolders; Go 200 600; Open; Until 'the dock is there' { Seats } 8; Start-Sleep 1
$env:DRAG_FILE = 'C:\proof\to-the-bin.txt'
$w = Window 'drag' 45; Until 'there is a window to drag from' { (Under 300 350) -match 'WindowsForms' } 9; Start-Sleep 1
1..5 | ForEach-Object {
    'x' | Set-Content $env:DRAG_FILE
    Go 300 350; Start-Sleep -Milliseconds 300; Press left; Start-Sleep -Milliseconds 120; $t = Seat 'Trash'; Slide 300 350 $t[0] $t[1] 40; Start-Sleep -Milliseconds 700
    $p = [Windows.Forms.Cursor]::Position; "at $($p.X),$($p.Y), the bin was at $t and is at $(Seat 'Trash'), under it $(Under $p.X $p.Y)"
    if ($_ -eq 1) { See 'bin-over' 320 }; Press left $true
    Until 'a file let go on the bin goes there' { -not (Test-Path $env:DRAG_FILE) } 3; Go 200 600; Start-Sleep 1
}
Diary | Where-Object { $_ -match 'let go|bin|trash|took|slow' -and $_ -notmatch 'seats|programs' }
Quit; $w | Stop-Process -Force -ErrorAction SilentlyContinue; "falls: $(Falls)"
