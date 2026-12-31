# What the batteries of the whole program share: opens it, looks at the bar, and says what passed.
$out = 'C:\soleira\out'; $here = 'C:\proof'; $exe = "$here\soleira-proof.exe"; $app = "$here\Soleira.exe"
New-Item -ItemType Directory -Force $here | Out-Null
Add-Type -Namespace N -Name P -MemberDefinition @'
[DllImport("ntdll.dll")] public static extern int NtSuspendProcess(IntPtr h);
[DllImport("ntdll.dll")] public static extern int NtResumeProcess(IntPtr h);
[DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr x);
[DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint a, uint b, IntPtr c, uint d);
[DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, IntPtr e);
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
[DllImport("user32.dll")] public static extern IntPtr GetShellWindow();
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, string l, uint f, uint t, out IntPtr r);
'@
function Shell { Get-Process explorer -ErrorAction SilentlyContinue | Sort-Object StartTime | Select-Object -First 1 }
function Ours { @(Get-Process Soleira -ErrorAction SilentlyContinue | Sort-Object StartTime) }
function Shot($n) { & $exe shot "$out\$n.png" way=gdi tall=140 | Out-Null }
function Same($a, $b) { [int](& $exe same "$out\$a.png" "$out\$b.png") }
function Say($what, $good, $more) { "$(if ($good) { 'ok    ' } else { 'FAILED' }) $what  $more" }
# a new Explorer draws the light of the Start logo a little different by itself: 197 points, all of them in it
# 844 points are the focus ring that Windows draws on the Start button, and that goes away when the Explorer starts again
function Original($n) { Shot $n; $d = Same 'original' $n; Say "the bar of Windows is back: $n" ($d -lt 900) "$d points differ" }
function Dressed($n) { Shot $n; $d = Same 'original' $n; Say "the bar is dressed: $n" ($d -gt 20000) "$d points differ" }
function Config { Get-Content "$env:USERPROFILE\.soleira\config.json" -Raw | ConvertFrom-Json }
function Open([string[]]$a) { if ($a) { Start-Process $app -ArgumentList $a } else { Start-Process $app '--closed' } }
# not -Wait: it would wait for what that process starts too
function Order([string[]]$a) { $x = Start-Process $app -ArgumentList $a -PassThru; if (-not $x.WaitForExit(15000)) { Say "the order $a ended" $false } }
function Quit { Order '--quit'; Start-Sleep -Milliseconds 700 }
function Falls { @(Get-WinEvent -FilterHashtable @{ LogName = 'Application'; Id = 1000, 1002 } -ErrorAction SilentlyContinue | Where-Object { $_.Message -match 'explorer.exe' }).Count }
function Diary { Get-Content $env:SOLEIRA_LOG -Encoding utf8 }
function Window($kind, $seconds) { Start-Process powershell -PassThru -WindowStyle Hidden -ArgumentList '-ExecutionPolicy', 'Bypass', '-File', "$out\window.ps1", $kind, $seconds }
function Tell { $r = [IntPtr]::Zero; [void][N.P]::SendMessageTimeout([IntPtr]0xffff, 0x1A, [IntPtr]::Zero, 'ImmersiveColorSet', 2, 2000, [ref]$r) }
function Theme($light) {
    $k = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
    Set-ItemProperty $k SystemUsesLightTheme $light; Set-ItemProperty $k AppsUseLightTheme $light
    $r = [IntPtr]::Zero; [void][N.P]::SendMessageTimeout([IntPtr]0xffff, 0x1A, [IntPtr]::Zero, 'ImmersiveColorSet', 2, 2000, [ref]$r)
}
if (Ours) { Quit; Ours | Stop-Process -Force; Start-Sleep 1 }
Copy-Item "$out\Soleira.exe", "$out\soleira-proof.exe" $here -Force
try { Copy-Item "$out\soleira_tap.dll" $here -Force -ErrorAction Stop } catch { }   # locked while the Explorer has it
# on the disk of the Sandbox: the shared folder waits for the disk of the PC, and the program with it. in-sandbox.sh brings it out
$env:SOLEIRA_LOG = "$env:SystemDrive\soleira-diary\diary.txt"; New-Item (Split-Path $env:SOLEIRA_LOG) -ItemType Directory -Force | Out-Null; Remove-Item $env:SOLEIRA_LOG -ErrorAction SilentlyContinue
# each battery starts from nothing, on a Windows that counts as checked
$k = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'; $build = "$((Get-ItemProperty $k).CurrentBuild).$((Get-ItemProperty $k).UBR)"
New-Item -ItemType Directory -Force "$env:USERPROFILE\.soleira" | Out-Null
[IO.File]::WriteAllText("$env:USERPROFILE\.soleira\config.json", "{`"on`": true, `"proven`": [`"$build`"]}")
[void][N.P]::SystemParametersInfo(0x1043, 0, [IntPtr]1, 3)   # the Sandbox comes with the animations of Windows off
# a battery may have left the keyboard on the bar, and its outline would be in the photo
(New-Object -ComObject Shell.Application).MinimizeAll(); [void][N.P]::SetForegroundWindow([N.P]::GetShellWindow())
[void][N.P]::SetCursorPos(200, 600); Start-Sleep -Milliseconds 300; [N.P]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); [N.P]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero)
# the bar may still be waking from the battery before: only two equal photos in a row are a reference
for ($i = 0; $i -lt 8; $i++) { Start-Sleep 1; Shot 'before'; Start-Sleep 1; Shot 'original'; if ([int](Same 'before' 'original') -eq 0) { break } }
