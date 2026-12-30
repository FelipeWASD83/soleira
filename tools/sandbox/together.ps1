# Runs inside the Windows Sandbox: the piece, the glass and the dock at the same time, in both themes, with the Start menu
# and a maximized window, and with the Explorer slow.
. $PSScriptRoot\common.ps1
Add-Type -Namespace N -Name U -MemberDefinition '[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, string l, uint f, uint t, out IntPtr r);'
function Theme($light) {
    $k = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
    Set-ItemProperty $k SystemUsesLightTheme $light; Set-ItemProperty $k AppsUseLightTheme $light
    $r = [IntPtr]::Zero; [void][N.U]::SendMessageTimeout([IntPtr]0xffff, 0x1A, [IntPtr]::Zero, 'ImmersiveColorSet', 2, 2000, [ref]$r)
    Start-Sleep 2
}
function Bare($n) { $script:b = Begin "bare-$n" @('bare', 'seconds=60', $dll); Start-Sleep 1 }
function Off { Stop-Process $script:b -Force -ErrorAction SilentlyContinue; Start-Sleep 1 }

Start-Sleep 12
Say "Windows $((Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').CurrentBuild), explorer $((Shell).Id)"
foreach ($f in "$env:SystemRoot\explorer.exe", "$env:SystemRoot\SystemApps\MicrosoftWindows.Client.Core_cw5n1h2txyewy\Taskbar.View.dll") { Say "$((Get-FileHash $f -Algorithm MD5 -ErrorAction SilentlyContinue).Hash) $f" }

Run 'does the glass see itself' @('selfie')

# asked while the Explorer is frozen, and asked again after
$e = Shell; [void][N.P]::NtSuspendProcess($e.Handle)
$p = Begin 'asked-frozen' @('bare', 'seconds=1', $dll)
Start-Sleep 5; Say "asked while frozen: ended by itself $($p.HasExited)"
[void][N.P]::NtResumeProcess($e.Handle); $p.WaitForExit(15000) | Out-Null
Get-Content "$out\asked-frozen.txt", "$out\asked-frozen-error.txt" | ForEach-Object { Say "   $_" }
Run 'asked again' @('bare', 'seconds=0.5', $dll)

foreach ($t in @(@('light', 1, 'pale=1'), @('dark', 0, 'pale=0'))) {
    $n, $light, $pale = $t
    Theme $light; Shot "$n-0-original"
    Bare $n
    Shot "$n-1-bare"
    Run "$n bar" @('veil', 'seconds=2.5', $pale, "picture=$out\$n-2-bar.png")
    Run "$n islands" @('veil', 'islands', 'seconds=2.5', $pale, "picture=$out\$n-3-islands.png")
    Run "$n dock" @('dock', 'region', 'seconds=2.5', $pale, "picture=$out\$n-4-dock.png")
    Run "$n start" @('veil', 'start', 'seconds=6', $pale, "picture=$out\$n-5-start.png")
    foreach ($c in 'color', 'text') { Run "$n moving $c" @('veil', 'seconds=5', $pale, 'moving', "cover=$c", "picture=$out\$n-6-moving-$c.png") }
    $w = Start-Process powershell -PassThru -ArgumentList '-WindowStyle', 'Hidden', '-Command', 'Add-Type -A System.Windows.Forms; $f = New-Object Windows.Forms.Form; $f.BackColor = [Drawing.Color]::White; $f.Text = [string]123; $f.WindowState = [Windows.Forms.FormWindowState]::Maximized; [void]$f.ShowDialog()'
    Start-Sleep 3; Shot "$n-6-maximized-bare"
    Run "$n maximized" @('veil', 'seconds=2.5', $pale, "picture=$out\$n-6-maximized-glass.png")
    Stop-Process $w -Force -ErrorAction SilentlyContinue
    Start-Sleep 1; Off; Shot "$n-7-back"
}

# the theme changes with the piece on
Bare 'theme'; Theme 1; Shot 'theme-1-bare'; Off; Shot 'theme-2-back'

# the Explorer slow: awake a tenth of the time
$e = Shell; $p = Begin 'slow' @('bare', 'seconds=2', $dll)
1..40 | ForEach-Object { [void][N.P]::NtSuspendProcess($e.Handle); Start-Sleep -Milliseconds 90; [void][N.P]::NtResumeProcess($e.Handle); Start-Sleep -Milliseconds 10 }
$p.WaitForExit(10000) | Out-Null; Get-Content "$out\slow.txt", "$out\slow-error.txt" | ForEach-Object { Say "   slow: $_" }
Start-Sleep 1; Shot 'slow-back'
Say "explorer $((Shell).Id), falls $(Falls), handles $((Shell).HandleCount), memory $([int]((Shell).PrivateMemorySize64 / 1MB)) MB"
Say 'end'
