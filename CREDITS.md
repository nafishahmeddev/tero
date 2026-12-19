# Credits and third-party material

Everything Tero ships that it did not make itself, where it comes from
and under what licence. The licence texts sit beside the files.

## Fonts

| Font | Use | Source | Licence | Text |
|---|---|---|---|---|
| Figtree | interface text (each cut also carries the keyboard symbols ⌘ ⌥ ⇧ ⌃ ⌫ ↩ ⏎ ⎋ ⇥, copied from JetBrains Mono and scaled to Figtree by `scripts/subset-fonts.py`) | Erik Kennedy, github.com/erikdkennedy/figtree | SIL OFL 1.1 | `crates/tero-ui/assets/fonts/Figtree-OFL.txt` |
| JetBrains Mono | terminal (default) | JetBrains, github.com/JetBrains/JetBrainsMono | SIL OFL 1.1 | `crates/tero-ui/assets/fonts/JetBrainsMono-OFL.txt` |
| Fira Mono | terminal (option) | Mozilla, github.com/mozilla/Fira | SIL OFL 1.1 | `crates/tero-ui/assets/fonts/FiraMono-OFL.txt` |
| IBM Plex Mono | terminal (option) | IBM, github.com/IBM/plex | SIL OFL 1.1 | `crates/tero-ui/assets/fonts/IBMPlexMono-OFL.txt` |

The UI and mono fonts are subsets made by `scripts/subset-fonts.py`
(fontTools); the OFL allows subsetting under the original names because
the reserved-name clause does not apply to these families.

## Icons

| Set | Use | Source | Licence | Text |
|---|---|---|---|---|
| Lucide 1.94.0 | every interface icon (`TeroIcons.ttf`, stroked from the SVGs in `crates/tero-ui/assets/icons/lucide/`) | Lucide Icons and Contributors, lucide.dev | ISC | `crates/tero-ui/assets/icons/lucide/LICENSE` |
| Simple Icons | operating-system logos on host tiles (`TeroOs.ttf`) | simpleicons.org | CC0 1.0 | `crates/tero-ui/assets/fonts/SimpleIcons-LICENSE.txt` |

OS logos are trademarks of their owners and are shown only to identify
the system a host runs, as Simple Icons' own guidance allows.

## Terminal colour schemes

Each scheme in `crates/tero-ui/src/theme/schemes.rs` carries a credit
line naming its author or project and licence; `docs/credits/schemes.md`
lists the sources and the iTerm2-Color-Schemes licence for those
imported from that collection. Tero Night and Tero Day are Tero's own.

## Tero's own

The Tero mark and app icon (`assets/brand/`, `packaging/macos/Tero.icns`)
and every colour, size and component in `tero-ui` are Tero's own work.

## Rust crates

Tero is licensed under GPL-3.0-or-later. Its Rust dependencies (listed in
`Cargo.lock`) are under licences compatible with it: MIT, Apache-2.0,
BSD, ISC, Zlib, Unicode-3.0, BSL-1.0, CC0 and MPL-2.0 (`option-ext`).
Where a crate offers a choice that includes GPL-2.0-only or LGPL, Tero
uses it under its MIT or Apache-2.0 option. `cargo metadata` lists each
crate's licence. The HTTP client for AI providers (`hyper`, `hyper-rustls`,
`rustls` and what they bring) is under MIT, Apache-2.0 and ISC. Answers are
read as Markdown by `pulldown-cmark` (MIT) with `unicase` (MIT or Apache-2.0).
