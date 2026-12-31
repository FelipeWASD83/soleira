"""What the bars become on the real screens, only while nobody is there: free, under a window, with Start open, and in the
colors of the wallpaper.

    python tools/tour-scene.py <folder for pictures> [--idle 300]

Only a version that passed all the batteries of the Sandbox, and never with TranslucentTB on. The windows it uses are its own.
It never clicks; Start is opened and closed with the key. The first touch on the mouse or the keyboard gives the taskbar back and
ends it. The choices of the person are not touched. The pictures show the desktop of the person: they never go to git.
"""
import ctypes
import importlib
import os
import re
import subprocess
import sys
import time
import tkinter
from ctypes import wintypes

import prove

tour = importlib.import_module("tour-dock")
OUT, APP, PROOF, ENV, DIARY, user = tour.OUT, tour.APP, tour.PROOF, tour.ENV, tour.DIARY, tour.user
WIN, ESC = 0x5B, 0x1B
PAIRS = [("islands-glass", "islands-glass"), ("transparent", "floating-glass"), ("dock-glass", "dock-frosted")]


def monitors():
    """Left, top, right and bottom of each, the main one first."""
    found = []
    kind = ctypes.WINFUNCTYPE(ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p, ctypes.POINTER(wintypes.RECT), ctypes.c_void_p)
    user.EnumDisplayMonitors(None, None, kind(lambda m, dc, r, data: found.append((r[0].left, r[0].top, r[0].right, r[0].bottom)) or 1), None)
    return sorted(found, key=lambda r: r[:2] != (0, 0))


def scene(place):
    """What the program says that goes on in the monitor that begins there."""
    with open(DIARY, encoding="utf-8") as f:
        text = f.read()
    names = {(int(x), int(y)): n for n, x, y in re.findall(r"dressed (\S+) \S+ at \((-?\d+), (-?\d+)\)", text)}
    said = re.findall(re.escape(names.get(place, "?")) + r": (Free|Window|Panel)$", text, re.M)
    return said[-1] if said else "nothing"


def main():
    os.makedirs(tour.HOME, exist_ok=True)
    if os.path.exists(DIARY):
        os.remove(DIARY)
    running = subprocess.run(["tasklist"], capture_output=True, text=True, errors="replace").stdout
    for other in ("TranslucentTB", "Soleira.exe"):
        if other in running:
            sys.exit(f"{other} is on, and it is not ours to close")
    tour.gather()
    screens = monitors()
    while not prove.alone():
        time.sleep(1)
    hand = tour.Hand()
    root = tkinter.Tk()
    root.withdraw()
    window = tkinter.Toplevel(root, bg="#202124")
    window.title("Soleira")
    window.withdraw()

    def wait(seconds):
        until = time.time() + seconds
        while time.time() < until:
            root.update()
            hand.look()
            time.sleep(0.01)

    def shot(name, which=(0, 1)):
        jobs = [subprocess.Popen([PROOF, "shot", os.path.join(OUT, f"{name}-{m}.png"), f"monitor={m}", "tall=200"]) for m in which]
        while any(j.poll() is None for j in jobs):
            wait(0.03)

    def key(k):
        hand.look()
        user.keybd_event(k, 0, 0, 0)
        user.keybd_event(k, 0, 2, 0)
        time.sleep(0.05)
        hand.mark = prove.touched()

    def put(m):
        """The window, maximized on a monitor."""
        x, y, w, h = screens[m]
        w, h = w - x, h - y
        window.state("normal")
        window.geometry(f"{w // 2}x{h // 3}+{x + w // 8}+{y + h // 8}")
        wait(0.3)
        window.state("zoomed")

    def expect(what, m, *good):
        now = scene(screens[m][:2])
        print("ok    " if now in good else "FAILED", what, f"on monitor {m}: {now}")

    try:
        shot("0-original")
        subprocess.Popen([APP, "--startup"], env=ENV)
        wait(3)
        for n, pair in enumerate(PAIRS, 1):
            for m, style in enumerate(pair):
                subprocess.run([APP, "--style", style, "--monitor", str(m)], env=ENV)
            # the windows of the person stay where they are: what a free desktop gives is asked for by hand
            subprocess.run([APP, "--when", "change=off"], env=ENV)
            wait(3)
            shot(f"{n}-a-free")
            subprocess.run([APP, "--when", "change=on"], env=ENV)
            for m in (0, 1):
                put(m)
                wait(1.3)
                shot(f"{n}-b-window-on-{m}")
                expect(f"{pair[m]}, a window maximized", m, "Window")
            window.withdraw()
            wait(0.8)
            key(WIN)
            wait(1.5)
            shot(f"{n}-c-start")
            expect(f"{pair[0]}, Start open", 0, "Panel")
            key(ESC)
            wait(0.8)
        # from one monitor to the other, many times in a few seconds
        for i in range(12):
            put(i % 2)
        wait(1.2)
        shot("4-after-twelve")
        expect("after twelve changes", 1, "Window")
        window.withdraw()
        subprocess.run([APP, "--when", "change=off"], env=ENV)
        for name, args in (("5-color", ["--style", "color"]), ("6-ink", ["--style", "islands-glass", "--set", "color=wallpaper"])):
            subprocess.run([APP, *args, "--monitor", "all"], env=ENV)
            wait(5)
            shot(name)
        print("the whole tour")
    except tour.Touched as why:
        print(f"somebody is here: stopped ({why})")
    finally:
        root.destroy()
        subprocess.run([APP, "--quit"], env=ENV)
    if not os.path.exists(DIARY):
        return print("it had not opened yet: nothing was changed")
    with open(DIARY, encoding="utf-8") as f:
        print("\n".join(l.strip() for l in f if re.search("slow turn|a card in|refused|wallpaper|: (Free|Window|Panel)$", l)))
    time.sleep(1.5)
    for m in (0, 1):
        subprocess.run([PROOF, "shot", os.path.join(OUT, f"9-back-{m}.png"), f"monitor={m}", "tall=200"])


if __name__ == "__main__":
    main()
