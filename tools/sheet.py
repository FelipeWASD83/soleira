"""Puts photos of the bar one under the other, whole or cut: sheet.py out.png [--crop l,t,r,b] [--zoom 1] a.png b.png ..."""
import sys
from PIL import Image, ImageDraw

args = sys.argv[1:]
out = args.pop(0)
crop = zoom = None
while args[0].startswith("--"):
    k, v = args.pop(0), args.pop(0)
    if k == "--crop":
        crop = tuple(int(x) for x in v.split(","))
    if k == "--zoom":
        zoom = float(v)
pics = []
for a in args:
    i = Image.open(a).convert("RGB")
    if crop:
        i = i.crop(tuple(c if c >= 0 else (i.width if n % 2 == 0 else i.height) + c for n, c in enumerate(crop)))
    if zoom:
        i = i.resize((round(i.width * zoom), round(i.height * zoom)), Image.LANCZOS if zoom < 1 else Image.NEAREST)
    pics.append((a.replace("\\", "/").split("/")[-1], i))
sheet = Image.new("RGB", (max(i.width for _, i in pics), sum(i.height + 20 for _, i in pics)), (90, 90, 90))
y = 0
for name, i in pics:
    ImageDraw.Draw(sheet).text((6, y + 4), name, fill="white")
    sheet.paste(i, (0, y + 20))
    y += i.height + 20
sheet.save(out)
print(sheet.size)
