# The way back of a dock that is away: the edge at once, the strip beside it when the pointer is slow, and clicks there are of the window.
. C:\soleira\out\soleira.ps1
. C:\soleira\out\dock.ps1
function Told($what) { @(Diary | Where-Object { $_ -match $what }).Count }
function Away { Go 200 500; Until 'it goes' { (Told 'dock goes') -gt (Told 'dock comes') } 4; Start-Sleep -Milliseconds 500 }
Go 200 600; Open; Until 'the dock is there' { Seats } 8; $m = Window max 45; Until 'it goes with a maximized window' { Told 'dock goes' } 12; Start-Sleep 1
$n = Told 'dock comes'; Slide 900 700 940 ($h - 1) 8; Go 960 700; Until 'touching the edge and leaving brings it' { (Told 'dock comes') -gt $n } 1; Away
$n = Told 'dock comes'; Go 900 ($h - 9); Until 'a little above it, resting' { (Told 'dock comes') -gt $n } 1; Away
Go 900 ($h - 9); Start-Sleep -Milliseconds 20; Say 'the strip leaves the clicks to the window' ((Under 900 ($h - 9)) -match 'Forms') (Under 900 ($h - 9)); Away
$n = Told 'dock comes'; Go 900 ($h - 60); Start-Sleep 1; Say 'far from there nothing comes' ((Told 'dock comes') -eq $n)
$n = Told 'dock comes'; Go 300 ($h - 1); Until 'the edge, far from the dock' { (Told 'dock comes') -gt $n } 1; Go 300 ($h - 40); Until 'and it goes with the pointer still down there' { (Told 'dock goes') -gt (Told 'dock comes') } 4
Go 200 300; $p = (Ours)[0]; $c = $p.TotalProcessorTime; Start-Sleep 5; $p.Refresh(); "cpu while away: $([math]::Round(($p.TotalProcessorTime - $c).TotalMilliseconds / 50, 2))% of a core"
$m | Stop-Process; Quit
