//! Terminal colour schemes. Each is the author's published palette; the
//! credit line names the project and its licence (docs/credits/schemes.md).
//! `scripts/import-schemes.py` adds schemes from iTerm2-Color-Schemes.
//!
//! A host or the app settings store a scheme by its [`Scheme::id`]; the
//! id [`MATCH_APP`] follows the app theme instead. It equals
//! `tero_core::appearance::MATCH_APP`, which stores it.
use super::Theme;
use super::palette::{TerminalColors, hex};

/// The id that follows the app theme (Tero Night or Tero Day).
pub const MATCH_APP: &str = "tero";

/// One named terminal palette.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scheme {
    pub id: &'static str,
    pub name: &'static str,
    pub dark: bool,
    /// Who made it and under which licence.
    pub credit: &'static str,
    pub colors: TerminalColors,
}

const fn palette(bg: u32, fg: u32, cursor: u32, selection: u32, ansi: [u32; 16]) -> TerminalColors {
    let mut out = [hex(0); 16];
    let mut i = 0;
    while i < 16 {
        out[i] = hex(ansi[i]);
        i += 1;
    }
    TerminalColors {
        background: hex(bg),
        foreground: hex(fg),
        cursor: hex(cursor),
        selection: hex(selection),
        ansi: out,
    }
}

const fn scheme(
    id: &'static str,
    name: &'static str,
    dark: bool,
    credit: &'static str,
    colors: TerminalColors,
) -> Scheme {
    Scheme {
        id,
        name,
        dark,
        credit,
        colors,
    }
}

const SOLARIZED_ANSI: [u32; 16] = [
    0x073642, 0xDC322F, 0x859900, 0xB58900, 0x268BD2, 0xD33682, 0x2AA198, 0xEEE8D5, //
    0x002B36, 0xCB4B16, 0x586E75, 0x657B83, 0x839496, 0x6C71C4, 0x93A1A1, 0xFDF6E3,
];

