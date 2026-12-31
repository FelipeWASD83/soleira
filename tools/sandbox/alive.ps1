# A wallpaper that moves, of another program: always the same sea first, and then another place. And what the color costs.
. C:\soleira\out\soleira.ps1
. C:\soleira\out\stage.ps1
function Colors { @(Diary | Select-String 'colors of the wallpaper').Count }
function Frames { $s = 0; Diary | Select-String ': (\d+) frames' | ForEach-Object { $s += [int]$_.Matches[0].Groups[1].Value }; $s }
function Tone { Shot 'tone'; $b = New-Object Drawing.Bitmap "$out\tone.png"; $c = $b.GetPixel(300, 120); $b.Dispose(); $c }
Paper 'dark'; Fresh; Shot 'original'; Tells '--style', 'color'; Open; Pause 7000
$cpu = { $s = 0; Ours | ForEach-Object { $s += $_.TotalProcessorTime.TotalMilliseconds }; $s }
$c = & $cpu; $f = Frames; Pause 8000; $c = (& $cpu) - $c; $f = (Frames) - $f
Say 'a still wallpaper costs nothing' ($c -lt 40 -and $f -eq 0) "$c ms of processor in 8 s, $f frames"
"memory: $((Ours | ForEach-Object { [int]($_.PrivateMemorySize64 / 1MB) }) -join ' + ') MB"
# from one color to the other, seen from outside
Paper 'neon'; $all = @(); $e = [Diagnostics.Stopwatch]::StartNew(); while ($e.ElapsedMilliseconds -lt 5500) { $t = Tone; $all += , @($e.ElapsedMilliseconds, $t.R, $t.G, $t.B); Pause 40 }
$step = 0; for ($i = 1; $i -lt $all.Count; $i++) { $step = [math]::Max($step, [math]::Max([math]::Abs($all[$i][1] - $all[$i - 1][1]), [math]::Max([math]::Abs($all[$i][2] - $all[$i - 1][2]), [math]::Abs($all[$i][3] - $all[$i - 1][3])))) }
$whole = [math]::Abs($all[-1][3] - $all[0][3]); $moving = @(1..($all.Count - 1) | Where-Object { "$($all[$_][1..3])" -ne "$($all[$_ - 1][1..3])" })
Say 'the color takes its time' ($moving.Count -ge 5 -and $step -le $whole / 3) "blue goes $whole steps, at most $step at once, $($moving.Count) of $($all.Count) photos moved, from $($all[$moving[0]][0]) to $($all[$moving[-1]][0]) ms"
# the one that moves
$w = Under
[void][N.D]::SystemParametersInfo(20, 0, "$env:TEMP\paper-neon.bmp", 3); Sea 20 90 150 6000; & $exe shot "$out\sea.png" way=gdi tall=400 | Out-Null
Say 'it is known that it moves' ("$(Diary | Select-String 'it moves' | Select-Object -Last 1)" -match 'true') "$(Diary | Select-String 'it moves' | Select-Object -Last 1)"
$n = Colors; Sea 20 90 150 23000; Say 'the same sea is always the same color' ((Colors) -eq $n) "$((Colors) - $n) changes"
$n = Colors; Sea 190 90 30 23000; Say 'another place is another color' ((Colors) -eq $n + 1) "$((Colors) - $n) changes"
$w.Close(); Paper 'dark'; Pause 1500; Quit; Rest; Original 'alive-back'
"slow turns: $(@(Diary | Select-String 'a slow turn').Count)"
"falls: $(Falls)"
