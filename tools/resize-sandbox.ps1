param([int]$Wide = 1500, [int]$Tall = 900, [int]$Seconds = 9)
# Changes the size of the window of the Sandbox and puts it back: the resolution inside follows it. Never takes the focus.
$out = (Resolve-Path "$PSScriptRoot\..\build\sandbox\open").Path
Add-Type -Namespace H -Name W -MemberDefinition @'
[StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
[DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f);
[DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
[DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h);
'@
$p = Get-Process WindowsSandboxRemoteSession -ErrorAction Stop | Where-Object MainWindowHandle | Select-Object -First 1
$h = $p.MainWindowHandle; $r = New-Object H.W+R; [void][H.W]::GetWindowRect($h, [ref]$r)
"window $($r.l),$($r.t) $($r.r - $r.l)x$($r.b - $r.t) minimized $([H.W]::IsIconic($h)) maximized $([H.W]::IsZoomed($h))"
if ([H.W]::IsIconic($h) -or [H.W]::IsZoomed($h)) { return }
for ($i = 0; $i -lt 200 -and -not (Test-Path "$out\resize.go"); $i++) { Start-Sleep -Milliseconds 200 }
Remove-Item "$out\resize.go" -ErrorAction SilentlyContinue
[void][H.W]::SetWindowPos($h, [IntPtr]::Zero, $r.l, $r.t, $Wide, $Tall, 0x14); Start-Sleep $Seconds
[void][H.W]::SetWindowPos($h, [IntPtr]::Zero, $r.l, $r.t, $r.r - $r.l, $r.b - $r.t, 0x14)
