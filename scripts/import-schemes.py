#!/usr/bin/env python3
"""Add terminal schemes from iTerm2-Color-Schemes (MIT) to
crates/tero-ui/src/theme/schemes.rs.

usage: import-schemes.py <ghostty-dir>
<ghostty-dir> holds files from the collection's `ghostty/` folder, named
as in IMPORT below. Each becomes a `scheme(...)` entry with its credit;
entries already in the file (same id) are replaced, and the list is kept
in order: Tero Night, then dark schemes by name, then light ones.
The collection's licence text lives in docs/credits/schemes.md.
"""
import re
import sys
from pathlib import Path

VIA = "via iTerm2-Color-Schemes · MIT"
# file name → (id, display name, credit)
IMPORT = {
    "Flexoki Dark": ("flexoki-dark", "Flexoki Dark", "Steph Ango, Flexoki · MIT"),
    "Flexoki Light": ("flexoki-light", "Flexoki Light", "Steph Ango, Flexoki · MIT"),
    "Kanagawa Dragon": ("kanagawa-dragon", "Kanagawa Dragon", "rebelot, Kanagawa · MIT"),
    "Kanagawa Lotus": ("kanagawa-lotus", "Kanagawa Lotus", "rebelot, Kanagawa · MIT"),
    "Everforest Dark Med": ("everforest-dark", "Everforest Dark", "sainnhe, Everforest · MIT"),
    "Everforest Light Med": ("everforest-light", "Everforest Light", "sainnhe, Everforest · MIT"),
    "Night Owl": ("night-owl", "Night Owl", "Sarah Drasner, Night Owl · MIT"),
    "Light Owl": ("light-owl", "Light Owl", "Sarah Drasner, Night Owl · MIT"),
    "Aura": ("aura", "Aura", "Dalton Menezes, Aura · MIT"),
    "Rose Pine": ("rose-pine", "Rosé Pine", "Rosé Pine · MIT"),
    "Rose Pine Moon": ("rose-pine-moon", "Rosé Pine Moon", "Rosé Pine · MIT"),
    "Rose Pine Dawn": ("rose-pine-dawn", "Rosé Pine Dawn", "Rosé Pine · MIT"),
    "Cobalt2": ("cobalt2", "Cobalt2", "Wes Bos, Cobalt2 · MIT"),
    "GitHub Dark Default": ("github-dark", "GitHub Dark", "GitHub, Primer · MIT"),
    "GitHub Light Default": ("github-light", "GitHub Light", "GitHub, Primer · MIT"),
    "Ayu": ("ayu-dark", "Ayu Dark", "ayu-theme · MIT"),
    "Ayu Light": ("ayu-light", "Ayu Light", "ayu-theme · MIT"),
    "Cyberpunk": ("cyberpunk", "Cyberpunk", VIA),
    "TokyoNight Day": ("tokyo-night-day", "Tokyo Night Day", "folke, Tokyo Night · Apache-2.0"),
    "Atom One Light": ("one-light", "One Light", "Atom, One Light · MIT"),
    "Material Dark": ("material-dark", "Material Dark", VIA),
    "Monokai Classic": ("monokai", "Monokai", f"Wimer Hazenberg, Monokai, {VIA}"),
    "Nord Light": ("nord-light", "Nord Light", "Arctic Ice Studio, Nord · MIT"),
}
SCHEMES = Path(__file__).resolve().parent.parent / "crates/tero-ui/src/theme/schemes.rs"


def parse(path: Path) -> dict:
    out = {"ansi": [0] * 16}
    for line in path.read_text().splitlines():
        key, _, value = (p.strip() for p in line.partition("="))
        if key == "palette":
            i, _, c = value.partition("=")
            out["ansi"][int(i)] = int(c.strip().lstrip("#"), 16)
        elif key in ("background", "foreground", "cursor-color", "selection-background"):
            out[key] = int(value.lstrip("#"), 16)
    return out


def luminance(rgb: int) -> float:
    def ch(v: int) -> float:
        v /= 255
        return v / 12.92 if v <= 0.03928 else ((v + 0.055) / 1.055) ** 2.4

    return 0.2126 * ch(rgb >> 16) + 0.7152 * ch(rgb >> 8 & 255) + 0.0722 * ch(rgb & 255)


def entry(sid: str, name: str, credit: str, c: dict) -> str:
    dark = "true" if luminance(c["background"]) < 0.18 else "false"
    hx = lambda v: f"0x{v:06X}"  # noqa: E731
    a = c["ansi"]
    return (
        f'    scheme(\n        "{sid}",\n        "{name}",\n        {dark},\n'
        f'        "{credit}",\n        palette(\n'
        f'            {hx(c["background"])},\n            {hx(c["foreground"])},\n'
        f'            {hx(c.get("cursor-color", c["foreground"]))},\n'
        f'            {hx(c.get("selection-background", a[8]))},\n            [\n'
        f'                {", ".join(map(hx, a[:8]))}, //\n'
        f'                {", ".join(map(hx, a[8:]))},\n            ],\n        ),\n    ),\n'
    )


def main() -> None:
    src = Path(sys.argv[1])
    text = SCHEMES.read_text()
    head, _, rest = text.partition("pub const ALL: &[Scheme] = &[\n")
    body, _, tail = rest.partition("\n];\n")
    blocks = re.findall(r"    scheme\(\n.*?\n    \),", body, re.S)
    entries = {re.search(r'"([^"]+)"', b).group(1): b + "\n" for b in blocks}
    for file, (sid, name, credit) in IMPORT.items():
        entries[sid] = entry(sid, name, credit, parse(src / file))

    def key(item):
        sid, block = item
        name = re.findall(r'"([^"]+)"', block)[1]
        dark = ",\n        true," in block
        return (sid != "tero-night", not dark, name.lower())

    ordered = "".join(b for _, b in sorted(entries.items(), key=key)).rstrip("\n")
    SCHEMES.write_text(f"{head}pub const ALL: &[Scheme] = &[\n{ordered}\n];\n{tail}")
    print(f"{len(entries)} schemes")


if __name__ == "__main__":
    main()