/// Every bundled scheme, dark ones first, then light, each by name.
pub const ALL: &[Scheme] = &[
    scheme(
        "tero-night",
        "Tero Night",
        true,
        "Tero",
        TerminalColors::NIGHT,
    ),
    scheme(
        "aura",
        "Aura",
        true,
        "Dalton Menezes, Aura · MIT",
        palette(
            0x15141B,
            0xEDECEE,
            0xA277FF,
            0xA277FF,
            [
                0x110F18, 0xFF6767, 0x61FFCA, 0xFFCA85, 0xA277FF, 0xA277FF, 0x61FFCA,
                0xEDECEE, //
                0x4D4D4D, 0xFFCA85, 0xA277FF, 0xFFCA85, 0xA277FF, 0xA277FF, 0x61FFCA, 0xEDECEE,
            ],
        ),
    ),
    scheme(
        "ayu-dark",
        "Ayu Dark",
        true,
        "ayu-theme · MIT",
        palette(
            0x0B0E14,
            0xBFBDB6,
            0xE6B450,
            0x409FFF,
            [
                0x11151C, 0xEA6C73, 0x7FD962, 0xF9AF4F, 0x53BDFA, 0xCDA1FA, 0x90E1C6,
                0xC7C7C7, //
                0x686868, 0xF07178, 0xAAD94C, 0xFFB454, 0x59C2FF, 0xD2A6FF, 0x95E6CB, 0xFFFFFF,
            ],
        ),
    ),
    scheme(
        "catppuccin-mocha",
        "Catppuccin Mocha",
        true,
        "Catppuccin · MIT",
        palette(
            0x1E1E2E,
            0xCDD6F4,
            0xF5E0DC,
            0x45475A,
            [
                0x45475A, 0xF38BA8, 0xA6E3A1, 0xF9E2AF, 0x89B4FA, 0xF5C2E7, 0x94E2D5,
                0xBAC2DE, //
                0x585B70, 0xF38BA8, 0xA6E3A1, 0xF9E2AF, 0x89B4FA, 0xF5C2E7, 0x94E2D5, 0xA6ADC8,
            ],
        ),
    ),
    scheme(
        "cobalt2",
        "Cobalt2",
        true,
        "Wes Bos, Cobalt2 · MIT",
        palette(
            0x132738,
            0xFFFFFF,
            0xF0CC09,
            0x18354F,
            [
                0x000000, 0xFF0000, 0x38DE21, 0xFFE50A, 0x1460D2, 0xFF005D, 0x00BBBB,
                0xBBBBBB, //
                0x555555, 0xF40E17, 0x3BD01D, 0xEDC809, 0x5555FF, 0xFF55FF, 0x6AE3FA, 0xFFFFFF,
            ],
        ),
    ),
    scheme(
        "cyberpunk",
        "Cyberpunk",
        true,
        "via iTerm2-Color-Schemes · MIT",
        palette(
            0x332A57,
            0xE5E5E5,
            0x21F6BC,
            0xC1DEFF,
            [
                0x000000, 0xFF7092, 0x00FBAC, 0xFFFA6A, 0x00BFFF, 0xDF95FF, 0x86CBFE,
                0xFFFFFF, //
                0x595959, 0xFF8AA4, 0x21F6BC, 0xFFF787, 0x1BCCFD, 0xE6AEFE, 0x99D6FC, 0xFFFFFF,
            ],
        ),
    ),
    scheme(
        "dracula",
        "Dracula",
        true,
        "Dracula Theme · MIT",
        palette(
            0x282A36,
            0xF8F8F2,
            0xF8F8F2,
            0x44475A,
            [
                0x21222C, 0xFF5555, 0x50FA7B, 0xF1FA8C, 0xBD93F9, 0xFF79C6, 0x8BE9FD,
                0xF8F8F2, //
                0x6272A4, 0xFF6E6E, 0x69FF94, 0xFFFFA5, 0xD6ACFF, 0xFF92DF, 0xA4FFFF, 0xFFFFFF,
            ],
        ),
    ),
    scheme(
        "everforest-dark",
        "Everforest Dark",
        true,
        "sainnhe, Everforest · MIT",
        palette(
            0x232A2E,
            0xD3C6AA,
            0xE69875,
            0x543A48,
            [
                0x7A8478, 0xE67E80, 0xA7C080, 0xDBBC7F, 0x7FBBB3, 0xD699B6, 0x83C092,
                0xF2EFDF, //
                0xA6B0A0, 0xF85552, 0x8DA101, 0xDFA000, 0x3A94C5, 0xDF69BA, 0x35A77C, 0xFFFBEF,
            ],
        ),
    ),
    scheme(
        "flexoki-dark",
        "Flexoki Dark",
        true,
        "Steph Ango, Flexoki · MIT",
        palette(
            0x100F0F,
            0xCECDC3,
            0xCECDC3,
            0x403E3C,
            [
                0x100F0F, 0xD14D41, 0x879A39, 0xD0A215, 0x4385BE, 0xCE5D97, 0x3AA99F,
                0x878580, //
                0x575653, 0xAF3029, 0x66800B, 0xAD8301, 0x205EA6, 0xA02F6F, 0x24837B, 0xCECDC3,
            ],
        ),
    ),
    scheme(
        "github-dark",
        "GitHub Dark",
        true,
        "GitHub, Primer · MIT",
        palette(
            0x0D1117,
            0xF0F6FC,
            0x2F81F7,
            0xF0F6FC,
            [
                0x2F3742, 0xFF7B72, 0x3FB950, 0xD29922, 0x58A6FF, 0xBE8FFF, 0x39C5CF,
                0xF0F6FC, //
                0x656C76, 0xFFA198, 0x56D364, 0xE3B341, 0x79C0FF, 0xD2A8FF, 0x56D4DD, 0xFFFFFF,
            ],
        ),
    ),
    scheme(
        "gruvbox-dark",
        "Gruvbox Dark",
        true,
        "Pavel Pertsev, gruvbox · MIT",
        palette(
            0x282828,
            0xEBDBB2,
            0xEBDBB2,
            0x504945,
            [
                0x282828, 0xCC241D, 0x98971A, 0xD79921, 0x458588, 0xB16286, 0x689D6A,
                0xA89984, //
                0x928374, 0xFB4934, 0xB8BB26, 0xFABD2F, 0x83A598, 0xD3869B, 0x8EC07C, 0xEBDBB2,
            ],
        ),
    ),
    scheme(
        "kanagawa-dragon",
        "Kanagawa Dragon",
        true,
        "rebelot, Kanagawa · MIT",
        palette(
            0x181616,
            0xC5C9C5,
            0xC8C093,
            0xC5C9C5,
            [
                0x0D0C0C, 0xC4746E, 0x8A9A7B, 0xC4B28A, 0x8BA4B0, 0xA292A3, 0x8EA4A2,
                0xC8C093, //
                0xA6A69C, 0xE46876, 0x87A987, 0xE6C384, 0x7FB4CA, 0x938AA9, 0x7AA89F, 0xC5C9C5,
            ],
        ),
    ),
    scheme(
        "kanagawa-wave",
        "Kanagawa Wave",
        true,
        "Tommaso Laurenzi, kanagawa.nvim · MIT",
        palette(
            0x1F1F28,
            0xDCD7BA,
            0xC8C093,
            0x2D4F67,
            [
                0x16161D, 0xC34043, 0x76946A, 0xC0A36E, 0x7E9CD8, 0x957FB8, 0x6A9589,
                0xC8C093, //
                0x727169, 0xE82424, 0x98BB6C, 0xE6C384, 0x7FB4CA, 0x938AA9, 0x7AA89F, 0xDCD7BA,
            ],
        ),
    ),
    scheme(
        "material-dark",
        "Material Dark",
        true,
        "via iTerm2-Color-Schemes · MIT",
        palette(
            0x232322,
            0xE5E5E5,
            0x16AFCA,
            0xDFDFDF,
            [
                0x212121, 0xB7141F, 0x457B24, 0xF6981E, 0x134EB2, 0x701AA2, 0x0E717C,
                0xEFEFEF, //
                0x4F4F4F, 0xE83B3F, 0x7ABA3A, 0xFFEA2E, 0x54A4F3, 0xAA4DBC, 0x26BBD1, 0xD9D9D9,
            ],
        ),
    ),
    scheme(
        "monokai",
        "Monokai",
        true,
        "Wimer Hazenberg, Monokai, via iTerm2-Color-Schemes · MIT",
        palette(
            0x272822,
            0xFDFFF1,
            0xC0C1B5,
            0x57584F,
            [
                0x272822, 0xF92672, 0xA6E22E, 0xE6DB74, 0xFD971F, 0xAE81FF, 0x66D9EF,
                0xFDFFF1, //
                0x6E7066, 0xF92672, 0xA6E22E, 0xE6DB74, 0xFD971F, 0xAE81FF, 0x66D9EF, 0xFDFFF1,
            ],
        ),
    ),
    scheme(
        "night-owl",
        "Night Owl",
        true,
        "Sarah Drasner, Night Owl · MIT",
        palette(
            0x011627,
            0xD6DEEB,
            0x7E57C2,
            0x5F7E97,
            [
                0x011627, 0xEF5350, 0x22DA6E, 0xADDB67, 0x82AAFF, 0xC792EA, 0x21C7A8,
                0xFFFFFF, //
                0x575656, 0xEF5350, 0x22DA6E, 0xFFEB95, 0x82AAFF, 0xC792EA, 0x7FDBCA, 0xFFFFFF,
            ],
        ),
    ),
    scheme(
        "nord",
        "Nord",
        true,
        "Arctic Ice Studio, Nord · MIT",
        palette(
            0x2E3440,
            0xD8DEE9,
            0xD8DEE9,
            0x434C5E,
            [
                0x3B4252, 0xBF616A, 0xA3BE8C, 0xEBCB8B, 0x81A1C1, 0xB48EAD, 0x88C0D0,
                0xE5E9F0, //
                0x4C566A, 0xBF616A, 0xA3BE8C, 0xEBCB8B, 0x81A1C1, 0xB48EAD, 0x8FBCBB, 0xECEFF4,
            ],
        ),
    ),
    scheme(
        "one-dark",
        "One Dark",
        true,
        "Atom One Dark · MIT",
        palette(
            0x282C34,
            0xABB2BF,
            0x528BFF,
            0x3E4451,
            [
                0x282C34, 0xE06C75, 0x98C379, 0xE5C07B, 0x61AFEF, 0xC678DD, 0x56B6C2,
                0xABB2BF, //
                0x5C6370, 0xE06C75, 0x98C379, 0xE5C07B, 0x61AFEF, 0xC678DD, 0x56B6C2, 0xFFFFFF,
            ],
        ),
    ),
    scheme(
        "rose-pine",
        "Rosé Pine",
        true,
        "Rosé Pine · MIT",
        palette(
            0x191724,
            0xE0DEF4,
            0xE0DEF4,
            0x403D52,
            [
                0x26233A, 0xEB6F92, 0x31748F, 0xF6C177, 0x9CCFD8, 0xC4A7E7, 0xEBBCBA,
                0xE0DEF4, //
                0x6E6A86, 0xEB6F92, 0x31748F, 0xF6C177, 0x9CCFD8, 0xC4A7E7, 0xEBBCBA, 0xE0DEF4,
            ],
        ),
    ),
    scheme(
        "rose-pine-moon",
        "Rosé Pine Moon",
        true,
        "Rosé Pine · MIT",
        palette(
            0x232136,
            0xE0DEF4,
            0xE0DEF4,
            0x44415A,
            [
                0x393552, 0xEB6F92, 0x3E8FB0, 0xF6C177, 0x9CCFD8, 0xC4A7E7, 0xEA9A97,
                0xE0DEF4, //
                0x6E6A86, 0xEB6F92, 0x3E8FB0, 0xF6C177, 0x9CCFD8, 0xC4A7E7, 0xEA9A97, 0xE0DEF4,
            ],
        ),
    ),
    scheme(
        "solarized-dark",
        "Solarized Dark",
        true,
        "Ethan Schoonover, Solarized · MIT",
        palette(0x002B36, 0x839496, 0x93A1A1, 0x073642, SOLARIZED_ANSI),
    ),
    scheme(
        "tokyo-night",
        "Tokyo Night",
        true,
        "enkia, Tokyo Night · MIT",
        palette(
            0x1A1B26,
            0xC0CAF5,
            0xC0CAF5,
            0x33467C,
            [
                0x15161E, 0xF7768E, 0x9ECE6A, 0xE0AF68, 0x7AA2F7, 0xBB9AF7, 0x7DCFFF,
                0xA9B1D6, //
                0x414868, 0xF7768E, 0x9ECE6A, 0xE0AF68, 0x7AA2F7, 0xBB9AF7, 0x7DCFFF, 0xC0CAF5,
            ],
        ),
    ),
    scheme(
        "ayu-light",
        "Ayu Light",
        false,
        "ayu-theme · MIT",
        palette(
            0xF8F9FA,
            0x5C6166,
            0xFFAA33,
            0x035BD6,
            [
                0x000000, 0xEA6C6D, 0x6CBF43, 0xECA944, 0x3199E1, 0x9E75C7, 0x46BA94,
                0xBABABA, //
                0x686868, 0xF07171, 0x86B300, 0xF2AE49, 0x399EE6, 0xA37ACC, 0x4CBF99, 0xD1D1D1,
            ],
        ),
    ),
    scheme(
        "catppuccin-latte",
        "Catppuccin Latte",
        false,
        "Catppuccin · MIT",
        palette(
            0xEFF1F5,
            0x4C4F69,
            0xDC8A78,
            0xACB0BE,
            [
                0x5C5F77, 0xD20F39, 0x40A02B, 0xDF8E1D, 0x1E66F5, 0xEA76CB, 0x179299,
                0xACB0BE, //
                0x6C6F85, 0xD20F39, 0x40A02B, 0xDF8E1D, 0x1E66F5, 0xEA76CB, 0x179299, 0xBCC0CC,
            ],
        ),
    ),
    scheme(
        "everforest-light",
        "Everforest Light",
        false,
        "sainnhe, Everforest · MIT",
        palette(
            0xEFEBD4,
            0x5C6A72,
            0xF57D26,
            0xEAEDC8,
            [
                0x7A8478, 0xE67E80, 0x9AB373, 0xC1A266, 0x7FBBB3, 0xD699B6, 0x83C092,
                0xB2AF9F, //
                0xA6B0A0, 0xF85552, 0x8DA101, 0xDFA000, 0x3A94C5, 0xDF69BA, 0x35A77C, 0xFFFBEF,
            ],
        ),
    ),
    scheme(
        "flexoki-light",
        "Flexoki Light",
        false,
        "Steph Ango, Flexoki · MIT",
        palette(
            0xFFFCF0,
            0x100F0F,
            0x100F0F,
            0xCECDC3,
            [
                0x100F0F, 0xAF3029, 0x66800B, 0xAD8301, 0x205EA6, 0xA02F6F, 0x24837B,
                0x6F6E69, //
                0xB7B5AC, 0xD14D41, 0x879A39, 0xD0A215, 0x4385BE, 0xCE5D97, 0x3AA99F, 0xCECDC3,
            ],
        ),
    ),
    scheme(
        "github-light",
        "GitHub Light",
        false,
        "GitHub, Primer · MIT",
        palette(
            0xFFFFFF,
            0x1F2328,
            0x0969DA,
            0x1F2328,
            [
                0x1F2328, 0xCF222E, 0x116329, 0x4D2D00, 0x0969DA, 0x8250DF, 0x1B7C83,
                0x59636E, //
                0x393F46, 0xA40E26, 0x1A7F37, 0x633C01, 0x218BFF, 0xA475F9, 0x3192AA, 0x818B98,
            ],
        ),
    ),
    scheme(
        "gruvbox-light",
        "Gruvbox Light",
        false,
        "Pavel Pertsev, gruvbox · MIT",
        palette(
            0xFBF1C7,
            0x3C3836,
            0x3C3836,
            0xD5C4A1,
            [
                0xFBF1C7, 0xCC241D, 0x98971A, 0xD79921, 0x458588, 0xB16286, 0x689D6A,
                0x7C6F64, //
                0x928374, 0x9D0006, 0x79740E, 0xB57614, 0x076678, 0x8F3F71, 0x427B58, 0x3C3836,
            ],
        ),
    ),
    scheme(
        "kanagawa-lotus",
        "Kanagawa Lotus",
        false,
        "rebelot, Kanagawa · MIT",
        palette(
            0xF2ECBC,
            0x545464,
            0x43436C,
            0x545464,
            [
                0x1F1F28, 0xC84053, 0x6F894E, 0x77713F, 0x4D699B, 0xB35B79, 0x597B75,
                0x545464, //
                0x8A8980, 0xD7474B, 0x6E915F, 0x836F4A, 0x6693BF, 0x624C83, 0x5E857A, 0x43436C,
            ],
        ),
    ),
    scheme(
        "light-owl",
        "Light Owl",
        false,
        "Sarah Drasner, Night Owl · MIT",
        palette(
            0xFBFBFB,
            0x403F53,
            0x403F53,
            0xE0E0E0,
            [
                0x403F53, 0xDE3D3B, 0x08916A, 0xE0AF02, 0x288ED7, 0xD6438A, 0x2AA298,
                0xBDBDBD, //
                0x989FB1, 0xDE3D3B, 0x08916A, 0xDAAA01, 0x288ED7, 0xD6438A, 0x2AA298, 0xF0F0F0,
            ],
        ),
    ),
    scheme(
        "nord-light",
        "Nord Light",
        false,
        "Arctic Ice Studio, Nord · MIT",
        palette(
            0xE5E9F0,
            0x414858,
            0x7BB3C3,
            0xD8DEE9,
            [
                0x3B4252, 0xBF616A, 0x96B17F, 0xC5A565, 0x81A1C1, 0xB48EAD, 0x7BB3C3,
                0xA5ABB6, //
                0x4C566A, 0xBF616A, 0x96B17F, 0xC5A565, 0x81A1C1, 0xB48EAD, 0x82AFAE, 0xECEFF4,
            ],
        ),
    ),
    scheme(
        "one-light",
        "One Light",
        false,
        "Atom, One Light · MIT",
        palette(
            0xFAFAFA,
            0x383A42,
            0x526FFF,
            0xD0DFFC,
            [
                0x000000, 0xDE3E35, 0x3F953A, 0xD2B67C, 0x2F5AF3, 0x950095, 0x0184BC,
                0xBBBBBB, //
                0x000000, 0xDE3E35, 0x3F953A, 0xD2B67C, 0x2F5AF3, 0xA00095, 0x0184BC, 0xFFFFFF,
            ],
        ),
    ),
    scheme(
        "rose-pine-dawn",
        "Rosé Pine Dawn",
        false,
        "Rosé Pine · MIT",
        palette(
            0xFAF4ED,
            0x575279,
            0x575279,
            0xDFDAD9,
            [
                0xF2E9E1, 0xB4637A, 0x286983, 0xEA9D34, 0x56949F, 0x907AA9, 0xD7827E,
                0x575279, //
                0x9893A5, 0xB4637A, 0x286983, 0xEA9D34, 0x56949F, 0x907AA9, 0xD7827E, 0x575279,
            ],
        ),
    ),
    scheme(
        "solarized-light",
        "Solarized Light",
        false,
        "Ethan Schoonover, Solarized · MIT",
        palette(0xFDF6E3, 0x657B83, 0x586E75, 0xEEE8D5, SOLARIZED_ANSI),
    ),
    scheme(
        "tokyo-night-day",
        "Tokyo Night Day",
        false,
        "folke, Tokyo Night · Apache-2.0",
        palette(
            0xE1E2E7,
            0x3760BF,
            0x3760BF,
            0x99A7DF,
            [
                0xE9E9ED, 0xF52A65, 0x587539, 0x8C6C3E, 0x2E7DE9, 0x9854F1, 0x007197,
                0x6172B0, //
                0xA1A6C5, 0xFF4774, 0x5C8524, 0xA27629, 0x358AFF, 0xA463FF, 0x007EA8, 0x3760BF,
            ],
        ),
    ),
];

