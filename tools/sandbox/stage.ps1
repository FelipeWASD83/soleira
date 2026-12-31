# Windows of our own to put against the bar, for scene.ps1 and scene-look.ps1. Everything that waits has to be Pause, that
# lets them live. Dot it after soleira.ps1.
Add-Type -A System.Windows.Forms, System.Drawing
Add-Type -Namespace N -Name K -MemberDefinition '[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r); public struct R { public int l, t, r, b; } [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();'
[void][N.K]::SetProcessDPIAware(); [Windows.Forms.Application]::EnableVisualStyles()
$screen = [Windows.Forms.Screen]::PrimaryScreen; $work = $screen.WorkingArea
function Pause($ms) { $e = [Diagnostics.Stopwatch]::StartNew(); while ($e.ElapsedMilliseconds -lt $ms) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 10 } }
function Form($title, $color = @(236, 238, 242)) {
    $f = New-Object Windows.Forms.Form; $f.Text = $title; $f.BackColor = [Drawing.Color]::FromArgb($color[0], $color[1], $color[2]); $f.StartPosition = 'Manual'
    $f.Bounds = New-Object Drawing.Rectangle 400, 150, 900, 500
    # the first window of a hidden console is born hidden
    $f.Show(); $f.Hide(); $f.Show(); [Windows.Forms.Application]::DoEvents(); $f
}
function Tells([string[]]$a) { $x = Start-Process $app -ArgumentList $a -PassThru; while (-not $x.HasExited) { Pause 30 } }
# a process that opens a window takes from one to four seconds to do it
function Up($p) { $e = [Diagnostics.Stopwatch]::StartNew(); while ($e.ElapsedMilliseconds -lt 9000) { $p.Refresh(); if ($p.MainWindowHandle -ne [IntPtr]::Zero) { break }; Pause 50 }; Pause 500 }
function Scenes { @(Diary | Select-String ': (Free|Window|Panel)$' | ForEach-Object { $_.Matches[0].Groups[1].Value }) }
function Is($what, $scene, $since, $most = 1) {
    $new = @(Scenes | Select-Object -Skip $since)
    Say $what ($new.Count -ge 1 -and $new.Count -le $most -and $new[-1] -eq $scene) "said: $($new -join ', ')"
}
function Keys([byte[]]$k) { $k | ForEach-Object { [N.P]::keybd_event($_, 0, 0, [IntPtr]::Zero) }; [array]::Reverse($k); $k | ForEach-Object { [N.P]::keybd_event($_, 0, 2, [IntPtr]::Zero) } }
# the bar of Windows takes some of the wallpaper too, but only when the theme changes: without a turn of it, a reference would
# have the wallpaper of before. Then until two photographs are the same
function Fresh {
    $now = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize').SystemUsesLightTheme
    Pause 1500; Theme (1 - $now); Pause 1200; Theme $now; Rest
}
function Rest { Pause 1500; foreach ($i in 1..8) { Shot 'rest-a'; Pause 1500; Shot 'rest-b'; if ((Same 'rest-a' 'rest-b') -lt 50) { return } } }
# a wallpaper of known colors
Add-Type -Namespace N -Name D -MemberDefinition '[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfo(uint a, uint b, string c, uint d);'
function Paper($name) {
    $b = New-Object Drawing.Bitmap 684, 276; $g = [Drawing.Graphics]::FromImage($b)
    $c = @{ light = @(0xF4F1EA, 0xE9D9C0, 0xCFE3EE); dark = @(0x07090D, 0x101A2C, 0x2A0F1C); gray = @(0x3A3A3A, 0x9A9A9A, 0xD8D8D8); color = @(0x0E6B5C, 0xF2A32C, 0xD43D51); neon = @(0x1100FF, 0x00FF66, 0xFFEE00) }[$name] | ForEach-Object { [Drawing.Color]::FromArgb(255, ($_ -shr 16) -band 255, ($_ -shr 8) -band 255, $_ -band 255) }
    $g.FillRectangle((New-Object Drawing.Drawing2D.LinearGradientBrush (New-Object Drawing.Rectangle 0, 0, 684, 276), $c[0], $c[1], 20), 0, 0, 684, 276)
    $g.FillEllipse((New-Object Drawing.SolidBrush $c[2]), 420, 60, 150, 150); $g.Dispose()
    $f = "$env:TEMP\paper-$name.bmp"; $b.Save($f, [Drawing.Imaging.ImageFormat]::Bmp); $b.Dispose()
    [void][N.D]::SystemParametersInfo(20, 0, $f, 3)
}
# a wallpaper that moves: a window of another program under the icons, that `Sea` paints
Add-Type -Namespace N -Name Sea -MemberDefinition '[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr a, IntPtr b, string c, string d); [DllImport("user32.dll")] public static extern IntPtr SetParent(IntPtr a, IntPtr b); [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l); [DllImport("user32.dll")] public static extern int SetWindowLong(IntPtr h, int i, int v); [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr h, int i); [DllImport("user32.dll")] public static extern bool SetLayeredWindowAttributes(IntPtr h, uint k, byte a, uint f);'
function Under {
    $w = Form 'sea'; $w.FormBorderStyle = 'None'; $desk = [N.Sea]::FindWindowEx([IntPtr]::Zero, [IntPtr]::Zero, 'Progman', [NullString]::Value); # the layer under the icons only exists after somebody asks for it, as the programs of moving wallpapers do
    [void][N.Sea]::SendMessage($desk, 0x052C, [IntPtr]0xD, [IntPtr]1); Pause 800; $under = [N.Sea]::FindWindowEx($desk, [IntPtr]::Zero, 'WorkerW', [NullString]::Value)
    [void][N.Sea]::SetParent($w.Handle, $(if ($under -ne [IntPtr]::Zero) { $under } else { $desk })); [void][N.Sea]::SetWindowLong($w.Handle, -16, 0x50000000); [void][N.Sea]::SetWindowLong($w.Handle, -20, 0x80000); [void][N.Sea]::SetLayeredWindowAttributes($w.Handle, 0, 255, 2); $w.Bounds = New-Object Drawing.Rectangle 0, 0, $screen.Bounds.Width, $screen.Bounds.Height
    $w
}
function Sea($r, $g, $b, $ms) { $e = [Diagnostics.Stopwatch]::StartNew(); while ($e.ElapsedMilliseconds -lt $ms) { $k = [math]::Sin($e.ElapsedMilliseconds / 500) * 9; $w.BackColor = [Drawing.Color]::FromArgb($r + $k, $g + $k, $b + $k); Pause 60 } }
