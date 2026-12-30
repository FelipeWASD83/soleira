"""Draws the icon of Soleira: a lit doorway and its sill, a bar of glass. Writes assets/soleira.ico and soleira.png."""
import os
from PIL import Image, ImageChops, ImageDraw, ImageFilter

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
S = 1024


def mask(draw):
    m = Image.new("L", (S, S), 0)
    draw(ImageDraw.Draw(m))
    return m


def blend(top, bottom, y0=0, y1=S):
    g = Image.new("RGB", (1, S))
    for y in range(S):
        k = min(max((y - y0) / (y1 - y0), 0), 1)
        g.putpixel((0, y), tuple(round(a + (b - a) * k) for a, b in zip(top, bottom)))
    return g.resize((S, S))


def draw(small):
    img = Image.new("RGBA", (S, S))
    tile = mask(lambda d: d.rounded_rectangle((40, 40, S - 40, S - 40), 228, fill=255))
    img.paste(blend((24, 44, 58), (9, 17, 26)), mask=tile)
    # the doorway, full of the light of a late afternoon
    door = mask(lambda d: (d.rounded_rectangle((322, 190, 702, 900), 190, fill=255), d.rectangle((322, 500, 702, 700), fill=255)))
    door = ImageChops.multiply(door, mask(lambda d: d.rectangle((0, 0, S, 690), fill=255)))
    glow = door.filter(ImageFilter.GaussianBlur(70)).point(lambda v: v * 0.55)
    img.paste(Image.new("RGB", (S, S), (255, 158, 84)), mask=ImageChops.multiply(glow, tile))
    img.paste(blend((255, 214, 150), (255, 133, 77), 190, 690), mask=door)
    # the sill: glass, that takes the light standing over it
    box = (128, 640, S - 128, 830) if not small else (104, 620, S - 104, 850)
    sill = mask(lambda d: d.rounded_rectangle(box, (box[3] - box[1]) // 2, fill=255))
    shade = ImageChops.offset(sill.filter(ImageFilter.GaussianBlur(26)), 0, 26).point(lambda v: v * 0.6)
    img.paste(Image.new("RGB", (S, S), (3, 7, 12)), mask=ImageChops.multiply(shade, tile))
    body = blend((120, 190, 206), (38, 84, 104), box[1], box[3])
    pool = mask(lambda d: d.ellipse((300, box[1] - 60, 724, box[3] + 30), fill=255)).filter(ImageFilter.GaussianBlur(60))
    body.paste(Image.new("RGB", (S, S), (255, 186, 128)), mask=pool)
    img.paste(body, mask=sill)
    w = 14 if not small else 26
    inner = mask(lambda d: d.rounded_rectangle((box[0] + w, box[1] + w, box[2] - w, box[3] - w), (box[3] - box[1]) // 2 - w, fill=255))
    rim = ImageChops.subtract(sill, inner)
    light = blend((255, 255, 255), (150, 210, 222), box[1], box[3])
    img.paste(light, mask=ImageChops.multiply(rim, blend((235, 235, 235), (70, 70, 70), box[1], box[3]).convert("L")))
    return img


big, little = draw(False), draw(True)
os.makedirs(os.path.join(ROOT, "assets"), exist_ok=True)
sizes = [256, 128, 64, 48, 40, 32, 24, 20, 16]
images = [(big if s > 48 else little).resize((s, s), Image.LANCZOS) for s in sizes]
images[0].save(os.path.join(ROOT, "assets", "soleira.ico"), sizes=[(s, s) for s in sizes], append_images=images[1:])
big.resize((512, 512), Image.LANCZOS).save(os.path.join(ROOT, "assets", "soleira.png"))
sheet = Image.new("RGBA", (900, 540), (40, 40, 44, 255))
x = 20
for i in images:
    sheet.alpha_composite(i, (x, 20)); x += i.width + 14
sheet.save(os.path.join(ROOT, "build", "icon-sheet.png"))
