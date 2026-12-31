# Soleira as Desktop Glow brings it, for real and only here: installed by the setup, dressed, installed again with the piece
# in Explorer, and taken away. Before: dist\DesktopGlow-Setup.exe of desktop-glow copied to build\sandbox\open.
. "$PSScriptRoot\soleira.ps1"
$root = "$env:LOCALAPPDATA\Programs\Soleira"; $data = "$env:USERPROFILE\.soleira"
$menu = [Environment]::GetFolderPath('Programs'); $run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$falls = Falls
$setup = "$env:TEMP\DesktopGlow-Setup.exe"; Copy-Item "$out\DesktopGlow-Setup.exe" $setup -Force
function Setup($file, $arguments) { $p = Start-Process $file -ArgumentList $arguments -PassThru -WindowStyle Hidden; if (-not $p.WaitForExit(60000)) { $p.Kill(); return -1 }; $p.ExitCode }
$o = [ordered]@{}; 'ilha', 'relogio', 'fundoVivo', 'cursors', 'gearHub', 'acervo', 'lume', 'afinador', 'ilhaEmoji', 'orla', 'leme' | ForEach-Object { $o[$_] = $false }
$o.launchWhenDone = $true; $o.installMissing = $false
$none = "$env:TEMP\glow-none.json"; $with = "$env:TEMP\glow-soleira.json"
[IO.File]::WriteAllText($none, ($o | ConvertTo-Json)); $o.soleira = $true; [IO.File]::WriteAllText($with, ($o | ConvertTo-Json))
[void](Setup $setup @('--install-silent', $none, '--lang', 'pt'))
Say 'it does not come unless it is asked for' (-not (Test-Path $root))
Say 'the setup installs it' ((Setup $setup @('--install-silent', $with, '--lang', 'pt')) -eq 0 -and (Test-Path "$root\*\soleira_tap.dll") -and (Test-Path "$menu\Soleira.lnk") -and "$((Get-ItemProperty $run).Soleira)" -match '--startup$')
Start-Sleep 7; Dressed 'glow-1'
Say 'and again over itself, with the piece in Explorer' ((Setup $setup @('--install-silent', $with, '--lang', 'pt')) -eq 0)
Start-Sleep 7; Dressed 'glow-2'
$un = "$env:LOCALAPPDATA\Programs\DesktopGlow\Uninstall.exe"
Say 'the uninstaller takes it' ((Setup $un @('--uninstall-silent')) -eq 0)
Start-Sleep 1
Say 'nothing stays but the settings' (-not (Test-Path $root) -and -not (Test-Path "$menu\Soleira.lnk") -and -not (Test-Path "$menu\Devolver a barra do Windows.lnk") -and -not (Get-ItemProperty $run).Soleira -and -not (Ours) -and (Test-Path "$data\config.json"))
Original 'glow-gone'
Say 'Explorer never fell' ((Falls) -eq $falls)
Get-Content "$env:TEMP\DesktopGlow\setup.log" -Tail 12 -ErrorAction SilentlyContinue
