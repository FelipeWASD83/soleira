"""Runs the proofs on the real desktop, only while nobody is using the computer.

python tools/prove.py <folder for pictures> [--idle 300] [--only a,b] [--bare]

It waits until there was no mouse or keyboard for that long, runs each step, and kills the running one the instant
somebody touches the computer. With --bare the piece in the Explorer is on during each step: only after the batteries of
the Sandbox passed. (The watcher of the proof gives the taskbar back.) A step that was cut runs again next time.
"""
import ctypes, os, subprocess, sys, time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
EXE = os.path.join(ROOT, "build", "soleira-proof.exe")
OUT = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "build", "real"))
DLL = os.path.join(ROOT, "build", "tap", "soleira_tap.dll")
BARE = "--bare" in sys.argv
IDLE = float(sys.argv[sys.argv.index("--idle") + 1]) if "--idle" in sys.argv else 300

ONLY = sys.argv[sys.argv.index("--only") + 1].split(",") if "--only" in sys.argv else []


class Last(ctypes.Structure):
    _fields_ = [("size", ctypes.c_uint), ("tick", ctypes.c_uint)]


def touched():
    last = Last(8, 0)
    ctypes.windll.user32.GetLastInputInfo(ctypes.byref(last))
    return last.tick


def idle():
    return ((ctypes.windll.kernel32.GetTickCount() - touched()) & 0xFFFFFFFF) / 1000


def alone():
    """Nobody at the mouse, and nothing in full screen: a game with a controller or a film do not count as idle."""
    if idle() < IDLE:
        return False
    state = ctypes.c_int(0)
    ctypes.windll.shell32.SHQueryUserNotificationState(ctypes.byref(state))
    user = ctypes.windll.user32
    rect = (ctypes.c_long * 4)()
    front = user.GetForegroundWindow()
    name = ctypes.create_unicode_buffer(64)
    user.GetClassNameW(ctypes.c_void_p(front), name, 64)
    user.GetWindowRect(ctypes.c_void_p(front), rect)
    whole = rect[2] - rect[0] >= user.GetSystemMetrics(0) and rect[3] - rect[1] >= user.GetSystemMetrics(1)
    return state.value in (5, 6, 7) and not (whole and name.value not in ("WorkerW", "Progman"))


def steps():
    p = lambda n: "picture=" + os.path.join(OUT, n + ".png")
    yield "selfie", ["selfie"]
    yield "bar", ["veil", "ways", "seconds=5", p("bar")]
    yield "islands", ["veil", "islands", "seconds=4", p("islands")]
    yield "start-open", ["veil", "start", "seconds=6", p("start-open")]
    yield "hidden", ["veil", "ways", "nofilter", "seconds=5", p("hidden")]
    for wall in ("light", "text", "color"):
        yield "bar-" + wall, ["veil", "seconds=3", "cover=" + wall, p("bar-" + wall)]
        yield "moving-" + wall, ["veil", "islands", "moving", "seconds=5", "cover=" + wall, p("moving-" + wall)]
    yield "dock", ["dock", "region", "ways", "seconds=5", p("dock")]
    yield "dock-wave", ["dock", "region", "pointer=-20", "seconds=4", p("dock-wave")]
    yield "cost-still", ["veil", "cover=flat", "seconds=10"]
    for fps in (30, 60, 250):
        yield f"cost-{fps}", ["veil", f"fps={fps}", "seconds=8"]
    yield "cost-dock-60", ["dock", "region", "fps=60", "seconds=8"]
    yield "upright", ["veil", "monitor=1", "seconds=4", p("upright")]


def main():
    ctypes.windll.user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
    os.makedirs(OUT, exist_ok=True)
    others = subprocess.run(["tasklist"], capture_output=True, text=True, errors="replace").stdout
    if BARE and "TranslucentTB" in others:
        sys.exit("TranslucentTB is on: two programs dressing the same taskbar fight, and it is not ours to close")
    todo = [s for s in steps() if not ONLY or s[0] in ONLY]
    log = open(os.path.join(OUT, "log.txt"), "a", encoding="utf-8")
    while todo:
        while not alone():
            time.sleep(2)
        mark = touched()
        name, args = todo[0]
        out = open(os.path.join(OUT, "step.txt"), "w+", encoding="utf-8")
        bare = subprocess.Popen([EXE, "bare", "seconds=60", "dll=" + DLL], stdout=subprocess.DEVNULL) if BARE else None
        if bare:
            time.sleep(0.7)
        run = subprocess.Popen([EXE, *args], stdout=out, stderr=subprocess.STDOUT)
        cut = False
        while run.poll() is None:
            if touched() != mark:
                run.kill()
                cut = True
                break
            time.sleep(0.05)
        run.wait()
        if bare:
            bare.kill()
        time.sleep(0.5)
        out.seek(0)
        text = out.read()
        out.close()
        print(f"== {name}{' (cut)' if cut else ''}\n{text}", file=log, flush=True)
        print(f"== {name}{' (cut)' if cut else ''}\n{text}", flush=True)
        if not cut:
            todo.pop(0)


if __name__ == "__main__":
    main()
