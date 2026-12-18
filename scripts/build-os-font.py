#!/usr/bin/env python3
"""Build crates/tero-ui/assets/fonts/TeroOs.ttf, the operating-system marks,
from the Simple Icons SVGs (CC0) in crates/tero-ui/assets/fonts/source/os/.

Each mark becomes one glyph at the codepoint given in OS_MARKS, drawn in the
same box as a Tero icon (1024 units, baseline at 64 below) so a mark and
an icon line up at any size. Marks are one colour: the app tints them like
any icon.

Requires fontTools (`pip install fonttools`). Run from anywhere:
    python3 scripts/build-os-font.py
Keep OS_MARKS in step with `OsMark` in crates/tero-ui/src/os_mark.rs.
"""
from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.svgLib.path import SVGPath

ROOT = Path(__file__).resolve().parent.parent
FONTS = ROOT / "crates/tero-ui/assets/fonts"
SOURCE = FONTS / "source/os"

# Simple Icons slug -> codepoint (Private Use Area, clear of Tero Icons).
OS_MARKS = {
    "almalinux": 0xF500,
    "alpinelinux": 0xF501,
    "apple": 0xF502,
    "archlinux": 0xF503,
    "centos": 0xF504,
    "debian": 0xF505,
    "fedora": 0xF506,
    "freebsd": 0xF507,
    "gentoo": 0xF508,
    "kalilinux": 0xF509,
    "linux": 0xF50A,
    "linuxmint": 0xF50B,
    "manjaro": 0xF50C,
    "nixos": 0xF50D,
    "opensuse": 0xF50E,
    "raspberrypi": 0xF50F,
    "redhat": 0xF510,
    "rockylinux": 0xF511,
    "ubuntu": 0xF512,
}

EM = 1024
ASCENT, DESCENT = 960, -64
# The 24-unit SVG box maps to 832 units centred where Tero Icons draws. Marks
# are solid and fill their box, so they sit a little larger than Tero Icons'
# 768-unit outlines to read at the same size.
SCALE = 832 / 24
LEFT, TOP = 96, 864


def glyph(svg: Path):
    pen = TTGlyphPen(None)
    # SVG y grows down; font y grows up.
    flip = TransformPen(Cu2QuPen(pen, max_err=1.0, reverse_direction=True), (SCALE, 0, 0, -SCALE, LEFT, TOP))
    SVGPath.fromstring(svg.read_bytes()).draw(flip)
    return pen.glyph()


def main() -> None:
    names = [".notdef"] + [f"os.{slug}" for slug in OS_MARKS]
    glyphs = {".notdef": TTGlyphPen(None).glyph()}
    for slug in OS_MARKS:
        glyphs[f"os.{slug}"] = glyph(SOURCE / f"{slug}.svg")

    fb = FontBuilder(EM, isTTF=True)
    fb.setupGlyphOrder(names)
    fb.setupCharacterMap({cp: f"os.{slug}" for slug, cp in OS_MARKS.items()})
    fb.setupGlyf(glyphs)
    for name in names:
        glyphs[name].recalcBounds(fb.font["glyf"])
    # Left side bearing is each glyph's own left edge.
    fb.setupHorizontalMetrics({n: (EM, getattr(glyphs[n], "xMin", 0)) for n in names})
    fb.setupHorizontalHeader(ascent=ASCENT, descent=DESCENT)
    fb.setupNameTable(
        {
            "familyName": "Tero OS",
            "styleName": "Regular",
            "uniqueFontIdentifier": "Tero OS Regular",
            "fullName": "Tero OS",
            "psName": "TeroOS-Regular",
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
    out = FONTS / "TeroOs.ttf"
    fb.save(str(out))
    print(f"{out.name}: {len(OS_MARKS)} marks, {out.stat().st_size // 1024} KB")


if __name__ == "__main__":
    main()
