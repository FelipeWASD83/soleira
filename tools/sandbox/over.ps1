# A dock over the windows: they fill the whole monitor, it goes away while one of them does, and comes with the pointer.
. C:\soleira\out\soleira.ps1
. C:\soleira\out\dock.ps1
Add-Type -Namespace N -Name A -MemberDefinition '[StructLayout(LayoutKind.Sequential)] public struct B { public int l, t, r, b; } [DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint a, uint b, ref B c, uint d); [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, IntPtr t); [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out B r);'
function Area { $b = New-Object N.A+B; [void][N.A]::SystemParametersInfo(0x30, 0, [ref]$b, 0); $b.b }
function BarTop { $b = New-Object N.A+B; [void][N.A]::GetWindowRect([N.A]::FindWindow('Shell_TrayWnd', [IntPtr]::Zero), [ref]$b); $b.t }
$home0 = BarTop; $area0 = Area
Go 200 600; Open; Until 'the dock is there' { Seats } 8; Start-Sleep 1
Until 'windows may use the whole monitor' { (Area) -eq $h } 3
See 'over-0' 160; $s = Seat 'Start'; $e = Seat 'Explorer'
$m = Window max 60; Until 'the dock goes with a maximized window' { (BarTop) -ge ($h - 1) } 12; Start-Sleep -Milliseconds 700; See 'over-1-away' 160
Say 'the window has the whole monitor' ((Under $s[0] $s[1]) -match 'Forms') "$(Under $s[0] $s[1]), $(Under 30 ($h - 20)), $(Under ($w - 60) ($h - 20))"
Go 900 ($h - 1); Until 'the edge brings it' { (BarTop) -eq $home0 } 2; Start-Sleep -Milliseconds 700; See 'over-2-back' 160
Say 'it is over the window' ((Under $e[0] $e[1]) -match 'Soleira') "$(Under $e[0] $e[1])"
Go $e[0] $e[1]; Start-Sleep 2; Say 'it stays while somebody is on it' ((BarTop) -eq $home0)
Go 200 600; Until 'and goes after' { (BarTop) -ge ($h - 1) } 3
# the clock corner answers like in Windows
foreach ($x in @{ n = 'hidden icons'; at = 263 }, @{ n = 'net and sound'; at = 168 }, @{ n = 'clock'; at = 80 }) {
    Go 900 ($h - 1); Start-Sleep -Milliseconds 800; $f = Front; Go ($w - $x.at) ($h - 28); Start-Sleep -Milliseconds 300; Click left; Start-Sleep -Milliseconds 900
    Say "the $($x.n) answers" ((Front) -match 'Overflow|ControlCenter|CoreWindow') "$f -> $(Front)"; Say '  and the bar stays with it' ((BarTop) -eq $home0)
    [Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep -Milliseconds 400; Go 200 600; Click left; Start-Sleep -Milliseconds 900
}
Keys @(0x5B); Start-Sleep -Milliseconds 1200; Say 'Start brings it' ((BarTop) -eq $home0) "$(Front)"; Keys @(0x5B); Start-Sleep 1
$m | Stop-Process; Until 'it comes when the window ends' { (BarTop) -eq $home0 } 4; 1..5 | ForEach-Object { See "over-wake-$_" 160; Start-Sleep -Milliseconds 250 }; Start-Sleep 1; Click left; Start-Sleep 1; See 'over-3' 160
Say 'the same dock' ((Same 'dock-over-0' 'dock-over-3') -lt 3000) "$(Same 'dock-over-0' 'dock-over-3') points differ"
# killed while it is away: the watcher gives the bar and its room back
$m = Window max 25; Until 'away again' { (BarTop) -ge ($h - 1) } 12
Ours | Select-Object -First 1 | Stop-Process -Force; Until 'killed: the bar is in its place' { (BarTop) -eq $home0 } 5; Until '  and has its room' { (Area) -eq $area0 } 5
$m | Stop-Process; Start-Sleep 1; Click left; Start-Sleep 1; Original 'over-killed'
Open; Until 'open again' { (Area) -eq $h } 8; Start-Sleep 1; Quit; Until 'quit: the room is back' { (Area) -eq $area0 } 4; Start-Sleep 1; Original 'over-back'; "falls: $(Falls)"
Diary | Where-Object { $_ -match 'took|slow|refused|no dock|dock (comes|goes)|may go' } | Select-Object -Last 25
