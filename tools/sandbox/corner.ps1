# The corner of the clock: its size, its place, each part gone and back, no glass behind it, and the bar as it was in the end.
# `corner.ps1 old` starts with the version before inside the Explorer (its files in out\old).
if ($args -contains 'old') {
    Copy-Item 'C:\soleira\out\old' 'C:\old' -Recurse -Force
    New-Item -ItemType Directory -Force "$env:USERPROFILE\.soleira" | Out-Null
    [IO.File]::WriteAllText("$env:USERPROFILE\.soleira\config.json", '{"on": true}')
    Start-Process 'C:\old\Soleira.exe' '--closed'; Start-Sleep 5
    Start-Process 'C:\old\Soleira.exe' '--quit' -Wait; Start-Sleep 1
    "the version before was in: $(@((Get-Process explorer).Modules | Where-Object ModuleName -eq 'soleira_tap.dll').FileName)"
}
if ($args -contains 'dark') { $k = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'; Set-ItemProperty $k SystemUsesLightTheme 0; Set-ItemProperty $k AppsUseLightTheme 0; Stop-Process -Name explorer -Force; Start-Sleep 5 }
. C:\soleira\out\soleira.ps1
. C:\soleira\out\dock.ps1
$explorer = (Shell).Id; $falls = Falls
function Corner($n, [string[]]$a) { Order $a; Start-Sleep -Milliseconds 1100; & $exe shot "$out\corner-$n.png" way=gdi tall=110 | Out-Null; "$n $(@(Diary | Where-Object { $_ -match 'tray' })[-1] -replace '^.*tray', 'tray')" }
Open; Start-Sleep 4
Corner 'dock' '--style', 'dock-glass'
Corner 'bare' '--set', 'tray-glass=off'
Corner 'small' '--set', 'default=1,tray-scale=0.7'
Corner 'big' '--set', 'default=1,tray-scale=1.3'
Corner 'far' '--set', 'default=1,tray-gap=300,tray-lift=6'
foreach ($p in 'arrow', 'keyboard', 'network', 'sound', 'clock', 'date', 'bell', 'desktop') { Corner "no-$p" '--set', 'default=1', '--hide', $p }
Corner 'clock-only' '--hide', 'arrow,icons,notices,keyboard,network,sound,battery,date,bell,desktop'
Corner 'moved' '--set', 'default=1,tray-gap=200,tray-scale=0.8,tray-height=30', '--hide', 'arrow,keyboard,bell'
# the clock still opens its panel where it is now
$l = @(Diary | Where-Object { $_ -match 'tray: Some' })[-1]
if ($l -match 'tray: Some\(RECT \{ left: (-?\d+), top: (-?\d+), right: (-?\d+), bottom: (-?\d+)') { Go ([int]$Matches[3] - 40) ($h - 30); Start-Sleep -Milliseconds 300; Click left; Start-Sleep 2; Say 'the clock opens its panel' ((Front) -match 'CoreWindow|XamlExplorer|ControlCenter') "$(Front) $(Title)"; See 'corner-panel' 900; [Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep 1 } else { Say 'the corner has a place' $false $l }
Corner 'nothing' '--set', 'default=1', '--hide', 'arrow,icons,notices,keyboard,network,sound,battery,clock,date,bell,desktop'
Corner 'frosted' '--style', 'frosted', '--set', 'tray-gap=120,tray-scale=1.2', '--hide', 'none'
Corner 'back' '--style', 'dock-glass', '--set', 'default=1', '--hide', 'none'
$d = [int](& $exe same "$out\corner-dock.png" "$out\corner-back.png"); Say 'with nothing chosen it is as it was' ($d -lt 40000) "$d points differ: the glass is never twice the same, and the clock goes on"
# ended without a goodbye while everything is out of its place
Order '--set', 'tray-gap=250,tray-scale=1.3', '--hide', 'bell,date,arrow'; Start-Sleep 1
Ours | Stop-Process -Force; Start-Sleep 4
Original 'corner-killed'
Say 'the Explorer is the same' ((Shell).Id -eq $explorer -and (Falls) -eq $falls)
Diary | Where-Object { $_ -match 'failed [1-9]|error|panick' } | Select-Object -Last 5
