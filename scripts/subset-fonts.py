#!/usr/bin/env python3
"""Rebuild the bundled UI fonts from the originals in
crates/tero-ui/assets/fonts/source/.

* Figtree (the UI face) is cut from its variable font at the weights in
  UI_WEIGHTS, and keeps Latin, Greek, Cyrillic, punctuation and arrows;
  anything else falls back to system fonts.
* Figtree has no keyboard symbols (⌘ ⌥ ⇧ ⌃ ⌫ ↩ ⏎ ⎋ ⇥), and a fallback face
  draws them at its own size and height. They are copied in from
  JetBrains Mono (OFL 1.1, bundled beside it), scaled from its cap height
  to Figtree's and given Figtree-like side bearings, so keycaps and menus
  show them at the size and baseline of the text around them.
* The icon font is built separately, by scripts/build-icon-font.py.
* JetBrains Mono is not subset: the terminal must render whatever a server
  prints.

Requires fontTools (`pip install fonttools`). Run from anywhere:
    python3 scripts/subset-fonts.py
"""
from pathlib import Path

from fontTools import subset
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

ROOT = Path(__file__).resolve().parent.parent
FONTS = ROOT / "crates/tero-ui/assets/fonts"
SOURCE = FONTS / "source"

# Each UI weight and the Figtree wght it is cut at. macOS thickens small
# text as CoreText rasterises it; iced's rasteriser (swash) does not, so
# Figtree at its nominal weight reads thin beside the system's own text.
# Every weight sits 100 above nominal to make up for it (Regular 400 ->
# 500 ... Bold 700 -> 800), capped by the axis.
UI_WEIGHTS = {"Regular": 500, "Medium": 600, "SemiBold": 700, "Bold": 800}

TEXT_RANGES = [
    (0x0020, 0x007E),  # Basic Latin
    (0x00A0, 0x00FF),  # Latin-1 Supplement
    (0x0100, 0x017F),  # Latin Extended-A
    (0x0370, 0x03FF),  # Greek
    (0x0400, 0x04FF),  # Cyrillic
    (0x2000, 0x206F),  # General Punctuation (… · – — “ ”)
    (0x20A0, 0x20CF),  # Currency
    (0x2190, 0x21FF),  # Arrows (incl. ⇧)
    (0x2212, 0x2212),  # Minus
]

# The keyboard symbols the UI shows, copied into every Figtree cut.
KEY_SYMBOLS = "⌘⌥⇧⌃⌫↩⏎⎋⇥"
# Where each cut takes them from: the JetBrains Mono weight nearest in
# stroke to that cut.
KEY_SOURCE = {
    "Regular": "JetBrainsMono-Regular.ttf",
    "Medium": "JetBrainsMono-Bold.ttf",
    "SemiBold": "JetBrainsMono-Bold.ttf",
    "Bold": "JetBrainsMono-Bold.ttf",
}
# Space each side of a symbol, in font units (Figtree's letters carry
# about this much).
KEY_BEARING = 50


def run(
    src: Path,
    dst: Path,
    unicodes: list[int],
    drop: tuple[str, ...] = (),
    weight: "tuple[str, float] | None" = None,
) -> None:
    options = subset.Options()
    options.layout_features = ["*"]  # keep kerning, tabular figures, etc.
    options.name_IDs = ["*"]
    options.notdef_outline = True
    options.hinting = False
    font = subset.load_font(str(src), options)
    if weight:
        font = cut(font, *weight)
    for tag in drop:
        if tag in font:
            del font[tag]
    s = subset.Subsetter(options)
    s.populate(unicodes=unicodes)
    s.subset(font)
    subset.save_font(font, str(dst), options)
    print(f"{dst.name}: {src.stat().st_size // 1024} KB -> {dst.stat().st_size // 1024} KB")


# The weight class each style is registered under, so text asking for
# Regular, Medium... finds its cut.
WEIGHT_CLASS = {"Regular": 400, "Medium": 500, "SemiBold": 600, "Bold": 700}


def cut(font: TTFont, style: str, wght: float) -> TTFont:
    """A static Figtree `style` at axis value `wght`."""
    font = instancer.instantiateVariableFont(font, {"wght": wght})
    font["OS/2"].usWeightClass = WEIGHT_CLASS[style]
    for rec in font["name"].names:
        if rec.nameID in (1, 16):
            rec.string = "Figtree"
        elif rec.nameID in (2, 17):
            rec.string = style
        elif rec.nameID == 4:
            rec.string = f"Figtree {style}"
        elif rec.nameID == 6:
            rec.string = f"Figtree-{style}"
    return font


def add_key_symbols(dst: Path, src: Path) -> None:
    """Copy KEY_SYMBOLS from `src` into the Figtree cut at `dst`.

    Each symbol is drawn from the baseline to Figtree's cap height, as a
    capital letter is, so a keycap's ⌘ stands as tall as its T. ⌃ is a
    caret, not a full-height mark: it keeps the donor's proportions and
    hangs from the cap height.
    """
    font = TTFont(str(dst))
    donor = TTFont(str(src))
    cap = font["OS/2"].sCapHeight
    donor_scale = cap / donor["OS/2"].sCapHeight
    donor_glyphs = donor.getGlyphSet()
    donor_cmap = donor.getBestCmap()
    donor_glyf = donor["glyf"]
    glyf, hmtx = font["glyf"], font["hmtx"]
    order = font.getGlyphOrder()
    for ch in KEY_SYMBOLS:
        cp = ord(ch)
        name = f"uni{cp:04X}"
        source = donor_glyf[donor_cmap[cp]]
        source.recalcBounds(donor_glyf)
        if ch == "⌃":
            scale = donor_scale
            dy = cap - source.yMax * scale
        else:
            scale = cap / (source.yMax - source.yMin)
            dy = -source.yMin * scale
        dx = KEY_BEARING - source.xMin * scale
        drawn = DecomposingRecordingPen(donor_glyphs)
        donor_glyphs[donor_cmap[cp]].draw(drawn)
        pen = TTGlyphPen(None)
        drawn.replay(TransformPen(pen, (scale, 0, 0, scale, dx, dy)))
        glyph = pen.glyph()
        glyph.recalcBounds(glyf)
        width = glyph.xMax - glyph.xMin + 2 * KEY_BEARING
        if name not in order:
            order.append(name)
        glyf.glyphs[name] = glyph
        hmtx.metrics[name] = (width, glyph.xMin)
        for table in font["cmap"].tables:
            if table.isUnicode():
                table.cmap[cp] = name
    font.setGlyphOrder(order)
    glyf.glyphOrder = order
    font.save(str(dst))


def main() -> None:
    text = [c for lo, hi in TEXT_RANGES for c in range(lo, hi + 1)]
    for style, wght in UI_WEIGHTS.items():
        dst = FONTS / f"Figtree-{style}.ttf"
        run(SOURCE / "Figtree[wght].ttf", dst, text, weight=(style, wght))
        add_key_symbols(dst, FONTS / KEY_SOURCE[style])


if __name__ == "__main__":
    main()
