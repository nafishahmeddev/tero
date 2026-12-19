//! Screens. Each owns its local state and messages; the app routes between
//! them and performs side effects (saving, connecting) they ask for.

pub mod ai;
pub mod appearance;
pub mod connecting;
pub mod editor;
pub mod files;
pub mod hosts;
pub mod keychain;
pub mod known_hosts;
pub mod listing;
pub mod logs;
pub mod onboarding;
pub mod safes;
pub mod sessions;
pub mod settings;
pub mod snippets;
pub mod tunnels;

/// What a host's tile shows: its OS mark once a login has seen it, else
/// the one server glyph (never a guess from the name).
pub fn host_glyph(host: &tero_core::Host) -> tero_ui::Glyph {
    match host.os {
        Some(os) => os_mark(os).into(),
        None => tero_ui::Glyph::Plain(tero_ui::Icon::Host),
    }
}

/// The OS as people write it ("Ubuntu", "macOS").
pub fn os_name(os: tero_core::os::Os) -> &'static str {
    os_mark(os).name()
}

fn os_mark(os: tero_core::os::Os) -> tero_ui::OsMark {
    use tero_core::os::Os;
    use tero_ui::OsMark;
    match os {
        Os::AlmaLinux => OsMark::AlmaLinux,
        Os::Alpine => OsMark::Alpine,
        Os::Arch => OsMark::Arch,
        Os::CentOs => OsMark::CentOs,
        Os::Debian => OsMark::Debian,
        Os::Fedora => OsMark::Fedora,
        Os::FreeBsd => OsMark::FreeBsd,
        Os::Gentoo => OsMark::Gentoo,
        Os::Kali => OsMark::Kali,
        Os::Linux => OsMark::Linux,
        Os::MacOs => OsMark::Apple,
        Os::Manjaro => OsMark::Manjaro,
        Os::Mint => OsMark::Mint,
        Os::NixOs => OsMark::NixOs,
        Os::OpenSuse => OsMark::OpenSuse,
        Os::RaspberryPi => OsMark::RaspberryPi,
        Os::RedHat => OsMark::RedHat,
        Os::Rocky => OsMark::Rocky,
        Os::Ubuntu => OsMark::Ubuntu,
    }
}

pub fn host_tone(host: &tero_core::Host) -> tero_ui::Tone {
    use tero_ui::Tone;
    let tags = host
        .tags
        .iter()
        .map(|t| t.to_ascii_lowercase())
        .collect::<Vec<_>>();
    if tags.iter().any(|t| t.starts_with("prod")) {
        return Tone::Danger;
    }
    if tags.iter().any(|t| t.starts_with("stag")) {
        return Tone::Warning;
    }
    let tones = [Tone::Accent, Tone::Info, Tone::Success, Tone::Neutral];
    let sum: usize = host.label.bytes().map(usize::from).sum();
    tones[sum % tones.len()]
}

/// Tone for a free-form tag.
pub fn tag_tone(tag: &str) -> tero_ui::Tone {
    use tero_ui::Tone;
    let t = tag.to_ascii_lowercase();
    if t.starts_with("prod") {
        Tone::Danger
    } else if t.starts_with("stag") {
        Tone::Warning
    } else if t.starts_with("dev") || t.starts_with("test") {
        Tone::Info
    } else {
        Tone::Neutral
    }
}

/// The grid / list switch at the right of a safe page's toolbar.
pub fn view_toggle<'a, M: Clone + 'a>(
    mode: tero_ui::components::library::ViewMode,
    on_select: impl Fn(tero_ui::components::library::ViewMode) -> M + 'a,
) -> tero_ui::Element<'a, M> {
    use tero_ui::components::library::ViewMode;
    tero_ui::components::icon_toggle(
        &[
            (ViewMode::Grid, tero_ui::Icon::Grid, "Grid"),
            (ViewMode::List, tero_ui::Icon::List, "List"),
        ],
        mode,
        on_select,
    )
}
