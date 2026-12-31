# The program of a wallpaper that moves gives a black picture for a moment. Under it Windows has another wallpaper, of other
# colors, that nobody sees: it must never color the bar.
. C:\soleira\out\soleira.ps1
. C:\soleira\out\stage.ps1
function Last { "$(Diary | Select-String 'colors of the wallpaper' | Select-Object -Last 1)" }
function Colors { @(Diary | Select-String 'colors of the wallpaper').Count }
function Black($ms) { $w.BackColor = [Drawing.Color]::Black; Pause $ms }
Paper 'neon'; $w = Under; Sea 150 60 20 1500
Tells '--style', 'color'; Open; Sea 150 60 20 5000; $was = Last
Say 'the color is of the one that moves' ((Colors) -eq 1 -and $was -match 'gray: false') $was
Black 23000; Say 'black for a moment changes nothing' ((Colors) -eq 1) (Last)
Quit; Open; Black 4500; Say 'opened while it is black, there is no color of the hidden one' ((Last) -match 'gray: true') (Last)
Sea 150 60 20 8000; $now = Last; Say 'and soon it has the right one' (($now -replace '^.*first') -eq ($was -replace '^.*first') -or $now -match 'gray: false') $now
$w.Close(); Quit
"falls: $(Falls)"
