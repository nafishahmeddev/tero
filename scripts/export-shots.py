# usage: scripts/export-shots.py <night dir> <day dir> <out dir> name=shot ...
# Resizes each shot to 1600 wide as <name>-dark|light.png and makes
# 00-contact-sheet.png of every screen in <out dir>. Needs Pillow.
import sys
from pathlib import Path
from PIL import Image
night, day, out = map(Path, sys.argv[1:4])
out.mkdir(parents=True, exist_ok=True)
made = []
for pair in sys.argv[4:]:
    name, src = pair.split("=")
    for look, d in (("dark", night), ("light", day)):
        p = d / f"{src}.png"
        if not p.exists():
            print("missing", p); continue
        im = Image.open(p).convert("RGB")
        h = round(im.height * 1600 / im.width)
        dst = out / f"{name}-{look}.png"
        im.resize((1600, h), Image.LANCZOS).save(dst, optimize=True)
        made.append(dst)
# Contact sheet: dark left, light right, one row per screen.
rows = sorted({p.name.rsplit("-", 1)[0] for p in out.glob("[0-9][0-9]-*-*.png")})
tw, th = 640, 400
sheet = Image.new("RGB", (tw * 2, th * len(rows)), "white")
for r, n in enumerate(rows):
    for c, look in enumerate(("dark", "light")):
        p = out / f"{n}-{look}.png"
        if p.exists():
            sheet.paste(Image.open(p).resize((tw, th)), (c * tw, r * th))
sheet.save(out / "00-contact-sheet.png", optimize=True)
print(len(made), "screens")
