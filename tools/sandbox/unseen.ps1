# Windows that are maximized, and taken from there, without ever being in front: nobody touched them, and the bar has to know.
. C:\soleira\out\soleira.ps1
. C:\soleira\out\stage.ps1
Add-Type -Namespace N -Name S -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c); [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();'
Add-Type -Namespace N -Name K2 -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f);'
Tells '--style', 'islands-glass'; Open; Pause 5000
$b = Start-Process powershell -PassThru -WindowStyle Hidden -ArgumentList '-ExecutionPolicy', 'Bypass', '-File', "$out\window.ps1", 'loose', 40; Up $b
$f = Form 'in front'; $f.Activate(); Pause 1200; $h = $b.MainWindowHandle
function Front { [N.S]::GetForegroundWindow() -ne $h }
$before = Front; $n = @(Scenes).Count; [void][N.S]::ShowWindow($h, 3)
# 3 also brings it to the front: the other one goes back there, and the state of this one changes behind it
Pause 900; Is 'maximized by somebody else' 'Window' $n
$f.Activate(); Pause 700; $n = @(Scenes).Count; [void][N.S]::ShowWindow($h, 4); $f.Activate(); Pause 1300; Is 'restored behind the one in front' 'Free' $n
foreach ($i in 1..3) {
    $n = @(Scenes).Count; [void][N.K2]::SetWindowPos($h, [IntPtr]::Zero, 200, 100, 900, ($work.Height - 91), 0x14); Pause 900
    Is "pushed against the bar without the focus, $i" 'Window' $n; "   in front: $(-not (Front))"
    $n = @(Scenes).Count; [void][N.K2]::SetWindowPos($h, [IntPtr]::Zero, 200, 100, 900, 400, 0x14); Pause 1200
    Is "taken from the bar without the focus, $i" 'Free' $n
}
# told to change with what goes on when there is already something going on
Tells '--when', 'change=off'; [void][N.K2]::SetWindowPos($h, [IntPtr]::Zero, 200, 100, 900, ($work.Height - 91), 0x14); Pause 900
$n = @(Scenes).Count; Tells '--when', 'change=on'; Pause 900; Is 'turned on with a window already there' 'Window' $n
$b | Stop-Process; Pause 1500
# only the mouse moves: nobody wakes. What came before takes some seconds to rest, so it is measured twice and the second counts.
# It counts the cycles of our loop, that would hear the mouse: the clock of Windows goes by 16 ms, too coarse to see even a version
# that hears the whole system, and the driver of the card has a thread of its own in here that wakes up when it wants. The window in
# front has to answer: over one that does not Windows spins the pointer, and that is a screen that changes
Add-Type -Namespace N -Name C -MemberDefinition '[DllImport("kernel32.dll")] static extern IntPtr OpenThread(uint a, bool b, int id); [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h); [DllImport("kernel32.dll")] static extern bool QueryThreadCycleTime(IntPtr h, out ulong c); public static double Of(int id) { ulong c; var h = OpenThread(0x800, false, id); bool ok = QueryThreadCycleTime(h, out c); CloseHandle(h); return ok ? c / 1e6 : -1; }'
# without glass: in the Sandbox the pointer is drawn on the screen, and each step of it is a new picture for who looks at the screen
Tells '--style', 'color'; Pause 5000; $o = Ours | Sort-Object WorkingSet64 -Descending | Select-Object -First 1; $loop = ($o.Threads | Sort-Object StartTime | Select-Object -First 1).Id
$spent = foreach ($still in $true, $false, $true, $false, $true, $false) {
    $c = [N.C]::Of($loop); $w = [Diagnostics.Stopwatch]::StartNew(); $k = 0
    while ($w.ElapsedMilliseconds -lt 3500) { $k++; if (-not $still) { [void][N.P]::SetCursorPos(300 + ($k * 7) % 1200, 200 + ($k * 3) % 300) }; [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 8 }
    [math]::Round([N.C]::Of($loop) - $c, 2)
}
# still: nothing. Moving: Windows tells each step of the pointer over a window that is followed, and to receive it is the whole
# cost (skipping the rest of the turn of the loop saved nothing). 1% of one core at 2.5 GHz is 87 million
$rest = [math]::Min($spent[2], $spent[4]); $most = [math]::Min($spent[3], $spent[5])
Say 'the mouse going around over the windows costs almost nothing' ($c -gt 0 -and $rest -le 4 -and $most -le 87) "millions of cycles in 3.5 s, still and moving: $($spent -join ' ')"
$f.Close(); Quit
"falls: $(Falls)"
