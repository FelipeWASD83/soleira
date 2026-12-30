# What the batteries of the Sandbox share.
$ErrorActionPreference = 'Continue'
if ($env:USERNAME -ne 'WDAGUtilityAccount') { throw 'only inside the Sandbox' }
$out = 'C:\soleira\out'
$here = 'C:\proof'
New-Item -ItemType Directory -Force $here | Out-Null
Copy-Item C:\soleira\in\* $here -Recurse -Force
Set-Location $here
$exe = "$here\soleira-proof.exe"
$dll = "dll=$here\soleira_tap.dll"
$log = "$out\log.txt"
function Say($t) { "$(Get-Date -Format HH:mm:ss) $t" | Out-File $log -Append -Encoding utf8 }
function Shot($n) { & $exe shot "$out\$n.png" way=gdi tall=140 | Out-Null }
function Run($what, [string[]]$a) { Say "== $what"; (& $exe @a) 2>&1 | ForEach-Object { Say "   $_" } }
function Begin($what, [string[]]$a) { Start-Process $exe -ArgumentList $a -PassThru -NoNewWindow -RedirectStandardOutput "$out\$what.txt" -RedirectStandardError "$out\$what-error.txt" }
function Shell { Get-Process explorer -ErrorAction SilentlyContinue | Sort-Object StartTime | Select-Object -First 1 }
function Falls { @(Get-WinEvent -FilterHashtable @{ LogName = 'Application'; Id = 1000, 1002 } -ErrorAction SilentlyContinue | Where-Object { $_.Message -match 'explorer.exe' }).Count }
Add-Type -Namespace N -Name P -MemberDefinition '[DllImport("ntdll.dll")] public static extern int NtSuspendProcess(IntPtr h); [DllImport("ntdll.dll")] public static extern int NtResumeProcess(IntPtr h);'

