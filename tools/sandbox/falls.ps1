# The program and the Explorer being killed, frozen and slow: the bar of Windows must always come back whole.
. C:\soleira\out\soleira.ps1
Open; Start-Sleep 4; Dressed 'a-open'
Quit; Original 'b-quit'; Say 'nothing of ours stays' (-not (Ours)) "$((Ours).Count) processes"

Open; Start-Sleep 4; Ours | Select-Object -First 1 | Stop-Process -Force; Start-Sleep 2
Original 'c-killed'; Say 'the watcher goes too' (-not (Ours)) "$((Ours).Count) processes"

Open; Start-Sleep 4; $p = (Ours)[0]; [void][N.P]::NtSuspendProcess($p.Handle); Start-Sleep 1
$t = Get-Date
foreach ($k in 0x11, 0x12, 0x10, 0x42) { [N.P]::keybd_event($k, 0, 0, [IntPtr]::Zero) }
foreach ($k in 0x42, 0x10, 0x12, 0x11) { [N.P]::keybd_event($k, 0, 2, [IntPtr]::Zero) }
$p.WaitForExit(5000) | Out-Null; $s = ((Get-Date) - $t).TotalSeconds; Start-Sleep 2
Original 'd-stuck-shortcut'; Say 'the shortcut ended the stuck program' $p.HasExited "$([math]::Round($s, 1)) s"
Say 'it stays resting, with its icon' ((Ours).Count -eq 1 -and -not (Config).on)

Open; Start-Sleep 4; $p = (Ours)[0]; [void][N.P]::NtSuspendProcess($p.Handle)
Order '--restore'; Start-Sleep 2
Original 'e-stuck-restore'


# a program that takes long to die: the one that comes in its place waits for it
Quit; $m = New-Object Threading.Mutex $true, 'Local\Soleira'; Open '--resting'; Start-Sleep 5; $m.ReleaseMutex(); $m.Dispose(); Start-Sleep 3
Say 'the next one waits for the one that is dying' ((Ours).Count -ge 1) "$((Ours).Count) processes"; Quit

# a dead program that Windows does not let go, as with a busy card: the bar does not wait for it. Here a debugger lets it
# live and die, and holds only the last step of it
Add-Type -TypeDefinition @'
using System; using System.Threading; using System.Runtime.InteropServices;
public static class Grave {
    [DllImport("kernel32.dll")] static extern bool DebugActiveProcess(int p);
    [DllImport("kernel32.dll")] static extern bool WaitForDebugEvent(byte[] e, uint ms);
    [DllImport("kernel32.dll")] static extern bool ContinueDebugEvent(int p, int t, uint how);
    public static volatile bool Holding, Dead; static ManualResetEvent go;
    public static void Hold(int pid) {
        Holding = Dead = false; go = new ManualResetEvent(false);
        var t = new Thread(() => {
            if (!DebugActiveProcess(pid)) return;
            Holding = true; var e = new byte[256];
            for (;;) {
                if (!WaitForDebugEvent(e, 20000)) return;
                int code = BitConverter.ToInt32(e, 0); bool end = code == 5;
                if (end) { Dead = true; go.WaitOne(20000); }
                // the exceptions are of the program, but the first one, that only says that the debugger came
                bool ours = code != 1 || BitConverter.ToUInt32(e, 16) == 0x80000003;
                ContinueDebugEvent(BitConverter.ToInt32(e, 4), BitConverter.ToInt32(e, 8), ours ? 0x00010002u : 0x80010001u);
                if (end) return;
            }
        });
        t.IsBackground = true; t.Start();
    }
    public static void Bury() { go.Set(); }
}
'@
foreach ($way in 'restore', 'shortcut') {
    Open; Start-Sleep 4; $p = (Ours)[0]; [Grave]::Hold($p.Id); Start-Sleep 1
    if ($way -eq 'restore') { $x = Start-Process $app '--restore' -PassThru } else {
        foreach ($k in 0x11, 0x12, 0x10, 0x42) { [N.P]::keybd_event($k, 0, 0, [IntPtr]::Zero) }
        foreach ($k in 0x42, 0x10, 0x12, 0x11) { [N.P]::keybd_event($k, 0, 2, [IntPtr]::Zero) }
    }
    Start-Sleep -Milliseconds 1800; $still = -not $p.WaitForExit(0)
    Original "f-held-$way"; Say 'and the dead one was still there' ([Grave]::Holding -and [Grave]::Dead -and $still)
    [Grave]::Bury(); Start-Sleep 3; Quit
}
Diary | Select-String 'gave it back' | ForEach-Object Line
