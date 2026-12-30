# An ordinary day: programs that open, a game, a film that forbids captures, the theme, fifty windows.
. C:\soleira\out\soleira.ps1
Open; Start-Sleep 3; Order '--style', 'islands-glass'; Start-Sleep 2; Shot 'life-0'
$w = Start-Process $exe -ArgumentList 'film', "$out\film-7-opens.png", 'frames=90', 'every=33', 'tall=76' -PassThru -WindowStyle Hidden
Start-Sleep -Milliseconds 300; $a = Start-Process cmd -PassThru
$w.WaitForExit(); Shot 'life-1-program'; $a | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep 1

$x = Window 'full' 6; Start-Sleep 4; Shot 'life-2-game'
Say 'a game: the glass sleeps' ([bool](Diary | Select-String 'covered, asleep')) ''
$x.WaitForExit(); Start-Sleep 1; Shot 'life-3-after-game'
Say 'after the game: awake' ((Diary | Select-String 'asleep|awake' | Select-Object -Last 1) -match 'awake') "$(Same 'life-0' 'life-3-after-game') points differ"

$x = Window 'secret' 5; Start-Sleep 3; Shot 'life-4-secret'; $x.WaitForExit(); Start-Sleep 1; Shot 'life-5-after-secret'
$k = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'; $was = (Get-ItemProperty $k).SystemUsesLightTheme
Theme 1; Start-Sleep 2; Shot 'life-6-light'; Theme 0; Start-Sleep 2; Shot 'life-7-dark'
Set-ItemProperty $k EnableTransparency 0; Tell; Start-Sleep 2; Shot 'life-8-no-transparency'; Set-ItemProperty $k EnableTransparency 1; Tell; Start-Sleep 1
$c = (Ours)[0].CPU; $x = Window 'fifty' 9; Start-Sleep 8; Shot 'life-9-fifty'; "fifty windows: $([math]::Round((Ours)[0].CPU - $c, 2)) s of processor"; $x.WaitForExit()
$q = (Ours)[0]; "memory $([int]($q.PrivateMemorySize64 / 1MB)) MB private, $([int]($q.WorkingSet64 / 1MB)) MB working, handles $($q.HandleCount)"
Theme $was; Start-Sleep 2   # the photo to compare with was taken in it
Quit; Original 'life-back'
Diary | Select-Object -Last 45
