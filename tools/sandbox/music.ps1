# The bar in the color of the cover: one song, twenty that go by, one without a cover, and silence.
. C:\soleira\out\soleira.ps1
. C:\soleira\out\stage.ps1
function Play([string[]]$a) { Start-Process $exe -ArgumentList (@('play') + $a) -PassThru -WindowStyle Hidden }
function Songs { @(Diary | Select-String 'colors of what is playing').Count }
function Last { "$(Diary | Select-String 'colors of what is playing' | Select-Object -Last 1)" }
Tells '--style', 'color'; Tells '--set', 'music=on'; Open; Pause 5000; Shot 'quiet'
$n = Songs; $p = Play 7, '"#D01030"'; Pause 5800; Say 'a song gives its color' ((Songs) -gt $n) (Last); Shot 'song-red'; $d = Same 'quiet' 'song-red'; Say 'and the bar wears it' ($d -gt 20000) "$d points"
while (-not $p.HasExited) { Pause 50 }; Pause 5500; Shot 'silence'; $d = Same 'quiet' 'silence'; Say 'the player closed: the color of before' ($d -lt 900) "$d points"
$many = 1..19 | ForEach-Object { '"#{0:X2}{1:X2}{2:X2}"' -f (($_ * 67) % 256), (($_ * 131) % 256), (($_ * 29) % 256) }
$n = Songs; $p = Play (@(0.25) + $many + @('"#1040E0"') + (1..20 | ForEach-Object { '"#1040E0"' })); Pause 9000
Say 'twenty songs in five seconds do not chase each other' (((Songs) - $n) -in 1..6) "$((Songs) - $n) colors"; Shot 'song-blue'; Last
while (-not $p.HasExited) { Pause 50 }
$p = Play 5, '"#10A040"', 'none', 'stop'; Pause 4600; Shot 'song-green'; Pause 6000; Shot 'no-cover'; $d = Same 'quiet' 'no-cover'; Say 'without a cover it goes back' ($d -lt 900) "$d points"
while (-not $p.HasExited) { Pause 50 }; Pause 1500; Shot 'stopped'; $d = Same 'quiet' 'stopped'; Say 'and stays there when it stops' ($d -lt 900) "$d points"
Tells '--set', 'music=off'; $n = Songs; $p = Play 3, '"#D01030"'; Pause 2500; Say 'turned off, nobody listens' ((Songs) -eq $n)
while (-not $p.HasExited) { Pause 50 }
Quit; Pause 800; Original 'played-back'
"slow turns: $(@(Diary | Select-String 'a slow turn').Count)"
"falls: $(Falls)"
