# The program and its watcher ended at the same instant, at many moments of being born: only the piece in the Explorer is left
# to give the bar back. And the band of the screen that the dock holds must go too.
. C:\soleira\out\soleira.ps1
. C:\soleira\out\dock.ps1
Go 200 200
Add-Type -Namespace N -Name A -MemberDefinition '[StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; } [DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint a, uint b, ref R c, uint d);'
function Room { $r = New-Object N.A+R; [void][N.A]::SystemParametersInfo(48, 0, [ref]$r, 0); $r.b }
Start-Sleep 1; $room = Room; "the room for windows is $room"
Open; Start-Sleep 4; "with the dock it is $(Room)"
Say 'the dock holds its band' ((Room) -lt $room)
taskkill /f /im Soleira.exe | Out-Null; Start-Sleep 2; Original 'dead-born'; Say 'the band is free again' ((Room) -eq $room) (Room)
foreach ($ms in 120, 260, 420, 620, 900, 1400) {
    Open; Start-Sleep -Milliseconds $ms; taskkill /f /im Soleira.exe | Out-Null; Start-Sleep -Milliseconds 1700
    Original "dead-$ms"
}
"falls: $(Falls)"
Quit
