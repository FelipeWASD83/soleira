# The Windows key with something in full screen: the menu that opens has to be ours, and closing it gives the keyboard back.
. C:\soleira\out\soleira.ps1
. C:\soleira\out\dock.ps1
function Has($what) { @(Diary | Where-Object { $_ -match $what }).Count }
function Mine { (Front) -eq 'Soleira.Menu' }
function Win { [N.P]::keybd_event(0x5B, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 60; [N.P]::keybd_event(0x5B, 0, 2, [IntPtr]::Zero) }
$falls = Falls
Go 200 600; Open; Until 'the dock is there' { Seats } 8; Until 'the menu waits' { Has 'menu: waiting' } 12; Order '--style', 'dock-glass'; Start-Sleep 2
foreach ($kind in 'full', 'game') {
    $w = Window $kind 13; Until "$kind has the screen" { (Front) -match 'WindowsForms' } 8; Start-Sleep -Milliseconds 1500; See "sf-$kind-0" 900
    Win; Until "the key opens ours over it, $kind" { Mine } 3; Start-Sleep -Milliseconds 1000; Say 'and not the one of Windows' (Mine) (Front); See "sf-$kind-1" 900
    Win; Start-Sleep -Milliseconds 900; Say 'closed, the keyboard goes back to it' ((Front) -match 'WindowsForms') (Front); Start-Sleep -Milliseconds 900; See "sf-$kind-2" 900
    $w.WaitForExit(15000) | Out-Null; Start-Sleep 1
}
Say 'the Explorer never fell' ((Falls) -eq $falls)
Quit
Diary | Where-Object { $_ -match 'menu|slow|Start over|dock (comes|goes)|covered|awake' } | Select-Object -Last 40
