# The emergency brake: the Explorer ends once, twice, and on a Windows that nobody checked.
. C:\soleira\out\soleira.ps1
function Fall { $old = (Shell).Id; Stop-Process -Name explorer -Force; 1..60 | ForEach-Object { if (-not (Shell) -or (Shell).Id -eq $old) { Start-Sleep -Milliseconds 200 } }; if (-not (Shell)) { Start-Process explorer } }
function Prove($list) { $c = Config; $c | Add-Member proven $list -Force; $c | ConvertTo-Json -Depth 9 | Set-Content "$env:USERPROFILE\.soleira\config.json" -Encoding utf8 }
$k = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'; $build = "$((Get-ItemProperty $k).CurrentBuild).$((Get-ItemProperty $k).UBR)"
Open; Start-Sleep 3; Quit
Prove @($build)
Open; Start-Sleep 4; Dressed 'j-open'
Fall; Start-Sleep 8; Dressed 'k-after-one-fall'; Say 'still on' ((Config).on) ''
Fall; Start-Sleep 7
Say 'two falls: it turned itself off' (-not (Config).on) "brake $((Config).brake)"
Original 'l-after-two-falls'
Open '--startup'; Start-Sleep 2; Say 'and does not come back by itself' (-not (Config).on) ''
Quit; Prove @()
$c = Config; $c.on = $true; $c.brake = $null; $c | ConvertTo-Json -Depth 9 | Set-Content "$env:USERPROFILE\.soleira\config.json" -Encoding utf8
Open; Start-Sleep 4; Dressed 'm-new-windows'
Fall; Start-Sleep 6; Say 'a Windows nobody checked: one fall is enough' (-not (Config).on) "brake $((Config).brake)"
Original 'n-after-one-fall-on-new-windows'
Quit; Prove @($build); Say 'one Explorer' (@(Get-Process explorer).Count -ge 1) "$(@(Get-Process explorer).Count)"
Get-Content $env:SOLEIRA_LOG -Encoding utf8 | Select-String 'explorer \d|could not|refused|good false'
