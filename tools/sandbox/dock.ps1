# For the batteries of the dock: the hand of a person, and where things are, as the diary tells.
Add-Type -Namespace N -Name M -MemberDefinition @'
[DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, IntPtr e);
[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
public struct P { public int x, y; }
[DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(P p);
[DllImport("user32.dll")] public static extern IntPtr GetAncestor(IntPtr h, uint f);
[DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
[DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, System.Text.StringBuilder s, int n);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr h, System.Text.StringBuilder s, int n);
'@
[void][N.M]::SetThreadDpiAwarenessContext([IntPtr](-4))   # places are pixels
Add-Type -A System.Windows.Forms
$w = [Windows.Forms.Screen]::PrimaryScreen.Bounds.Width; $h = [Windows.Forms.Screen]::PrimaryScreen.Bounds.Height
function See($n, $tall) { & $exe shot "$out\dock-$n.png" way=gdi "tall=$tall" | Out-Null }
function Go($x, $y) { [void][N.P]::SetCursorPos($x, $y); [N.M]::mouse_event(1, 0, 0, 0, [IntPtr]::Zero) }
function Press($b, $up) { $f = @{ left = 2, 4; right = 8, 16; middle = 32, 64 }[$b][[int][bool]$up]; [N.M]::mouse_event($f, 0, 0, 0, [IntPtr]::Zero) }
function Click($b) { Press $b; Start-Sleep -Milliseconds 40; Press $b $true }
function Front { $s = New-Object Text.StringBuilder 300; $f = [N.M]::GetForegroundWindow(); [void][N.M]::GetClassName($f, $s, 300); $s.ToString() }
function Title { $s = New-Object Text.StringBuilder 300; $f = [N.M]::GetForegroundWindow(); [void][N.M]::GetWindowText($f, $s, 300); $s.ToString() }
function Seats { @(Diary | Where-Object { $_ -match 'seats from' })[-1] }
# the middle of a thing of the dock on the screen, by a piece of its name
function Seat($name) {
    $l = Seats; if ($l -notmatch 'seats from (-?\d+),(-?\d+): (.*)$') { return $null }
    $ox = [int]$Matches[1]; $oy = [int]$Matches[2]
    foreach ($x in $Matches[3] -split ' ; ') { if ($x -like "*$name*=*" -and $x -match '=(-?\d+),(-?\d+)$') { return @(($ox + [int]$Matches[1]), ($oy + [int]$Matches[2])) } }
}
function Folders { @((New-Object -ComObject Shell.Application).Windows()) }
function CloseFolders { Folders | ForEach-Object { $_.Quit() }; Start-Sleep 1 }
function Under($x, $y) { $s = New-Object Text.StringBuilder 300; $p = New-Object N.M+P; $p.x = $x; $p.y = $y; $f = [N.M]::GetAncestor([N.M]::WindowFromPoint($p), 2); [void][N.M]::GetClassName($f, $s, 300); $s.ToString() }
# waits until something is true, and says how long it took
function Until($what, [scriptblock]$is, $most = 4) { $t = Get-Date; while (-not (& $is)) { if (((Get-Date) - $t).TotalSeconds -gt $most) { Say $what $false "after $most s"; return }; Start-Sleep -Milliseconds 60 }; Say $what $true "$([int]((Get-Date) - $t).TotalMilliseconds) ms" }
function Slide($x0, $y0, $x1, $y1, $n = 24) { 1..$n | ForEach-Object { Go ([int]($x0 + ($x1 - $x0) * $_ / $n)) ([int]($y0 + ($y1 - $y0) * $_ / $n)); Start-Sleep -Milliseconds 16 } }
function Tap($name, $b = 'left') { $s = Seat $name; if (-not $s) { Say "there is a $name" $false; return }; Go $s[0] $s[1]; Start-Sleep -Milliseconds 260; Click $b }
function Keys([byte[]]$k) { $k | ForEach-Object { [N.P]::keybd_event($_, 0, 0, [IntPtr]::Zero) }; [array]::Reverse($k); $k | ForEach-Object { [N.P]::keybd_event($_, 0, 2, [IntPtr]::Zero) } }
