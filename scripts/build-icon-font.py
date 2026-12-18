#!/usr/bin/env python3
"""Build crates/tero-ui/assets/fonts/TeroIcons.ttf, Tero's one icon font,
from Lucide (ISC), kept as SVG in crates/tero-ui/assets/icons/lucide/.

crates/tero-ui/src/icon.rs names each icon's Lucide drawing
(`Meaning => "lucide-name",`). Lucide draws lines on a 24-unit grid, to be
stroked. A font holds filled outlines, so this script strokes each drawing
itself, once per size Tero shows icons at, with a line weight chosen for
that size; for the n-th icon of the table the font holds six outlines,
at codepoints 0xE000 + 6n + v, one per icon slot size (12, 14, 16, 18,
20 and 28 px; see DESIGNS). Every line is about 1.5 px at the size it is
shown at: never thinner (it would blur), never heavier as an icon grows. `Icon::view` picks the outline for the size it is shown
at. Lines end and meet round, as Lucide's do.

The 24-unit grid fills the font's 1024-unit box (baseline 64 below), the
same box as the OS marks, so marks and icons line up.

To change the table: add the Lucide name in icon.rs, copy its SVG in with
    python3 scripts/build-icon-font.py --from <lucide-static>/icons
(which copies only the drawings the table names and drops the rest), or
just rebuild from the kept SVGs:
    python3 scripts/build-icon-font.py

Requires fontTools and skia-pathops (`pip install fonttools skia-pathops`).
"""
import re
import shutil
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

import pathops
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.svgLib.path import parse_path

ROOT = Path(__file__).resolve().parent.parent
FONTS = ROOT / "crates/tero-ui/assets/fonts"
SOURCE = ROOT / "crates/tero-ui/assets/icons/lucide"
ICON_RS = ROOT / "crates/tero-ui/src/icon.rs"

EM = 1024
ASCENT, DESCENT = 960, -64
FIRST = 0xE000
GRID = 24.0
# (shown at px, line weight in px) for each outline kept, in order: the
# icon slots of tokens::icon (`DRAWN`; the Rust test
# `every_icon_slot_has_an_outline_stroked_for_it` checks the list). Lines
# stay about 1.5 px at every size; the 28 px marks of empty states get a
# little more so they do not look spindly.
DESIGNS = ((12, 1.5), (14, 1.5), (16, 1.5), (18, 1.5), (20, 1.5), (28, 1.75))
# Tero shows what a thing is, never which way it goes: no Lucide drawing
# of an arrow, a chevron that points, or a turning arrow. The menu caret
# (chevron-down) is the one pointer kept. The Rust test
# `no_icon_is_an_arrow` holds the same rule.
ARROWS = re.compile(
    r"arrow|move|corner|chevron|refresh|rotate|undo|redo|repeat|forward|"
    r"reply|external|log-in|log-out|import|upload|download|trending|"
    r"-(up|down|left|right)$|^(panel|sidebar)-.*-(open|close)$"
)
ALLOWED = {"chevron-down", "panel-right"}
NS = "{http://www.w3.org/2000/svg}"


def optical() -> dict[str, float]:
    """icon.rs's OPTICAL table: drawings shown a little smaller."""
    block = ICON_RS.read_text().split("pub const OPTICAL", 1)[1].split("];", 1)[0]
    return {n: float(v) for n, v in re.findall(r'\("([a-z0-9-]+)", ([0-9.]+)\)', block)}


def table() -> list[str]:
    names = re.findall(r'^\s+\w+ => "([a-z0-9-]+)",$', ICON_RS.read_text(), re.M)
    if not names:
        raise SystemExit("no icons found in icon.rs")
    arrows = [n for n in names if ARROWS.search(n) and n not in ALLOWED]
    if arrows:
        raise SystemExit(f"arrow icons are not used in Tero: {arrows}")
    return names


def num(el: ET.Element, key: str, default: float = 0.0) -> float:
    return float(el.get(key, default))


