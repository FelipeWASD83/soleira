# The whole life of the program as a person has it: installed from the package, dressed from its window with a real mouse,
# called by a shortcut, closed and removed.
. "$PSScriptRoot\soleira.ps1"
Add-Type -Namespace W -Name U -MemberDefinition @'
[StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
[DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr c);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string n);
[DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out R r);
[DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref R p);
[DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
[DllImport("user32.dll")] public static extern bool RegisterHotKey(IntPtr h, int id, uint m, uint k);
[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr h, System.Text.StringBuilder s, int n);
[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
'@
[void][W.U]::SetProcessDpiAwarenessContext([IntPtr]-4)
$root = "$env:LOCALAPPDATA\Programs\Soleira"; $data = "$env:USERPROFILE\.soleira"
$menu = [Environment]::GetFolderPath('Programs'); $run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
function Front { $b = New-Object Text.StringBuilder 200; [void][W.U]::GetClassName([W.U]::GetForegroundWindow(), $b, 200); "$b" }
function Win { [W.U]::FindWindow('Soleira.Window', [NullString]::Value) }
function Till($what, $good, $ms = 6000) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt $ms) { if (& $good) { Say $what $true "$($t.ElapsedMilliseconds) ms"; return }; Start-Sleep -Milliseconds 60 }; Say $what $false }
# in the units of the window, as the code that draws it
function To($x, $y) { $h = Win; $r = New-Object W.U+R; [void][W.U]::GetClientRect($h, [ref]$r); $o = New-Object W.U+R; [void][W.U]::ClientToScreen($h, [ref]$o); $k = [W.U]::GetDpiForWindow($h) / 96; if ($x -lt 0) { $x = $r.r / $k + $x }; [void][N.P]::SetCursorPos([int]($o.l + $x * $k), [int]($o.t + $y * $k)); Start-Sleep -Milliseconds 60 }
function Button($down) { [N.P]::mouse_event($(if ($down) { 2 } else { 4 }), 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 80 }
function Click($x, $y) { To $x $y; Button $true; Button $false }
function Key([byte[]]$k) { $k | ForEach-Object { [N.P]::keybd_event($_, 0, 0, [IntPtr]::Zero) }; Start-Sleep -Milliseconds 60; [array]::Reverse($k); $k | ForEach-Object { [N.P]::keybd_event($_, 0, 2, [IntPtr]::Zero) } }
function Styles { (Config).monitors.PSObject.Properties.Value.style -join ',' }
function Full($n) { & $exe shot "$out\$n.png" way=gdi tall=2000 | Out-Null }
$falls = Falls

$pack = "$env:TEMP\soleira-pack"; Remove-Item $pack -Recurse -Force -ErrorAction SilentlyContinue
Expand-Archive "$out\package.zip" $pack
$p = Start-Process powershell -ArgumentList '-ExecutionPolicy', 'Bypass', '-File', "$pack\install.ps1" -PassThru -WindowStyle Hidden; [void]$p.WaitForExit(30000)
Say 'installed' ((Test-Path "$root\*\Soleira.exe") -and (Test-Path "$root\*\soleira_tap.dll") -and (Test-Path "$menu\Soleira.lnk") -and "$((Get-ItemProperty $run).Soleira)" -match '--startup$')
$app = (Get-ChildItem $root -Recurse -Filter Soleira.exe).FullName
Till 'its window opened' { (Win) -ne [IntPtr]::Zero }
if ((Win) -eq [IntPtr]::Zero) { exit }
Till 'and the bar is dressed' { (Test-Path $env:SOLEIRA_LOG) -and (Diary) -match 'dressed|dress' } 15000
Start-Sleep 3; Dressed 'app-1'; Full 'app-first'
$first = Styles

# the third card is Transparent. Resting on it tries it, and writes nothing
To 600 400; Start-Sleep -Milliseconds 700
Say 'resting on a style tries it' (Test-Path "$data\preview.json")
Say 'and keeps nothing' ((Styles) -eq $first) "$first -> $(Styles)"
Start-Sleep 1; Full 'app-trying'
To 600 100
Till 'leaving gives back what was on' { -not (Test-Path "$data\preview.json") } 2000
Click 600 400
Till 'a click wears it' { (Styles) -match 'transparent' } 2000
Start-Sleep 1; Full 'app-worn'
[N.P]::keybd_event(0x11, 0, 0, [IntPtr]::Zero); [N.P]::keybd_event(0x5A, 0, 0, [IntPtr]::Zero); [N.P]::keybd_event(0x5A, 0, 2, [IntPtr]::Zero); [N.P]::keybd_event(0x11, 0, 2, [IntPtr]::Zero)
Till 'Ctrl+Z takes it back' { (Styles) -eq $first } 2000

$who = foreach ($i in 1..12) { Start-Sleep -Milliseconds 150; Front }; Say 'the dock takes the focus of nobody' (@($who | Where-Object { $_ -ne 'Soleira.Window' }).Count -eq 0) (($who | Select-Object -Unique) -join ', ')
# a dial of the dock: the ready style stays as it was, and there is a copy
To (-200) 207; Button $true; foreach ($i in 1..12) { To (-200 + 10 * $i) 207 }; $mid = @((Config).mine | Where-Object { $_ }).Count; Button $false
Till 'dragging makes a copy' { $m = @((Config).mine | Where-Object { $_ }); $m.Count -eq 1 -and $m[0].draft } 2000
Say 'and while it is dragged nothing is written' ($mid -eq 0)
Start-Sleep 1; Full 'app-copy'

# shortcuts: one works, and one that another program has is told
$c = Config; $c | Add-Member -Force favorites @('frosted', 'mine-1'); $c | Add-Member -Force keys @{ next = @{ mods = 3; vk = 0x78 }; frosted = @{ mods = 6; vk = 0x79 } }
[void][W.U]::RegisterHotKey([IntPtr]::Zero, 1, 6, 0x79)
[IO.File]::WriteAllText("$data\config.json", ($c | ConvertTo-Json -Depth 20)); Order '--icon', 'start=house'
Till 'a shortcut that somebody has is told' { (Test-Path "$data\state.json") -and (Get-Content "$data\state.json" -Raw) -match 'frosted' } 3000
Start-Sleep -Milliseconds 500; Key 0x11, 0x12, 0x78
Till 'the shortcut goes to the next favorite' { (Styles) -match 'frosted' } 3000

$all = Ours; $w = $all | Where-Object { $_.MainWindowHandle -eq (Win) }
"       memory (private, MB): $(($all | ForEach-Object { '{0:n0}{1}' -f ($_.PrivateMemorySize64 / 1MB), $(if ($_.Id -eq $w.Id) { ' window' }) }) -join ', ')"
if ($w) { $a = $w.TotalProcessorTime; To 600 100; Start-Sleep 1; $w.Refresh(); $a = $w.TotalProcessorTime; Start-Sleep 5; $w.Refresh(); "       processor of the window at rest: $([int]($w.TotalProcessorTime - $a).TotalMilliseconds) ms in 5 s" }
[void][W.U]::PostMessage((Win), 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
Till 'the window closes and the bar stays' { (Win) -eq [IntPtr]::Zero } 3000
Dressed 'app-2'
Start-Process $app; Till 'opening again shows the window' { (Win) -ne [IntPtr]::Zero }
Start-Sleep 1
$p = Start-Process powershell -ArgumentList '-ExecutionPolicy', 'Bypass', '-File', "$pack\install.ps1", '-Remove', '-KeepData' -PassThru -WindowStyle Hidden; [void]$p.WaitForExit(30000)
Start-Sleep 1
Say 'removed' (-not (Test-Path "$root\*\Soleira.exe") -and -not (Test-Path "$menu\Soleira.lnk") -and -not (Get-ItemProperty $run).Soleira -and -not (Get-ChildItem $menu -Filter '*taskbar back.lnk') -and -not (Get-ChildItem $menu -Filter 'Devolver a barra*') -and -not (Ours))
Say 'and the settings stay' (Test-Path "$data\config.json")
Original 'app-gone'
Say 'nothing stays in its folder, even with the piece still in Explorer' (-not (Test-Path $root))
$p = Start-Process powershell -ArgumentList '-ExecutionPolicy', 'Bypass', '-File', "$pack\install.ps1", '-NoStart' -PassThru -WindowStyle Hidden; [void]$p.WaitForExit(30000)
Start-Process (Get-ChildItem $root -Recurse -Filter Soleira.exe).FullName -ArgumentList '--closed'; Start-Sleep 6; Dressed 'app-again'
$p = Start-Process powershell -ArgumentList '-ExecutionPolicy', 'Bypass', '-File', "$pack\install.ps1", '-Remove', '-DeleteData' -PassThru -WindowStyle Hidden; [void]$p.WaitForExit(30000); Start-Sleep 1
Say 'removed with the settings' (-not (Test-Path $root) -and -not (Test-Path $data))
Original 'app-gone-again'
Say 'Explorer never fell' ((Falls) -eq $falls)
