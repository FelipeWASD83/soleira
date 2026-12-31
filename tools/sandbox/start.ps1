# The Start menu of ours: opens by the dock and by the key, takes the keyboard, finds, opens, closes, and gives way to the one of Windows.
. C:\soleira\out\soleira.ps1
. C:\soleira\out\dock.ps1
function Has($what) { @(Diary | Where-Object { $_ -match $what }).Count }
function Mine { (Front) -eq 'Soleira.Menu' }
function Write-Keys([string]$s) { [Windows.Forms.SendKeys]::SendWait($s) }
Remove-Item "$env:USERPROFILE\.soleira\start.json" -ErrorAction SilentlyContinue
function Again { [void][Threading.EventWaitHandle]::OpenExisting('Local\Soleira.Reload').Set() }
# as a finger does it: nobody lets a key go in the same millisecond
function Win { [N.P]::keybd_event(0x5B, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 60; [N.P]::keybd_event(0x5B, 0, 2, [IntPtr]::Zero) }
$falls = Falls
Go 200 600; Open; Until 'the dock is there' { Seats } 8; Until 'the menu waits' { Has 'menu: waiting' } 12; Start-Sleep 3
if (-not (Has 'menu: waiting')) { Diary | Where-Object { $_ -match 'menu' }; exit }
$n = (Ours).Count; Say 'and it is one more process' ($n -eq 3) "$((Ours).Count)"
Tap 'Start'; Until 'a click opens it, with the keyboard' { Mine } 3; Start-Sleep -Milliseconds 900; See 'start-pins' 1000
Write-Keys 'config'; Start-Sleep -Milliseconds 700; See 'start-found' 1000
Write-Keys '{ESC}'; Start-Sleep -Milliseconds 250; Say 'Esc only cleans what was written' (Mine)
Write-Keys '{ESC}'; Until 'and then it closes' { -not (Mine) } 2; Start-Sleep -Milliseconds 400
Tap 'Start'; Until 'it opens again' { Mine } 3; Start-Sleep -Milliseconds 500
Click 'left'; Until 'a second click closes it' { -not (Mine) } 2; Start-Sleep -Milliseconds 700; Say 'and it stays closed' (-not (Mine))
Go 200 600
foreach ($i in 1, 2, 3) { Win; Until "the key opens it, $i" { Mine } 3; Start-Sleep -Milliseconds 500; Say 'and not the one of Windows' (Mine) (Front); Win; Until 'and closes it' { -not (Mine) } 2; Start-Sleep -Milliseconds 500 }
$o = Has 'menu: open'; Keys 0x5B, 0x45; Until 'Win+E is still of Windows' { @(Folders).Count } 6; Say 'and ours did not open' ((Has 'menu: open') -eq $o); CloseFolders
Win; Until 'the key once more' { Mine } 3; Start-Sleep -Milliseconds 400; Go 200 300; $o = Has 'menu: closed'; Click 'left'; Until 'a click outside closes it' { (Has 'menu: closed') -gt $o } 2
Win; Until 'open to look for something' { Mine } 3; Start-Sleep -Milliseconds 400; Write-Keys 'download'; Start-Sleep -Milliseconds 400; Write-Keys '{ENTER}'
Until 'Enter opens what was found' { @(Folders).Count } 8; CloseFolders
$c = Config; $c | Add-Member -Force start ([pscustomobject]@{ own = $false; key = $true }); [IO.File]::WriteAllText("$env:USERPROFILE\.soleira\config.json", ($c | ConvertTo-Json -Depth 9)); Again
Until 'turned off, its process leaves' { (Ours).Count -eq $n - 1 } 6
Win; Start-Sleep 2; Say 'and the key is of Windows again' ((Front) -match 'CoreWindow|Xaml') (Front); Win; Start-Sleep 1
$c.start.own = $true; [IO.File]::WriteAllText("$env:USERPROFILE\.soleira\config.json", ($c | ConvertTo-Json -Depth 9)); Again; Until 'on again, it comes back' { (Ours).Count -eq $n } 6; Start-Sleep 2
(Ours)[0] | Stop-Process -Force; Until 'with the program dead the menu ends too' { (Ours).Count -eq 0 } 5
Start-Sleep 3; Say 'the Explorer never fell' ((Falls) -eq $falls)
Diary | Where-Object { $_ -match 'menu|slow|Start over' } | Select-Object -Last 45
