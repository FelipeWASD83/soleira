# The dock on a bar that hides itself: comes with the pointer on the edge, stays while somebody is on it, goes after.
. C:\soleira\out\soleira.ps1
. C:\soleira\out\dock.ps1
Add-Type -Namespace N -Name B -MemberDefinition '[StructLayout(LayoutKind.Sequential)] public struct D { public int size; public IntPtr h; public uint m; public uint e; public int l, t, r, b; public IntPtr p; } [DllImport("shell32.dll")] public static extern IntPtr SHAppBarMessage(uint m, ref D d);'
function State { $d = New-Object N.B+D; $d.size = [Runtime.InteropServices.Marshal]::SizeOf($d); [int][N.B]::SHAppBarMessage(4, [ref]$d) }
Go 200 600; Open; Until 'the dock is there' { Seats } 8; Start-Sleep 1; See 'hide-0' 140
$s = Seat 'Start'; $e = Seat 'Explorer'; $x = [int](($s[0] + $e[0]) / 2)
Go $x $s[1]; Start-Sleep -Milliseconds 500; Click right; Start-Sleep -Milliseconds 700; [Windows.Forms.SendKeys]::SendWait('{UP}{ENTER}'); Go 200 600
Until 'the menu makes it hide' { (State) -band 1 } 4; "in front $(Front) '$(Title)'"; Start-Sleep 3; "in front $(Front) '$(Title)'"; See 'hide-1' 140
Say 'nothing of it is left on the screen' ((Under $s[0] $s[1]) -notmatch 'Soleira') "$(Under $s[0] $s[1])"
foreach ($i in 1..3) {
    Go $x 5000; Start-Sleep -Milliseconds 1200; See "hide-$i-shown" 140
    Say "$i it came whole" ((Same 'dock-hide-0' "dock-hide-$i-shown") -lt 3000) "$(Same 'dock-hide-0' "dock-hide-$i-shown") points differ"
    if ($i -eq 2) { Go $e[0] $e[1]; Start-Sleep 4; Say 'it stays while somebody is on it' ((Under $e[0] $e[1]) -match 'Soleira') "$(Under $e[0] $e[1])" }
    Go 200 600; Start-Sleep 3; See "hide-$i-gone" 140; Say "$i it went" ((Same 'dock-hide-1' "dock-hide-$i-gone") -lt 900) "$(Same 'dock-hide-1' "dock-hide-$i-gone") points differ"
}
Quit; Start-Sleep 2; Say 'the bar of Windows does not hide any more' (-not ((State) -band 1)) "$(State)"; Original 'dock-hide-back'; "falls: $(Falls)"
Diary | Where-Object { $_ -match 'took|slow|refused|no dock' }