def outline(el: ET.Element, pen) -> None:
    """Draw one SVG shape's centre line into `pen`."""
    tag = el.tag.removeprefix(NS)
    if tag == "path":
        parse_path(el.get("d", ""), pen)
    elif tag == "line":
        pen.moveTo((num(el, "x1"), num(el, "y1")))
        pen.lineTo((num(el, "x2"), num(el, "y2")))
        pen.endPath()
    elif tag in ("polyline", "polygon"):
        pts = [float(v) for v in re.split(r"[\s,]+", el.get("points", "").strip()) if v]
        pairs = list(zip(pts[::2], pts[1::2]))
        pen.moveTo(pairs[0])
        for p in pairs[1:]:
            pen.lineTo(p)
        pen.closePath() if tag == "polygon" else pen.endPath()
    elif tag in ("circle", "ellipse"):
        cx, cy = num(el, "cx"), num(el, "cy")
        rx = num(el, "r") if tag == "circle" else num(el, "rx")
        ry = num(el, "r") if tag == "circle" else num(el, "ry")
        parse_path(
            f"M{cx - rx},{cy}a{rx},{ry} 0 1,0 {2 * rx},0a{rx},{ry} 0 1,0 {-2 * rx},0z", pen
        )
    elif tag == "rect":
        x, y, w, h = num(el, "x"), num(el, "y"), num(el, "width"), num(el, "height")
        r = min(num(el, "rx", num(el, "ry")), w / 2, h / 2)
        if r:
            parse_path(
                f"M{x + r},{y}h{w - 2 * r}a{r},{r} 0 0 1 {r},{r}v{h - 2 * r}"
                f"a{r},{r} 0 0 1 {-r},{r}h{-(w - 2 * r)}a{r},{r} 0 0 1 {-r},{-r}"
                f"v{-(h - 2 * r)}a{r},{r} 0 0 1 {r},{-r}z",
                pen,
            )
        else:
            parse_path(f"M{x},{y}h{w}v{h}h{-w}z", pen)
    else:
        raise SystemExit(f"unexpected SVG element {tag}")


def glyph(svg: Path, weight_px: float, size_px: int, shrink: float = 1.0):
    """The drawing in `svg`, stroked `weight_px` wide at `size_px`, drawn
    `shrink` times its size about the grid's centre (the line weight
    stays)."""
    width = weight_px * GRID / size_px / shrink
    parts = []
    for el in ET.parse(svg).getroot().iter():
        if el.tag.removeprefix(NS) in ("svg", "title", "desc", "g"):
            continue
        line = pathops.Path()
        outline(el, line.getPen())
        line.stroke(width, pathops.LineCap.ROUND_CAP, pathops.LineJoin.ROUND_JOIN, 4)
        # Round ends come out as conics, which fonts do not have.
        line.convertConicsToQuads(0.01)
        parts.append(line)
    scale = EM / GRID * shrink
    inset = EM * (1 - shrink) / 2
    tt = TTGlyphPen(None)
    # SVG runs down from the top; the font runs up from the baseline.
    flip = TransformPen(
        Cu2QuPen(tt, max_err=1.0, reverse_direction=True),
        (scale, 0, 0, -scale, inset, ASCENT - inset),
    )
    pathops.union(parts, flip)
    return tt.glyph()


def copy_in(src: Path, names: list[str]) -> None:
    SOURCE.mkdir(parents=True, exist_ok=True)
    for old in SOURCE.glob("*.svg"):
        old.unlink()
    for name in names:
        shutil.copy(src / f"{name}.svg", SOURCE / f"{name}.svg")
    licence = src.parent / "LICENSE"
    if licence.exists():
        shutil.copy(licence, SOURCE / "LICENSE")


def main() -> None:
    names = table()
    if len(sys.argv) == 3 and sys.argv[1] == "--from":
        copy_in(Path(sys.argv[2]), sorted(set(names)))
    missing = [n for n in names if not (SOURCE / f"{n}.svg").exists()]
    if missing:
        raise SystemExit(f"no Lucide drawing kept for {missing}; run with --from")

    shrink = optical()
    order = [".notdef"]
    glyphs = {".notdef": TTGlyphPen(None).glyph()}
    cmap = {}
    for n, name in enumerate(names):
        for v, (size, weight) in enumerate(DESIGNS):
            # Two meanings may share a drawing: name glyphs by table row.
            g = f"icon{n}.{size}"
            glyphs[g] = glyph(SOURCE / f"{name}.svg", weight, size, shrink.get(name, 1.0))
            order.append(g)
            cmap[FIRST + len(DESIGNS) * n + v] = g

    fb = FontBuilder(EM, isTTF=True)
    fb.setupGlyphOrder(order)
    fb.setupCharacterMap(cmap)
    fb.setupGlyf(glyphs)
    for name in order:
        glyphs[name].recalcBounds(fb.font["glyf"])
    fb.setupHorizontalMetrics({n: (EM, getattr(glyphs[n], "xMin", 0)) for n in order})
    fb.setupHorizontalHeader(ascent=ASCENT, descent=DESCENT)
    fb.setupNameTable(
        {
            "familyName": "Tero Icons",
            "styleName": "Regular",
            "uniqueFontIdentifier": "Tero Icons Regular",
            "fullName": "Tero Icons",
            "psName": "TeroIcons-Regular",
            "licenseDescription": "Drawings from Lucide (lucide.dev), ISC License.",
        }
    )
    fb.setupOS2(
        sTypoAscender=ASCENT,
        sTypoDescender=DESCENT,
        usWinAscent=ASCENT,
        usWinDescent=-DESCENT,
        fsSelection=0x40,  # REGULAR
        xAvgCharWidth=EM,
    )
    fb.setupPost()
    out = FONTS / "TeroIcons.ttf"
    fb.save(str(out))
    print(f"{out.name}: {len(names)} icons, {len(cmap)} outlines, {out.stat().st_size // 1024} KB")


if __name__ == "__main__":
    main()
