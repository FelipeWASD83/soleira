# What the dock stands on: the strip over the bar, where Start opens, live pictures of windows, the keys of the taskbar.
. C:\soleira\out\soleira.ps1
Add-Type -Namespace N -Name K -MemberDefinition '[DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr x); [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr c);'
[void][N.K]::SetProcessDpiAwarenessContext([IntPtr](-4))
function Tap([byte[]]$k) { $k | ForEach-Object { [N.K]::keybd_event($_, 0, 0, [IntPtr]::Zero) }; [array]::Reverse($k); $k | ForEach-Object { [N.K]::keybd_event($_, 0, 2, [IntPtr]::Zero) } }
function Whole($n) { & $exe shot "$out\$n.png" way=gdi tall=1000 | Out-Null }
function Buttons {
    Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
    $c = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ClassNameProperty, 'Shell_TrayWnd')
    [System.Windows.Automation.AutomationElement]::RootElement.FindFirst('Children', $c).FindAll('Descendants', [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $i = $_.Current; if ($i.AutomationId -like 'Appid*') { "$($i.AutomationId) | $($i.Name)" } }
}
'--- the strip'
$p = Start-Process $exe -ArgumentList 'ground', 'reserve', 'more=44', 'seconds=9' -PassThru -WindowStyle Hidden -RedirectStandardOutput "$out\g1.txt"
Start-Sleep 2; $n = Window 'max' 5; Start-Sleep 3; Whole 'ground-1-maximized'; $n.WaitForExit()
Tap 0x5B; Start-Sleep 2; Whole 'ground-2-start'; Tap 0x5B; $p.WaitForExit(); Get-Content "$out\g1.txt"
'--- dead with it'
$p = Start-Process $exe -ArgumentList 'ground', 'reserve', 'more=44', 'seconds=1', 'die' -PassThru -WindowStyle Hidden; $p.WaitForExit(); Start-Sleep 1
& $exe ground work; Start-Sleep 3; & $exe ground work
& $exe ground reserve more=1 seconds=0.1; & $exe ground work
'--- live pictures'
Start-Process explorer 'C:\'; Start-Sleep 3; $t = (Get-Process | Where-Object { $_.MainWindowTitle } | Select-Object -First 1).MainWindowTitle; "of: $t"
Start-Process $exe -ArgumentList 'ground', "`"$t`"", 'thumb', 'seconds=4' -WindowStyle Hidden; Start-Sleep 2; Whole 'ground-3-thumb'; Start-Sleep 3
'--- names of the buttons'
Buttons
'--- keys with the buttons cut'
$p = Start-Process $exe -ArgumentList 'dock', 'region', 'seconds=9' -PassThru -WindowStyle Hidden; Start-Sleep 2; Whole 'ground-4-cut'
Tap 0x5B, 0x54; Start-Sleep 1; Whole 'ground-5-win-t'; Tap 0x1B; Start-Sleep 1; Tap 0x5B, 0x31; Start-Sleep 2; Whole 'ground-6-win-1'; Tap 0x5B; Start-Sleep 2; Whole 'ground-7-start-cut'; Tap 0x5B
$p.WaitForExit(); Start-Sleep 1; Shot 'ground-back'

"falls $(Falls)"
