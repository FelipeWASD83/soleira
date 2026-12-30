# One window of a kind, for some seconds: full, max, secret (over the whole screen, captures not allowed), fifty.
param($kind, [double]$seconds)
Add-Type -A System.Windows.Forms, System.Drawing
Add-Type -Namespace N -Name W -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetWindowDisplayAffinity(IntPtr h, uint a);'
[Windows.Forms.Application]::EnableVisualStyles()
$end = (Get-Date).AddSeconds($seconds); $all = @()
$n = if ($kind -eq 'fifty') { 50 } else { 1 }
1..$n | ForEach-Object {
    $f = New-Object Windows.Forms.Form; $f.Text = "window $_"; $f.BackColor = [Drawing.Color]::FromArgb(210, 60, 60)
    if ($kind -eq 'full' -or $kind -eq 'secret') { $f.FormBorderStyle = 'None'; $f.StartPosition = 'Manual'; $f.Bounds = [Windows.Forms.Screen]::PrimaryScreen.Bounds }
    if ($kind -eq 'secret') { $f.Height -= 1 }
    if ($kind -eq 'max') { $f.WindowState = 'Maximized' }
    $f.Show(); if ($kind -eq 'secret') { [void][N.W]::SetWindowDisplayAffinity($f.Handle, 1); $f.SendToBack() } elseif ($kind -eq 'full') { $f.TopMost = $true; $f.Activate() }
    $all += $f; [Windows.Forms.Application]::DoEvents()
}
while ((Get-Date) -lt $end) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 15 }
$all | ForEach-Object { $_.Close() }
