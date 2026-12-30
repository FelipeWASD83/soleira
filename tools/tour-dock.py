"""The dock of the real program on the real screens, only while nobody is there: the one of glass on the main monitor and
the frosted one on the other.

    python tools/tour-dock.py <folder for pictures> [--idle 300]

Only a version that passed all the batteries of the Sandbox, and never with TranslucentTB on. It runs from a folder of its
version, because the Explorer keeps the piece of the version before. It moves the pointer and never clicks. The first touch
on the mouse or the keyboard gives the taskbar back and ends it. The choices of the person are not touched.
"""
import ctypes
import os
import re
import shutil
import subprocess
import sys
import time
from ctypes import wintypes

import prove
from prove import ROOT

OUT = os.path.abspath(sys.argv[1])
VERSION = re.search(r'^version = "(.+)"', open(os.path.join(ROOT, "Cargo.toml"), encoding="utf-8").read(), re.M)[1]
RUN = os.path.join(ROOT, "build", "run-" + VERSION)
APP, PROOF = (os.path.join(RUN, n) for n in ("Soleira.exe", "soleira-proof.exe"))
HOME, DIARY = os.path.join(OUT, "home"), os.path.join(OUT, "diary.txt")
ENV = {**os.environ, "SOLEIRA_HOME": HOME, "APPDATA": HOME, "SOLEIRA_LOG": DIARY}
user = ctypes.windll.user32
user.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))


class Touched(Exception):
    pass


def gather():
    """What is tested is what was compiled: a file the Explorer holds and that is another one is an error."""
    os.makedirs(RUN, exist_ok=True)
    for f in (r"target\release\Soleira.exe", r"target\release\soleira-proof.exe", r"build\tap\soleira_tap.dll"):
        a, b = os.path.join(ROOT, f), os.path.join(RUN, os.path.basename(f))
        if not os.path.exists(b) or open(a, "rb").read() != open(b, "rb").read():
            shutil.copyfile(a, b)


class Hand:
    def __init__(self):
        self.first, self.mark = self.where(), prove.touched()
        self.put = self.first

    @staticmethod
    def where():
        p = wintypes.POINT()
        user.GetCursorPos(ctypes.byref(p))
        return p.x, p.y

    def go(self, x, y):
        self.look()
        self.put = int(x), int(y)
        user.SetCursorPos(*self.put)
        # Windows takes a moment to say the new place: read too soon, our own step looks like the hand of somebody
        until = time.time() + 0.05
        while self.where() != self.put and time.time() < until:
            time.sleep(0.001)
        self.mark = prove.touched()

    def look(self):
        if self.where() != self.put:
            raise Touched(f"the pointer went from {self.put} to {self.where()}")
        if prove.touched() != self.mark:
            raise Touched("a key, a button or the wheel")

    def wait(self, seconds):
        until = time.time() + seconds
        while time.time() < until:
            self.look()
            time.sleep(0.02)


def seats():
    """Where the things of each dock are, by the corner of its window, as the diary tells."""
    found = {}
    for line in open(DIARY, encoding="utf-8"):
        if m := re.search(r"seats from (-?\d+),(-?\d+): (.*)$", line):
            x, y = int(m[1]), int(m[2])
            found[x, y] = [(n, x + int(a), y + int(b)) for n, a, b in re.findall(r"([^=;]+)=(-?\d+),(-?\d+)", m[3])]
    return found


def main():
    os.makedirs(HOME, exist_ok=True)
    if os.path.exists(DIARY):
        os.remove(DIARY)
    running = subprocess.run(["tasklist"], capture_output=True, text=True, errors="replace").stdout
    for other in ("TranslucentTB", "Soleira.exe"):
        if other in running:
            sys.exit(f"{other} is on, and it is not ours to close")
    gather()
    while not prove.alone():
        time.sleep(1)
    hand = Hand()

    def shot(name, tall=220, which=(0, 1)):
        jobs = [subprocess.Popen([PROOF, "shot", os.path.join(OUT, f"{name}-{m}.png"), f"monitor={m}", f"tall={tall}"]) for m in which]
        while any(j.poll() is None for j in jobs):
            hand.wait(0.05)

    def film(name, monitor, frames=60, every=16, tall=150):
        return subprocess.Popen([PROOF, "film", os.path.join(OUT, f"film-{name}.png"), f"monitor={monitor}", f"frames={frames}", f"every={every}", f"tall={tall}"])

    try:
        shot("0-original")
        birth = film("birth", 0, 70, 30)
        subprocess.Popen([APP, "--startup"], env=ENV)
        hand.wait(1)
        for m, style in (("0", "dock-glass"), ("1", "dock-frosted")):
            subprocess.run([APP, "--style", style, "--monitor", m], env=ENV)
        while birth.poll() is None:
            hand.wait(0.05)
        hand.wait(1.5)
        shot("1-dock")
        for n, (corner, dock) in enumerate(sorted(seats().items(), key=lambda s: -len(s[1]))):
            print(n, corner, len(dock), "things")
            (_, x0, y0), (_, x1, y1) = dock[0], dock[-1]
            monitor = 0 if 0 <= x0 < user.GetSystemMetrics(0) and 0 <= y0 < user.GetSystemMetrics(1) else 1
            hand.go(x0, y0 + 4)
            f = film(f"wave-{monitor}", monitor, 90, 16)
            for i in range(120):
                hand.go(x0 + (x1 - x0) * i / 119, y0 + (y1 - y0) * i / 119 + 4)
                time.sleep(0.012)
            while f.poll() is None:
                hand.wait(0.05)
            middle = dock[len(dock) // 2]
            hand.go(middle[1], middle[2] + 4)
            hand.wait(1.6)
            shot(f"2-on-{monitor}", 520, (monitor,))
            hand.go(*hand.first)
            hand.wait(1.2)
        p = ["powershell", "-NoProfile", "-Command", "Get-Process Soleira | Sort-Object CPU | Select-Object -Last 1 | ForEach-Object { \"$($_.CPU) $([int]($_.PrivateMemorySize64/1MB))\" }"]
        a = subprocess.run(p, capture_output=True, text=True).stdout.split()
        hand.wait(10)
        b = subprocess.run(p, capture_output=True, text=True).stdout.split()
        print(f"ten seconds at rest: processor {a[0]} s to {b[0]} s, private memory {b[1]} MB")
        print("the whole tour")
    except Touched as why:
        print(f"somebody is here: stopped ({why})")
    finally:
        subprocess.run([APP, "--quit"], env=ENV)
        if hand.where() == hand.put:
            user.SetCursorPos(*hand.first)
    if not os.path.exists(DIARY):
        return print("it had not opened yet: nothing was changed")
    with open(DIARY, encoding="utf-8") as f:
        print("\n".join(l.strip() for l in f if re.search("slow turn|took|a card in|refused|frames", l)))
    time.sleep(1.5)
    for m in (0, 1):
        subprocess.run([PROOF, "shot", os.path.join(OUT, f"9-back-{m}.png"), f"monitor={m}", "tall=220"])


if __name__ == "__main__":
    main()
