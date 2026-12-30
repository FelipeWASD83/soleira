# The bar that hides itself: what is behind it goes and comes with it.
. C:\soleira\out\soleira.ps1
Add-Type -Namespace N -Name B -MemberDefinition '[StructLayout(LayoutKind.Sequential)] public struct D { public int size; public IntPtr h; public uint m; public uint e; public int l, t, r, b; public IntPtr p; } [DllImport("shell32.dll")] public static extern IntPtr SHAppBarMessage(uint m, ref D d);'
function Hide($on) { $d = New-Object N.B+D; $d.size = [Runtime.InteropServices.Marshal]::SizeOf($d); $d.p = [IntPtr]$on; [void][N.B]::SHAppBarMessage(10, [ref]$d) }
[void][N.P]::SetCursorPos(600, 300)
Open; Start-Sleep 3
foreach ($s in $(if ($args) { $args } else { 'islands-glass', 'floating-frosted' })) {
    Order '--style', $s; Start-Sleep 1
    Hide 1; Start-Sleep 3; Shot "hide-$s-0-hidden"
    $w = Start-Process $exe -ArgumentList 'film', "$out\film-$(if ($s -eq 'islands-glass') { 8 } else { 9 })-$s.png", 'frames=80', 'every=33', 'tall=76' -PassThru -WindowStyle Hidden
    Start-Sleep -Milliseconds 300; [void][N.P]::SetCursorPos(600, 5000); Start-Sleep 1; Shot "hide-$s-1-shown"; [void][N.P]::SetCursorPos(600, 300)
    $w.WaitForExit(); Start-Sleep 1; Shot "hide-$s-2-hidden"
    Hide 0; Start-Sleep 2; Shot "hide-$s-3-fixed"
}
Quit; Original 'hide-back'
Diary | Select-Object -Last 30
