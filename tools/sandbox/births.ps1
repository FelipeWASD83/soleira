# Opens and closes it many times: how long the dock takes to be there, and that it always comes.
. C:\soleira\out\soleira.ps1
. C:\soleira\out\dock.ps1
Go 200 600; $all = @()
1..14 | ForEach-Object {
    Remove-Item $env:SOLEIRA_LOG -ErrorAction SilentlyContinue; $t = Get-Date; Open
    while (-not (Test-Path $env:SOLEIRA_LOG) -or -not (Seats)) { if (((Get-Date) - $t).TotalSeconds -gt 7) { break }; Start-Sleep -Milliseconds 40 }
    $all += [int]((Get-Date) - $t).TotalMilliseconds
    Diary | Where-Object { $_ -match 'once more' } | Select-Object -First 1
    if ($all[-1] -gt 2000) { "--- $($all[-1]) ms, asked at $([int]$t.TimeOfDay.TotalMilliseconds)"; "process at $([int](Ours | Sort-Object StartTime | Select-Object -First 1).StartTime.TimeOfDay.TotalMilliseconds)"; Diary | Select-Object -First 40 }
    Quit
}
Say 'the dock always came' (@($all | Where-Object { $_ -gt 5000 }).Count -eq 0) "ms: $($all -join ' ')"
Original 'births-back'; "falls: $(Falls)"
