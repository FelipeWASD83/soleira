# The Explorer frozen and slow while the program works.
. C:\soleira\out\soleira.ps1
$before = Falls
Open; Start-Sleep 4; Dressed 'f-dressed-again'
$e = Shell; [void][N.P]::NtSuspendProcess($e.Handle); Start-Sleep 1
Order '--style', 'frosted'; Start-Sleep 2
Say 'the program goes on with the Explorer frozen' (((Ours)[0]).Responding) ''
Quit; [void][N.P]::NtResumeProcess($e.Handle); Start-Sleep 2
Original 'g-quit-with-explorer-frozen'

Open; $e = Shell
1..30 | ForEach-Object { [void][N.P]::NtSuspendProcess($e.Handle); Start-Sleep -Milliseconds 90; [void][N.P]::NtResumeProcess($e.Handle); Start-Sleep -Milliseconds 10 }
Start-Sleep 3; Dressed 'h-explorer-slow'
Quit; Original 'i-back'
Say 'the Explorer never fell' ((Falls) -eq $before) "falls $(Falls), memory $([int]((Shell).PrivateMemorySize64 / 1MB)) MB, handles $((Shell).HandleCount)"
Get-Content $env:SOLEIRA_LOG -Encoding utf8 | Select-String 'refused|fell|could not|did not|no glass|good false'