/// The scheme with this id.
pub fn find(id: &str) -> Option<&'static Scheme> {
    ALL.iter().find(|s| s.id == id)
}

/// The colours a terminal draws with: the chosen scheme, or the app
/// theme's own palette for [`MATCH_APP`] and for an id that no longer
/// exists.
pub fn colors(id: &str, app: &Theme) -> TerminalColors {
    find(id).map_or(app.terminal, |s| s.colors)
}

/// Display name for a stored id ("Match app" for [`MATCH_APP`]).
pub fn name(id: &str) -> &'static str {
    find(id).map_or("Match app", |s| s.name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::Color;

    fn luminance(c: Color) -> f32 {
        let ch = |v: f32| {
            if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * ch(c.r) + 0.7152 * ch(c.g) + 0.0722 * ch(c.b)
    }

    fn contrast(a: Color, b: Color) -> f32 {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn ids_are_unique_and_not_match_app() {
        for (i, s) in ALL.iter().enumerate() {
            assert_ne!(s.id, MATCH_APP);
            assert!(ALL[i + 1..].iter().all(|o| o.id != s.id), "{}", s.id);
        }
    }

    #[test]
    fn text_is_readable_on_every_scheme() {
        // 4.0 is the floor Solarized Light sits on by design.
        for s in ALL {
            let c = contrast(s.colors.foreground, s.colors.background);
            assert!(c >= 4.0, "{}: {c:.2}", s.name);
        }
    }

    #[test]
    fn dark_flag_matches_the_background() {
        for s in ALL {
            assert_eq!(luminance(s.colors.background) < 0.2, s.dark, "{}", s.name);
        }
    }

    #[test]
    fn selection_differs_from_background() {
        for s in ALL {
            assert_ne!(s.colors.selection, s.colors.background, "{}", s.name);
        }
    }

    #[test]
    fn match_app_and_unknown_ids_follow_the_app_theme() {
        let night = Theme::night();
        let day = Theme::day();
        assert_eq!(colors(MATCH_APP, &night), night.terminal);
        assert_eq!(colors(MATCH_APP, &day), day.terminal);
        assert_eq!(colors("removed-scheme", &day), day.terminal);
        assert_eq!(colors("nord", &day), find("nord").unwrap().colors);
        assert_eq!(name(MATCH_APP), "Match app");
        assert_eq!(name("dracula"), "Dracula");
    }
}
