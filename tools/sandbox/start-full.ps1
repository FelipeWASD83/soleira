# The Windows key with something in full screen: the menu that opens has to be ours, the dock comes in front with it,
# and closing it gives the keyboard back and puts the dock behind again. The last turn has a maximized window behind, and the dock put away.
. C:\soleira\out\soleira.ps1
. C:\soleira\out\dock.ps1
function Has($what) { @(Diary | Where-Object { $_ -match $what }).Count }
function Mine { (Front) -eq 'Soleira.Menu' }
function Win { [N.P]::keybd_event(0x5B, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 60; [N.P]::keybd_event(0x5B, 0, 2, [IntPtr]::Zero) }
$falls = Falls
Go 200 600; Open; Until 'the dock is there' { Seats } 8; Until 'the menu waits' { Has 'menu: waiting' } 12; Order '--style', 'dock-glass'; Start-Sleep 2
function Dock { $s = Seat 'Start'; (Under $s[0] $s[1]) -match 'Soleira' }
foreach ($turn in 'full', 'game', 'tucked') {
    $kind = if ($turn -eq 'full') { 'full' } else { 'game' }
    if ($turn -eq 'tucked') { $b = Window 'text' 40; Until 'the dock goes away' { Has 'the dock goes' } 14 }
    $w = Window $kind 14; if ($turn -eq 'tucked') { Start-Sleep 4 }; Until "$turn has the screen" { (Front) -match 'WindowsForms' } 12; Start-Sleep -Milliseconds 1500; Say 'the dock is behind' (-not (Dock)); See "sf-$turn-0" 900
    Win; Until "the key opens ours over it, $turn" { Mine } 3; Until 'and the dock comes with it' { Dock } 2; Start-Sleep -Milliseconds 1000; Say 'they stay' ((Mine) -and (Dock)) (Front); See "sf-$turn-1" 900
    Win; Until 'closed, the dock goes back' { -not (Dock) } 1; Start-Sleep -Milliseconds 700; Say 'and stays there, and the keyboard goes back' ((Front) -match 'WindowsForms' -and -not (Dock)) (Front); See "sf-$turn-2" 900
    $w.WaitForExit(15000) | Out-Null; Start-Sleep 1; if ($turn -ne 'tucked') { Say 'without it the dock is there' (Dock) }
}
Say 'the Explorer never fell' ((Falls) -eq $falls)
Quit
Diary | Where-Object { $_ -match 'menu|slow|Start over|dock (comes|goes)|full screen|covered|awake' } | Select-Object -Last 40
