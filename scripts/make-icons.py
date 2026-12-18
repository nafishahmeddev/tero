#!/usr/bin/env python3
"""Render Tero's app icons from the brand SVGs.

Outputs (committed, so builds need no Python):
* crates/tero-app/assets/icon-256.png  window icon, embedded in the binary
* packaging/linux/icons/hicolor/<n>x<n>/apps/dev.tero.Tero.png
* packaging/windows/tero.ico           16-256 px
* packaging/macos/Tero.icns            16-1024 px (Apple grid with margin)

Requires: pip install cairosvg pillow
"""
from io import BytesIO
from pathlib import Path

import cairosvg
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
MARK = (ROOT / "assets/brand/tero-mark.svg").read_bytes()
APP = (ROOT / "assets/brand/tero-app-icon.svg").read_bytes()


def render(svg: bytes, size: int) -> Image.Image:
    png = cairosvg.svg2png(bytestring=svg, output_width=size, output_height=size)
    return Image.open(BytesIO(png)).convert("RGBA")


def main() -> None:
    window = ROOT / "crates/tero-app/assets/icon-256.png"
    window.parent.mkdir(parents=True, exist_ok=True)
    render(MARK, 256).save(window, optimize=True)

    for n in (16, 24, 32, 48, 64, 128, 256, 512):
        out = ROOT / f"packaging/linux/icons/hicolor/{n}x{n}/apps/dev.tero.Tero.png"
        out.parent.mkdir(parents=True, exist_ok=True)
        render(MARK, n).save(out, optimize=True)
    svg_out = ROOT / "packaging/linux/icons/hicolor/scalable/apps/dev.tero.Tero.svg"
    svg_out.parent.mkdir(parents=True, exist_ok=True)
    svg_out.write_bytes(MARK)

    ico = ROOT / "packaging/windows/tero.ico"
    ico.parent.mkdir(parents=True, exist_ok=True)
    sizes = [16, 24, 32, 48, 64, 128, 256]
    render(MARK, 256).save(ico, sizes=[(n, n) for n in sizes])

    icns = ROOT / "packaging/macos/Tero.icns"
    icns.parent.mkdir(parents=True, exist_ok=True)
    big = render(APP, 1024)
    big.save(icns, sizes=[(n, n) for n in (16, 32, 64, 128, 256, 512, 1024)])
    print("icons written")


if __name__ == "__main__":
    main()
