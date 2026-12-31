# The program of a window ends while the mouse holds it by the title, and then Soleira opens again. Entering the Explorer a
# second time after that made it fall, until the piece learned to stay inside.
. C:\soleira\out\soleira.ps1
. C:\soleira\out\stage.ps1
$falls = Falls; $e = (Shell).Id
foreach ($i in 1..3) {
    Tells '--style', 'islands-glass'; Open; Pause 4500
    $p = Start-Process powershell -PassThru -WindowStyle Hidden -ArgumentList '-ExecutionPolicy', 'Bypass', '-File', "$out\window.ps1", 'loose', 30; Up $p
    [void][N.P]::SetCursorPos(700, 170); Pause 150; [N.P]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Pause 100
    1..20 | ForEach-Object { [void][N.P]::SetCursorPos(700, 170 + $_ * 25); Pause 15 }
    # nobody lets the button go: Windows still thinks that a window is being moved
    Stop-Process $p -Force; Pause 1500; Quit
    (New-Object -ComObject Shell.Application).MinimizeAll(); [void][N.P]::SetForegroundWindow([N.P]::GetShellWindow())
    [void][N.P]::SetCursorPos(200, 600); Pause 300; [N.P]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); [N.P]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Pause 2000
    Open; Pause 6000
    Say "opened again after a window died in the hand, $i" ((Shell).Id -eq $e -and (Falls) -eq $falls) "explorer $e, now $((Shell).Id), falls $((Falls) - $falls)"
    $e = (Shell).Id; $falls = Falls; Quit; Pause 600
}
Original 'held-back'
"falls: $(Falls)"
