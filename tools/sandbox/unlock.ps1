# The Sandbox may be born with Smart App Control on, and then nothing that was built here opens. Turns it off in there, and only
# in there: the Sandbox is thrown away when it closes. Outside of it this does nothing.
if ($env:USERNAME -ne 'WDAGUtilityAccount' -or -not (Test-Path C:\soleira\out)) { throw 'this is not the Sandbox' }
$key = 'HKLM:\SYSTEM\CurrentControlSet\Control\CI\Policy'
"before: $((Get-ItemProperty $key).VerifiedAndReputablePolicyState)"
Set-ItemProperty $key VerifiedAndReputablePolicyState 0 -Type DWord
'' | CiTool.exe --refresh | Select-Object -Last 2
"after: $((Get-ItemProperty $key).VerifiedAndReputablePolicyState)"
Start-Sleep 2
try { & C:\soleira\out\soleira-proof.exe same x y 2>&1 | Out-Null; "a program of ours opens: exit $LASTEXITCODE" } catch { "still refused: $($_.Exception.Message)" }
