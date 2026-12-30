# Runs inside the Windows Sandbox, never on the real computer: the proofs that may bring the Explorer down.
# In: C:\soleira\in (read only: the proof and the piece). Out: C:\soleira\out.
. $PSScriptRoot\common.ps1

Start-Sleep 12
Say "Windows $((Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').CurrentBuild).$((Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').UBR), explorer $((Shell).Id)"
Shot '00-original'

$p = Start-Process $exe -ArgumentList 'bare', 'seconds=4', $dll -PassThru -NoNewWindow -RedirectStandardOutput "$out\bare.txt"
Start-Sleep 2; Shot '01-bare'; $p.WaitForExit(); Start-Sleep 1; Shot '02-back'

$p = Start-Process $exe -ArgumentList 'bare', 'seconds=30', $dll -PassThru -NoNewWindow -RedirectStandardOutput "$out\killed.txt"
Start-Sleep 2; Stop-Process $p -Force; Start-Sleep 1; Shot '03-back-after-kill'
Say "falls so far: $(Falls)"

Run 'ten in a row' @('bare', 'seconds=0.2', $dll)
1..10 | ForEach-Object { & $exe bare seconds=0.2 $dll die | Out-Null }
Start-Sleep 1; Shot '04-back-after-ten'
Say "explorer $((Shell).Id), falls $(Falls)"

# the Explorer frozen while the program dies: it must give the bar back when it wakes
$p = Start-Process $exe -ArgumentList 'bare', 'seconds=30', $dll -PassThru -NoNewWindow -RedirectStandardOutput "$out\frozen.txt"
Start-Sleep 2; $e = Shell; [void][N.P]::NtSuspendProcess($e.Handle); Stop-Process $p -Force; Start-Sleep 4; [void][N.P]::NtResumeProcess($e.Handle)
Start-Sleep 2; Shot '05-back-after-frozen'

# the program asks while the Explorer is frozen
$e = Shell; [void][N.P]::NtSuspendProcess($e.Handle)
$p = Start-Process $exe -ArgumentList 'bare', 'seconds=2', $dll -PassThru -NoNewWindow -RedirectStandardOutput "$out\asked-frozen.txt" -RedirectStandardError "$out\asked-frozen-error.txt"
Start-Sleep 5; [void][N.P]::NtResumeProcess($e.Handle); $p.WaitForExit(30000) | Out-Null; Start-Sleep 1; Shot '06-back-after-asking-frozen'

# the Explorer restarts with the piece inside
$p = Start-Process $exe -ArgumentList 'bare', 'seconds=30', $dll -PassThru -NoNewWindow -RedirectStandardOutput "$out\restart.txt"
Start-Sleep 2; Stop-Process -Name explorer -Force; Start-Sleep 6
if (-not (Shell)) { Start-Process explorer; Start-Sleep 6 }
Shot '07-new-explorer'; Stop-Process $p -Force -ErrorAction SilentlyContinue
Run 'on the new explorer' @('bare', 'seconds=1', $dll)

# the taskbar cut to its tray, and given back
$p = Start-Process $exe -ArgumentList 'dock', 'region', 'seconds=6', "picture=$out\08-dock.png" -PassThru -NoNewWindow -RedirectStandardOutput "$out\dock.txt"
$p.WaitForExit(20000) | Out-Null; Start-Sleep 1; Shot '09-back-after-dock'
$p = Start-Process $exe -ArgumentList 'dock', 'region', 'seconds=30' -PassThru -NoNewWindow -RedirectStandardOutput "$out\dock-killed.txt"
Start-Sleep 3; Stop-Process $p -Force; Start-Sleep 1; Shot '10-back-after-dock-kill'

Say "explorer $((Shell).Id), falls $(Falls), handles $((Shell).HandleCount), memory $([int]((Shell).PrivateMemorySize64 / 1MB)) MB"
Get-WinEvent -FilterHashtable @{ LogName = 'Application'; Id = 1000, 1002 } -ErrorAction SilentlyContinue | ForEach-Object { Say $_.Message }
Say 'end'
