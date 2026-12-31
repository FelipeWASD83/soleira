# One window of a kind, for some seconds: full, game (the whole screen too, but not above everything), max, loose, secret (over the whole screen, captures not allowed), fifty, drag (a
# button at 300, 300 that gives a file to whoever takes it), text (maximized, with words at the bottom from second 6 to second 14).
param($kind, [double]$seconds)
Add-Type -A System.Windows.Forms, System.Drawing
Add-Type -Namespace N -Name W -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetWindowDisplayAffinity(IntPtr h, uint a); [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();'
# the ones that the mouse takes by the title have to be where they were asked to be
if ($kind -eq 'loose') { [void][N.W]::SetProcessDPIAware() }
[Windows.Forms.Application]::EnableVisualStyles()
$end = (Get-Date).AddSeconds($seconds); $all = @()
$n = if ($kind -eq 'fifty') { 50 } else { 1 }
1..$n | ForEach-Object {
    $f = New-Object Windows.Forms.Form; $f.Text = "window $_"; $f.BackColor = [Drawing.Color]::FromArgb(210, 60, 60)
    if ($kind -in 'full', 'game', 'secret') { $f.FormBorderStyle = 'None'; $f.StartPosition = 'Manual'; $f.Bounds = [Windows.Forms.Screen]::PrimaryScreen.Bounds }
    if ($kind -eq 'secret') { $f.Height -= 1 }
    if ($kind -in 'max', 'text') { $f.WindowState = 'Maximized' }
    if ($kind -eq 'loose') { $f.StartPosition = 'Manual'; $f.Bounds = New-Object Drawing.Rectangle 400, 150, 900, 500 }
    if ($kind -eq 'drag') {
        $f.StartPosition = 'Manual'; $f.Bounds = New-Object Drawing.Rectangle 200, 200, 400, 300
        $f.Add_MouseDown({ $d = New-Object Windows.Forms.DataObject; $l = New-Object Collections.Specialized.StringCollection; [void]$l.Add($env:DRAG_FILE); $d.SetFileDropList($l); [void]$this.DoDragDrop($d, 'Copy, Link, Move') })
    }
    # the first window of a hidden console is born hidden
    $f.Show(); if ($kind -in 'drag', 'loose', 'max', 'text') { $f.Hide(); $f.Show() }; if ($kind -eq 'drag') { $f.TopMost = $true }
    if ($kind -eq 'secret') { [void][N.W]::SetWindowDisplayAffinity($f.Handle, 1); $f.SendToBack() } elseif ($kind -eq 'full') { $f.TopMost = $true; $f.Activate() } elseif ($kind -eq 'game') { $f.Activate() }
    $all += $f; [Windows.Forms.Application]::DoEvents()
}
if ($kind -eq 'text') { $l = New-Object Windows.Forms.Label; $l.Dock = 'Bottom'; $l.Height = 70; $l.Font = New-Object Drawing.Font 'Segoe UI', 11; $l.Text = 'What somebody is reading at the bottom of the window ' * 9; $l.Visible = $false; $all[0].Controls.Add($l); $born = Get-Date }
while ((Get-Date) -lt $end) {
    if ($l) { $t = ((Get-Date) - $born).TotalSeconds; $v = $t -gt 6 -and $t -lt 14; if ($l.Visible -ne $v) { $l.Visible = $v } } [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 15 }
$all | ForEach-Object { $_.Close() }
