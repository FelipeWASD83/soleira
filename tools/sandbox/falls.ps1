# The program and the Explorer being killed, frozen and slow: the bar of Windows must always come back whole.
. C:\soleira\out\soleira.ps1
Open; Start-Sleep 4; Dressed 'a-open'
Quit; Original 'b-quit'; Say 'nothing of ours stays' (-not (Ours)) "$((Ours).Count) processes"

Open; Start-Sleep 4; Ours | Select-Object -First 1 | Stop-Process -Force; Start-Sleep 2
Original 'c-killed'; Say 'the watcher goes too' (-not (Ours)) "$((Ours).Count) processes"

Open; Start-Sleep 4; $p = (Ours)[0]; [void][N.P]::NtSuspendProcess($p.Handle); Start-Sleep 1
$t = Get-Date
foreach ($k in 0x11, 0x12, 0x10, 0x42) { [N.P]::keybd_event($k, 0, 0, [IntPtr]::Zero) }
foreach ($k in 0x42, 0x10, 0x12, 0x11) { [N.P]::keybd_event($k, 0, 2, [IntPtr]::Zero) }
$p.WaitForExit(5000) | Out-Null; $s = ((Get-Date) - $t).TotalSeconds; Start-Sleep 2
Original 'd-stuck-shortcut'; Say 'the shortcut ended the stuck program' $p.HasExited "$([math]::Round($s, 1)) s"
Say 'it stays resting, with its icon' ((Ours).Count -eq 1 -and -not (Config).on)

Open; Start-Sleep 4; $p = (Ours)[0]; [void][N.P]::NtSuspendProcess($p.Handle)
Order '--restore'; Start-Sleep 2
Original 'e-stuck-restore'

