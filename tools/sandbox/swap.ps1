# Films the changes from one style to the next, in the Sandbox where look.ps1 already opened Soleira.
$out = 'C:\soleira\out'; $here = 'C:\proof'
& "$here\Soleira.exe" --quit; Copy-Item "$out\soleira-proof.exe", "$out\Soleira.exe" $here -Force
Start-Process "$here\Soleira.exe" "--closed"; Start-Sleep 2
Remove-Item "$out\film-*.png" -ErrorAction SilentlyContinue
Add-Type -Namespace N -Name S -MemberDefinition '[DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint a, uint b, IntPtr c, uint d);'
[void][N.S]::SystemParametersInfo(0x1043, 0, [IntPtr]1, 3)   # the Sandbox comes with the animations of Windows off
Start-Process "$here\Soleira.exe" -ArgumentList '--style', $args[0] -Wait; Start-Sleep 2
for ($i = 1; $i -lt $args.Count; $i++) {
    & "$here\soleira-proof.exe" film "$out\film-$i-$($args[$i]).png" frames=60 every=33 tall=76 "then=$here\Soleira.exe --style $($args[$i])"
    Start-Sleep -Milliseconds 500
}
