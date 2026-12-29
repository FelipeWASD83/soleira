# cargo with low priority and few jobs, for building while somebody is using the computer.
#   powershell -ExecutionPolicy Bypass -File tools\cargo-idle.ps1 test -p soleira-proof
# The whole workspace shares one target folder on purpose: cargo's own lock puts the builds in line.
# SOLEIRA_JOBS changes the number of jobs (3 by default, under a fifth of a 24-thread processor); SOLEIRA_PRIORITY the
# priority (BelowNormal by default: it gives way to everything a person uses. Idle stops completely on a busy machine).
if (-not $env:CARGO_BUILD_JOBS) {
    $env:CARGO_BUILD_JOBS = if ($env:SOLEIRA_JOBS) { $env:SOLEIRA_JOBS } else { '3' }
}
# Windows keeps low priority programs on the efficiency cores. When those are full, a compiler stands there ready and
# never gets a turn, even with other cores free: measured, 0% of a core before this and 96% after, at the same priority.
# So everything cargo starts is told it may use any core, and it still gives way like before.
$source = @"
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Threading;
public static class AnyCore {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct Entry { public uint size, usage, pid; public IntPtr heap; public uint module, threads, parent; public int pri; public uint flags; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)] public string exe; }
    [StructLayout(LayoutKind.Sequential)] struct Throttling { public uint version, control, state; }
    [DllImport("kernel32.dll")] static extern IntPtr CreateToolhelp32Snapshot(uint flags, uint pid);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern bool Process32FirstW(IntPtr h, ref Entry e);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern bool Process32NextW(IntPtr h, ref Entry e);
    [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
    [DllImport("kernel32.dll")] static extern bool SetProcessInformation(IntPtr h, int kind, ref Throttling t, uint size);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
    public static void Watch(uint root) {
        var t = new Thread(() => {
            var done = new HashSet<uint>();
            while (true) {
                var ours = new HashSet<uint> { root };
                var all = new List<Entry>();
                IntPtr s = CreateToolhelp32Snapshot(2, 0);
                var e = new Entry(); e.size = (uint)Marshal.SizeOf(typeof(Entry));
                for (bool ok = Process32FirstW(s, ref e); ok; ok = Process32NextW(s, ref e)) all.Add(e);
                CloseHandle(s);
                for (int n = -1; n != ours.Count;) { n = ours.Count; foreach (var x in all) if (ours.Contains(x.parent)) ours.Add(x.pid); }
                foreach (uint pid in ours) if (done.Add(pid)) {
                    IntPtr h = OpenProcess(0x200, false, pid);
                    if (h == IntPtr.Zero) continue;
                    var p = new Throttling { version = 1, control = 1, state = 0 };
                    SetProcessInformation(h, 4, ref p, 12);
                    CloseHandle(h);
                }
                Thread.Sleep(120);
            }
        });
        t.IsBackground = true; t.Priority = ThreadPriority.Highest; t.Start();
    }
}
"@
# compiled once and kept: the compiler of PowerShell takes long to start on a busy machine
$kept = Join-Path $env:TEMP 'soleira-any-core.dll'
if (-not (Test-Path $kept)) {
    try { Add-Type -TypeDefinition $source -OutputAssembly "$kept.$PID"; Move-Item "$kept.$PID" $kept -ErrorAction Stop } catch { }
}
if (Test-Path $kept) { Add-Type -Path $kept } else { Add-Type -TypeDefinition $source }
[AnyCore]::Watch([uint32]$PID)
# only now: compiling the few lines above with a low priority would take a minute on a busy machine
(Get-Process -Id $PID).PriorityClass = if ($env:SOLEIRA_PRIORITY) { $env:SOLEIRA_PRIORITY } else { 'BelowNormal' }
Set-Location (Split-Path $PSScriptRoot)
& cargo @args
exit $LASTEXITCODE
