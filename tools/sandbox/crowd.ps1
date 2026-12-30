# Too many programs for the screen, and a program with fifty windows: crowd.ps1 [how many programs]
. C:\soleira\out\soleira.ps1
. C:\soleira\out\dock.ps1
$n = if ($args) { [int]$args[0] } else { 40 }
$f = "$env:USERPROFILE\.soleira\config.json"; $c = Get-Content $f -Raw | ConvertFrom-Json
$pins = @(Get-ChildItem C:\Windows\System32\*.exe | Where-Object { $_.VersionInfo.FileDescription -and $_.Length -gt 150kb } | Select-Object -First $n | ForEach-Object { @{ id = $_.FullName; file = $_.FullName; name = $_.VersionInfo.FileDescription } })
$c | Add-Member dock @{ pins = $pins } -Force; [IO.File]::WriteAllText($f, ($c | ConvertTo-Json -Depth 6))
Go 200 200; Open; Until 'the dock is there' { Seats } 8; Start-Sleep 2; See 'crowd-0' 260
"screen $([Windows.Forms.SystemInformation]::PrimaryMonitorSize) seats $(((Seats) -split ' ; ').Count)"
$x = Window 'fifty' 26; Start-Sleep 6; Go 200 200; See 'crowd-1' 260
$s = Seat 'powershell'; if (-not $s) { $s = Seat 'PowerShell' }; "the fifty are at $s"
if ($s) { Go $s[0] $s[1]; Start-Sleep -Milliseconds 1500; See 'crowd-2' 900 }
$m = Seat 'More'; "the rest is at $m"
if ($m) { Go $m[0] $m[1]; Start-Sleep -Milliseconds 400; Click left; Start-Sleep 1; See 'crowd-3' 900; [Windows.Forms.SendKeys]::SendWait('{ESC}') }
Go 200 200; $p = (Ours)[0]; "memory $([int]($p.PrivateMemorySize64 / 1MB)) MB"
Diary | Where-Object { $_ -match 'took|slow|refused|no dock' }
$x | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep 1; Quit; $c.dock = @{}; [IO.File]::WriteAllText($f, ($c | ConvertTo-Json -Depth 6)); Start-Sleep 1; Original 'crowd-back'; "falls: $(Falls)"
