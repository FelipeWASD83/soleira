# A dock that only leaves when it is in the way: a maximized window that is empty there, then with words, then empty again.
. C:\soleira\out\soleira.ps1
. C:\soleira\out\dock.ps1
Add-Type -Namespace N -Name A -MemberDefinition '[StructLayout(LayoutKind.Sequential)] public struct B { public int l, t, r, b; } [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, IntPtr t); [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out B r);'
function BarTop { $b = New-Object N.A+B; [void][N.A]::GetWindowRect([N.A]::FindWindow('Shell_TrayWnd', [IntPtr]::Zero), [ref]$b); $b.t }
$home0 = BarTop
[IO.File]::WriteAllText("$env:USERPROFILE\.soleira\config.json", (@{ on = $true; proven = @($build); dock = @{ onlyCovering = $true } } | ConvertTo-Json -Depth 9))
Go 200 600; Open; Until 'the dock is there' { Seats } 8; Start-Sleep 1
$m = Window text 24; Until 'the window came' { (Front) -match 'Forms' } 12
Start-Sleep 3; Say 'with nothing under it, it stays' ((BarTop) -eq $home0); See 'under-0' 160
Until 'words come, and it goes' { (BarTop) -ge ($h - 1) } 7; Start-Sleep -Milliseconds 700; See 'under-1' 160
Go 900 ($h - 1); Until 'the edge brings it' { (BarTop) -eq $home0 } 2; Go 200 600; Until 'and it goes again' { (BarTop) -ge ($h - 1) } 3
Until 'the words leave, and it comes back' { (BarTop) -eq $home0 } 9; Start-Sleep 2; Say 'and stays' ((BarTop) -eq $home0)
$m | Stop-Process; Start-Sleep 1; Quit; Start-Sleep 1; Original 'under-back'
Diary | Where-Object { $_ -match 'under|slow|dock (comes|goes)' } | Select-Object -Last 20
