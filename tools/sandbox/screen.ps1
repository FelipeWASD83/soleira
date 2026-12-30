# The resolution changes under the program. The Sandbox has only the size of its window: tools/resize-sandbox.ps1 changes it
# from outside while this one looks.
. C:\soleira\out\soleira.ps1
Add-Type -AssemblyName System.Windows.Forms
Add-Type -Namespace N -Name D -MemberDefinition '[DllImport("user32.dll")] public static extern IntPtr SetProcessDpiAwarenessContext(IntPtr c); [DllImport("user32.dll")] public static extern int GetSystemMetrics(int i);'
[void][N.D]::SetProcessDpiAwarenessContext([IntPtr](-4))
function Size { "$([N.D]::GetSystemMetrics(0))x$([N.D]::GetSystemMetrics(1))" }
Open; Start-Sleep 4; Dressed 's0-open'; $was = Size; "size $was"; New-Item "$out\resize.go" -Force | Out-Null
$n = 1; $until = (Get-Date).AddSeconds(30)
while ((Get-Date) -lt $until -and $n -le 2) { $now = Size; if ($now -ne $was) { Start-Sleep 4; "size $now"; Shot "s$n-changed"; $was = $now; $n++ }; Start-Sleep -Milliseconds 200 }
Say 'the resolution changed twice' ($n -eq 3) ''
Quit; Shot 's9-back'
Diary | Select-String 'dressed|good|could|fell|closed'
