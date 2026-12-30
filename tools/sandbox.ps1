# Opens the Windows Sandbox with the proof inside, waits for its answer and shows it.
# The real Explorer is not touched. Needs the Windows Sandbox feature, turned on by the owner of the computer.
param([ValidateSet('inside', 'together', 'open')][string]$Battery = 'inside', [string]$Out = "$PSScriptRoot\..\build\sandbox\$Battery")
$ErrorActionPreference = 'Stop'
if (-not (Test-Path "$env:SystemRoot\System32\WindowsSandbox.exe")) { throw 'the Windows Sandbox is not turned on' }
$root = (Resolve-Path "$PSScriptRoot\..").Path
$in = "$root\build\sandbox-in"
Remove-Item $in -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $in, $Out | Out-Null
$Out = (Resolve-Path $Out).Path
Copy-Item "$root\build\Soleira.exe", "$root\build\soleira-proof.exe", "$root\build\tap\soleira_tap.dll", "$PSScriptRoot\sandbox\*.ps1" $in
@"
<Configuration>
  <Networking>Disable</Networking>
  <AudioInput>Disable</AudioInput>
  <VideoInput>Disable</VideoInput>
  <ClipboardRedirection>Disable</ClipboardRedirection>
  <PrinterRedirection>Disable</PrinterRedirection>
  <VGpu>Enable</VGpu>
  <MappedFolders>
    <MappedFolder><HostFolder>$in</HostFolder><SandboxFolder>C:\soleira\in</SandboxFolder><ReadOnly>true</ReadOnly></MappedFolder>
    <MappedFolder><HostFolder>$Out</HostFolder><SandboxFolder>C:\soleira\out</SandboxFolder><ReadOnly>false</ReadOnly></MappedFolder>
  </MappedFolders>
  <LogonCommand><Command>powershell.exe -ExecutionPolicy Bypass -WindowStyle Hidden -File C:\soleira\in\$Battery.ps1</Command></LogonCommand>
</Configuration>
"@ | Set-Content "$in\proof.wsb" -Encoding utf8
if (Get-Process vmmemWindowsSandbox, WindowsSandboxRemoteSession -ErrorAction SilentlyContinue) { throw 'a Sandbox is already open: close it first' }
Remove-Item "$Out\log.txt" -ErrorAction SilentlyContinue
Start-Process "$in\proof.wsb"
$until = (Get-Date).AddMinutes(6)
while ((Get-Date) -lt $until -and -not ((Test-Path "$Out\log.txt") -and (Get-Content "$Out\log.txt" -Tail 1) -match ' end$')) { Start-Sleep 2 }
Get-Content "$Out\log.txt" -Encoding utf8
