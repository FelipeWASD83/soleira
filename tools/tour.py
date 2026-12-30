"""Photographs every style of the real program on the real taskbars, one after the other, only while nobody is there.

    python tools/tour.py <folder for pictures> [--idle 300] [--only islands-glass,frosted]

The Explorer of this computer gets the piece: only a version that passed all the batteries of the Sandbox, and never with
TranslucentTB on. The first touch on the mouse or the keyboard gives the taskbar back and ends the tour. The choices of the
person are not touched: the program runs with a home of its own.
"""
import os
import subprocess
import sys
import time

from prove import IDLE, ONLY, ROOT, alone, touched

APP, PROOF = (os.path.join(ROOT, "build", n) for n in ("Soleira.exe", "soleira-proof.exe"))
OUT = os.path.abspath(sys.argv[1])
HOME = os.path.join(OUT, "home")
STYLES = "islands-glass islands-frosted floating-glass floating-frosted frosted color transparent islands-glass".split()
ENV = {**os.environ, "SOLEIRA_HOME": HOME, "APPDATA": HOME, "SOLEIRA_LOG": os.path.join(OUT, "diary.txt")}


class Touched(Exception):
    pass


def main():
    os.makedirs(HOME, exist_ok=True)
    if os.path.exists(ENV["SOLEIRA_LOG"]):
        os.remove(ENV["SOLEIRA_LOG"])
    running = subprocess.run(["tasklist"], capture_output=True, text=True, errors="replace").stdout
    for other in ("TranslucentTB", "Soleira.exe"):
        if other in running:
            sys.exit(f"{other} is on, and it is not ours to close")
    while not alone():
        time.sleep(1)
    mark = touched()

    def wait(seconds):
        until = time.time() + seconds
        while time.time() < until:
            if touched() != mark:
                raise Touched
            time.sleep(0.03)

    def shot(name):
        jobs = [subprocess.Popen([PROOF, "shot", os.path.join(OUT, f"{name}-{m}.png"), f"monitor={m}", "tall=200"]) for m in (0, 1)]
        while any(j.poll() is None for j in jobs):
            wait(0.05)

    try:
        shot("0-original")
        subprocess.Popen([APP, "--startup"], env=ENV)
        wait(3)
        for i, style in enumerate(STYLES, 1):
            if ONLY and style not in ONLY:
                continue
            subprocess.run([APP, "--style", style, "--monitor", "all"], env=ENV)
            wait(2.2)
            shot(f"{i}-{style}")
        subprocess.Popen([PROOF, "film", os.path.join(OUT, "film.png"), "frames=14", "every=30", "tall=90"])
        wait(0.4)
        subprocess.run([APP, "--style", "floating-glass", "--monitor", "all"], env=ENV)
        wait(2.5)
        print("the whole tour")
        with open(ENV["SOLEIRA_LOG"], encoding="utf-8") as f:
            slow = [line.strip() for line in f if "slow turn" in line or "a card in" in line]
        print("\n".join(slow) or "never stuck")
    except Touched:
        print("somebody is here: stopped")
    finally:
        subprocess.run([APP, "--quit"], env=ENV)
    time.sleep(1)
    if touched() == mark:
        subprocess.run([PROOF, "shot", os.path.join(OUT, "9-back-0.png"), "monitor=0", "tall=200"])
        subprocess.run([PROOF, "shot", os.path.join(OUT, "9-back-1.png"), "monitor=1", "tall=200"])


if __name__ == "__main__":
    main()
