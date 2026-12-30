"""Contrast of the text of Windows with what the Soleira puts behind it, in photographs of the bar.

    python tools/contrast.py <folder> dark|light [left,top,right,bottom of the clock and the icons next to it]
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image

folder, theme = Path(sys.argv[1]), sys.argv[2]
box = tuple(map(int, sys.argv[3].split(","))) if len(sys.argv) > 3 else (2462, 90, 2722, 130)
TEXT = 1.0 if theme == "dark" else 0.0103  # white, or the nearly black of the light theme


def light(rgb):
    v = rgb / 255
    return np.where(v <= 0.04045, v / 12.92, ((v + 0.055) / 1.055) ** 2.4) @ [0.2126, 0.7152, 0.0722]


def ratio(a, b):
    return (max(a, b) + 0.05) / (min(a, b) + 0.05)


for file in sorted(folder.glob("look-*.png")):
    l = light(np.asarray(Image.open(file).convert("RGB").crop(box)).astype(float))
    # the text covers less than a fifth of the box, at its own end of the scale
    order = np.sort(l.ravel())
    middle, worst = (order[len(order) // 2], order[int(len(order) * 0.8)]) if theme == "dark" else (order[len(order) // 2], order[int(len(order) * 0.2)])
    m, w = ratio(TEXT, middle), ratio(TEXT, worst)
    print(f"{file.stem[5:]:32} middle {m:5.1f}  worst {w:5.1f}{'  <<<' if w < 4.5 else ''}")
