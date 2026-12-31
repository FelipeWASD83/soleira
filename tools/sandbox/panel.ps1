# What the bar does when Start, search and the panels of the corner open, behind a full screen, and with what the person chose.
. C:\soleira\out\soleira.ps1
. C:\soleira\out\stage.ps1
Tells '--style', 'islands-glass'; Open; Pause 5000
$f = Form 'one'; Pause 900
# Start, search, notifications and the quick panel, with the desktop free and with a window behind
foreach ($k in @(@('Start', 0x5B), @('search', 0x5B, 0x53), @('notifications', 0x5B, 0x4E), @('the quick panel', 0x5B, 0x41))) {
    $n = @(Scenes).Count; Keys ([byte[]]$k[1..9]); Pause 2200; Is "$($k[0]) opened" 'Panel' $n; & $exe shot "$out\panel-$($k[0] -replace ' ', '-').png" way=gdi tall=900 | Out-Null
    $n = @(Scenes).Count; Keys 0x1B; Pause 1600; Is "$($k[0]) closed" 'Free' $n
}
$f.WindowState = 'Maximized'; $f.Activate(); Pause 900; $n = @(Scenes).Count; Keys 0x5B; Pause 1800; Is 'Start over a window' 'Panel' $n
$n = @(Scenes).Count; Keys 0x1B; Pause 1200; Is 'and back to the window' 'Window' $n
$n = @(Scenes).Count; $f.WindowState = 'Normal'; Pause 1200

# full screen
$n = @(Scenes).Count; $full = Window 'full' 7; Up $full; Pause 1200; $asleep = @(Diary | Select-String 'covered, asleep').Count; Say 'full screen puts it to sleep' ($asleep -ge 1)
Say 'and there is nothing to change meanwhile' (@(Scenes).Count -eq $n)
while (-not $full.HasExited) { Pause 100 }; Pause 1500; Say 'awake again' ("$(Diary | Select-String 'awake$' | Select-Object -Last 1)" -ne '')

# the choices of the person
$f.WindowState = 'Maximized'; Pause 1200; Shot 'maximized'; $f.WindowState = 'Normal'; Tells '--when', 'window=color'; $f.WindowState = 'Maximized'; Pause 1800; Shot 'chosen'; $d = Same 'maximized' 'chosen'; Say 'the look that was chosen for a window' ($d -gt 20000) "$d points"
Tells '--when', 'window=auto,change=off'; Pause 2500; Shot 'steady'; $d = Same 'maximized' 'steady'; Say 'turned off, the glass stays under a window' ($d -gt 20000) "$d points"
$n = @(Scenes).Count; $f.WindowState = 'Normal'; Pause 1500; $f.WindowState = 'Maximized'; Pause 1500; Say 'and nothing changes any more' (@(Scenes).Count -eq $n) "said $(@(Scenes).Count - $n)"
$f.Close(); Quit; Start-Sleep 1; Original 'back'
"slow turns: $(@(Diary | Select-String 'a slow turn').Count)"
"falls: $(Falls)"
