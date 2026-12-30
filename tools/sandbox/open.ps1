# Only opens the Sandbox and waits: the orders come one by one from tools/in-sandbox.sh.
. $PSScriptRoot\common.ps1
Start-Sleep 8
Say "Windows $((Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').CurrentBuild), explorer $((Shell).Id)"
Say 'end'
