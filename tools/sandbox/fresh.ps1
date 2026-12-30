# A new Explorer in the Sandbox with the piece that was just built: the one that is in it stays until it ends.
$out = 'C:\soleira\out'; $here = 'C:\proof'
Get-Process Soleira -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
Stop-Process -Name explorer -Force; Start-Sleep 1
Copy-Item "$out\soleira_tap.dll" $here -Force
if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer }
Start-Sleep 5
"the same piece: $((Get-FileHash "$out\soleira_tap.dll").Hash -eq (Get-FileHash "$here\soleira_tap.dll").Hash)"
