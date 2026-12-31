# The window of the hidden icons opens over its arrow. With almost everything of the corner gone the arrow is at the end of the
# monitor, and the window must still be whole on it.
. C:\soleira\out\soleira.ps1
. C:\soleira\out\dock.ps1
Add-Type -Namespace N -Name W -MemberDefinition @'
public delegate bool Each(IntPtr h, IntPtr l);
public struct R { public int l, t, r, b; }
[DllImport("user32.dll")] public static extern bool EnumWindows(Each e, IntPtr l);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr h, System.Text.StringBuilder s, int n);
[DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
public static string All() {
  var o = new System.Text.StringBuilder();
  EnumWindows((h, l) => { R r; int c; GetWindowRect(h, out r); DwmGetWindowAttribute(h, 14, out c, 4);
    if (IsWindowVisible(h) && c == 0 && r.r - r.l > 20) { var s = new System.Text.StringBuilder(200); GetClassName(h, s, 200); if (s.ToString().Contains("Overflow") || s.ToString().Contains("Xaml")) o.Append(s + " " + r.l + "," + r.t + " " + r.r + "," + r.b + "\n"); }
    return true; }, IntPtr.Zero);
  return o.ToString(); }
'@
$busy = Start-Process powershell -PassThru -WindowStyle Hidden -ArgumentList '-Command', 'Add-Type -A System.Windows.Forms,System.Drawing; $k = foreach ($i in 1..9) { $n = New-Object Windows.Forms.NotifyIcon; $n.Icon = @([Drawing.SystemIcons]::Shield, [Drawing.SystemIcons]::Information, [Drawing.SystemIcons]::Error)[$i % 3]; $n.Text = "one $i"; $n.Visible = $true; $n }; [Windows.Forms.Application]::Run()'
Start-Sleep 3
Go 200 200; Open; Until 'the dock is there' { Seats } 8
# a place inside the arrow, as the accessibility of Windows tells it
Add-Type -A UIAutomationClient, UIAutomationTypes
function Arrow {
    $bar = [Windows.Automation.AutomationElement]::RootElement.FindFirst('Children', (New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ClassNameProperty, 'Shell_TrayWnd')))
    $all = $bar.FindAll('Descendants', (New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ClassNameProperty, 'SystemTray.NormalButton')))
    foreach ($e in $all) { $r = $e.Current.BoundingRectangle; if ($e.Current.AutomationId -eq 'SystemTrayIcon' -and $r.Width -gt 8) { return $r } }
}
function Case($n, [string[]]$a) {
    Order $a; Start-Sleep 2; $r = Arrow
    if (-not $r) { Say "$n has an arrow" $false; return }
    Go ([int]($r.X + $r.Width / 2)) ([int]($r.Y + $r.Height / 2)); Start-Sleep -Milliseconds 400; Click left; Start-Sleep -Milliseconds 1300
    See "overflow-$n" 500; $at = [N.W]::All()
    $whole = $at -match 'Overflow\S* (-?\d+),(-?\d+) (-?\d+),(-?\d+)' -and [int]$Matches[1] -ge 0 -and [int]$Matches[3] -le $w -and [int]$Matches[4] -le $h
    Say "$n, the whole window is on the monitor" $whole "arrow at $([int]$r.X), monitor $w x $h, $($at -replace "`n", ' ; ')"
    [Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep -Milliseconds 700; if ([N.W]::All() -match 'Overflow') { Click left; Start-Sleep -Milliseconds 700 }; Go 200 200
}
Case 'all' '--style', 'dock-glass'
Case 'few' '--set', 'tray-scale=1.1,tray-glass=off', '--hide', 'icons,keyboard,network,clock,date,bell,desktop'
Case 'far' '--set', 'default=1,tray-gap=300', '--hide', 'none'
Quit; Start-Sleep 1; Stop-Process $busy -Force
"falls: $(Falls)"
Diary | Where-Object { $_ -match 'overflow' } | Select-Object -Last 8
