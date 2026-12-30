# Films the dock going away when the program leaves: the buttons of Windows may never show over it. leave.ps1 [styles]
$styles = if ($args) { $args } else { 'dock-glass', 'dock-frosted' }
. C:\soleira\out\soleira.ps1
Add-Type -Namespace N -Name S -MemberDefinition '[DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint a, uint b, IntPtr c, uint d);'
[void][N.S]::SystemParametersInfo(0x1043, 0, [IntPtr]1, 3)   # the Sandbox comes with the animations of Windows off
foreach ($s in $styles) {
    Open; Start-Sleep 2; Order '--style', $s; Start-Sleep 2
    & $exe film "$out\film-leave-$s.png" frames=45 every=16 tall=110 "then=$app --quit"
    Start-Sleep 1; Original "leave-$s"
}
"falls: $(Falls)"
