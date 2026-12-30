"""Makes the films of the Sandbox small enough to look at: films.py <folder> <first> <last> out.png [frames of each] [l,r]"""
import glob, sys
from PIL import Image
folder, a, b, out = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4]
most = int(sys.argv[5]) if len(sys.argv) > 5 else 14
cut = [int(x) for x in sys.argv[6].split(",")] if len(sys.argv) > 6 else None
rows = []
for i in range(a, b + 1):
    f = Image.open(glob.glob(f"{folder}/film-{i}-*.png")[0]).convert("RGB")
    h = next(y for y in range(1, f.height) if f.getpixel((0, y)) == (255, 0, 255)) + 4
    n = f.height // h
    rows += [f.crop((cut[0] if cut else 0, k * h, cut[1] if cut else f.width, k * h + h)) for k in range(min(n, most))]
    print(i, n, "frames")
sheet = Image.new("RGB", (rows[0].width, sum(r.height for r in rows)))
y = 0
for r in rows:
    sheet.paste(r, (0, y)); y += r.height
if sheet.width > 1900:
    sheet = sheet.resize((1900, sheet.height * 1900 // sheet.width), Image.LANCZOS)
sheet.save(out); print(sheet.size)
