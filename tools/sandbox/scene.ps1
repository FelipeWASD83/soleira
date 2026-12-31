# What the bar does when a window is maximized, snapped, dragged and when twenty go by.
. C:\soleira\out\soleira.ps1
. C:\soleira\out\stage.ps1
Tells '--style', 'islands-glass'; Open; Pause 5000
$f = Form 'one'; Pause 900
Shot 'free'; $n = @(Scenes).Count
$f.WindowState = 'Maximized'; Pause 900; Is 'maximized' 'Window' $n; Shot 'maximized'
$n = @(Scenes).Count; $f.WindowState = 'Normal'; Pause 1200; Is 'restored' 'Free' $n; Pause 1500; Shot 'freed'
Say 'the glass is back as it was' ((Same 'free' 'freed') -lt 3000) "$(Same 'free' 'freed') points"
$n = @(Scenes).Count; $f.Bounds = New-Object Drawing.Rectangle ($work.Width / 2), 0, ($work.Width / 2), ($work.Height + 9); Pause 900; Is 'snapped to a side' 'Window' $n
$n = @(Scenes).Count; $f.Bounds = New-Object Drawing.Rectangle 400, 150, 900, 500; Pause 1200; Is 'taken from there' 'Free' $n

# by the title, with the mouse, until it reaches the bar, and let go only after a while
function Drag($x, $y, $dx, $dy) {
    [void][N.P]::SetCursorPos($x, $y); Pause 150; [N.P]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Pause 100
    1..20 | ForEach-Object { [void][N.P]::SetCursorPos($x + $dx * $_ / 20, $y + $dy * $_ / 20); Start-Sleep -Milliseconds 15 }
}
# ours would hold this thread while it is held by the mouse
$f.WindowState = 'Minimized'
$p = Start-Process powershell -PassThru -WindowStyle Hidden -ArgumentList '-ExecutionPolicy', 'Bypass', '-File', "$out\window.ps1", 'loose', 14; Up $p
$n = @(Scenes).Count; Drag 700 170 0 ($work.Height - 640); Pause 1200
Say 'while it is held nothing changes' (@(Scenes).Count -eq $n) "said $(@(Scenes).Count - $n)"
[N.P]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Pause 900; Is 'let go against the bar' 'Window' $n
$n = @(Scenes).Count; Drag 700 ($work.Height - 470) 0 (-($work.Height - 640)); [N.P]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Pause 1200; Is 'dragged away' 'Free' $n
while (-not $p.HasExited) { Pause 100 }

# twenty windows, one every tenth of a second, half of them maximized and each one minimized by the next
$all = 1..20 | ForEach-Object { Form "window $_" @((60 + 9 * $_), 120, 200) }; $all | ForEach-Object { $_.WindowState = 'Minimized' }; Pause 1500
$n = @(Scenes).Count; $last = $null
for ($r = 0; $r -lt 2; $r++) { for ($i = 0; $i -lt 20; $i++) { $all[$i].WindowState = if ($i % 2) { 'Normal' } else { 'Maximized' }; $all[$i].Activate(); if ($last) { $last.WindowState = 'Minimized' }; $last = $all[$i]; Pause 100 } }
$during = @(Scenes).Count - $n; Pause 1500
Say 'forty changes of window do not make it blink' ($during -le 2) "changed $during times while they went by"
Say 'and it ends as it should' (@(Scenes)[-1] -eq 'Free') "said $(@(Scenes)[-1])"
$all[0].WindowState = 'Maximized'; $last.WindowState = 'Minimized'; Pause 900; Say 'with the last one maximized too' (@(Scenes)[-1] -eq 'Window')
$n = @(Scenes).Count; $all | ForEach-Object { $_.Close() }; Pause 1200; Is 'all closed at once' 'Free' $n
$f.Close(); Quit; Start-Sleep 1; Original 'back'
"slow turns: $(@(Diary | Select-String 'a slow turn').Count)"
"falls: $(Falls)"
