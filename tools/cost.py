"""What the glass costs to the whole computer: the graphics card and the compositor of Windows, with it and without it.

python tools/cost.py   (only while nobody is using the computer; stops at the first touch)
"""
import ctypes, os, re, subprocess, sys, time

sys.argv = [sys.argv[0], os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "build", "real")]
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
EXE = os.path.join(ROOT, "build", "soleira-proof.exe")
import prove

PS = r"""
$d = (Get-Process dwm)[0].Id; $s = (Get-Process soleira-proof -ErrorAction SilentlyContinue | Select-Object -First 1).Id
$c = Get-Counter '\GPU Engine(*engtype_3D)\Utilization Percentage', '\Process(dwm)\% Processor Time' -SampleInterval 5 -MaxSamples 1 -ErrorAction SilentlyContinue
$g = { param($p) [math]::Round((($c.CounterSamples | Where-Object { $_.InstanceName -like "pid_$($p)_*" }) | Measure-Object CookedValue -Sum).Sum, 2) }
"card: dwm $(& $g $d)%, soleira $(if ($s) { & $g $s } else { 0 })%; processor: dwm $([math]::Round(($c.CounterSamples | Where-Object { $_.Path -like '*process(dwm)*' }).CookedValue, 2))% of one core"
"""


def step(name, args):
    if not prove.alone():
        sys.exit("somebody is here")
    run = subprocess.Popen([EXE, *args], stdout=subprocess.PIPE, text=True) if args else None
    time.sleep(1)
    ask = subprocess.Popen(["powershell", "-NoProfile", "-Command", PS], stdout=subprocess.PIPE, text=True)
    mark = prove.touched()
    while ask.poll() is None:
        if prove.touched() != mark:
            if run:
                run.kill()
            sys.exit("somebody came back")
        time.sleep(0.05)
    print(f"== {name}\n{ask.stdout.read().strip()}")
    if run:
        print("\n".join(l for l in run.communicate()[0].splitlines() if re.search("frames|processor|given back", l)))
    sys.stdout.flush()


step("nothing", None)
step("animated, 60", ["veil", "fps=60", "seconds=9"])
step("animated, 250", ["veil", "fps=250", "seconds=9"])
step("still", ["veil", "cover=flat", "seconds=9"])
step("dock, 60", ["dock", "region", "fps=60", "seconds=9"])
step("nothing", None)
