# The graphics card that goes away, a gradient, and the way back of the Start menu with the program frozen.
. C:\soleira\out\soleira.ps1
Open; Start-Sleep 4; Dressed 's0-open'
$e = [Threading.EventWaitHandle]::new($false, 'AutoReset', 'Local\Soleira.Lose')
Start-Process $exe -ArgumentList 'film', "$out\film-card.png", '16', '1', 'tall=80' -WindowStyle Hidden
Start-Sleep -Milliseconds 700; [void]$e.Set(); Start-Sleep -Milliseconds 100; Shot 's3-card-gone'; Start-Sleep 4; Shot 's4-card-back'
Say 'the card came back' (@(Diary | Select-String 'fell').Count -ge 1) "$((Diary | Select-String 'fell|no card|no glass') -join ' | ')"
Order '--style', 'color', '--set', 'color=#10182f-#5b2350'; Start-Sleep 2; Shot 's5-gradient'; "color $(((Config).monitors.PSObject.Properties | Select-Object -First 1).Value | ConvertTo-Json -Compress -Depth 5)"
$item = @(Get-ChildItem "$env:APPDATA\Microsoft\Windows\Start Menu\Programs" -Filter '*.lnk' | Where-Object { $_.Name -match 'barra do Windows|Windows taskbar' })
Say 'one item in the Start menu' ($item.Count -eq 1) "$($item.Name)"
Ours | ForEach-Object { [void][N.P]::NtSuspendProcess($_.Handle) }
if ($item) { Start-Process $item[0].FullName }
Start-Sleep 4; Original 's6-way-back'
Ours | Stop-Process -Force
Diary | Select-Object -Last 45
