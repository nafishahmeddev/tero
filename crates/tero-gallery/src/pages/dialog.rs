//! The large dialog Settings opens in: each kind of section, and the
//! sheet it becomes in a narrow window.
use super::demo;
use crate::Message;
use iced::Size;
use iced::widget::{column, container};
use tero_ui::components::{
    Button, DialogSection, badge, button_row, dialog_layer, keycaps, large_dialog, segmented,
    select, setting_row, settings_group, switch, typography,
};
use tero_ui::style::container::Class as Box_;
use tero_ui::{Element, Icon, Tone, tokens};

const SECTIONS: [(Icon, &str); 7] = [
    (Icon::Settings, "General"),
    (Icon::Terminal, "Terminal"),
    (Icon::Sparkle, "AI"),
    (Icon::Palette, "Appearance"),
    (Icon::Command, "Shortcuts"),
    (Icon::Safe, "Safes"),
    (Icon::Info, "About"),
];

const SCROLLBACK: [&str; 3] = ["5,000 lines", "10,000 lines", "50,000 lines"];

/// The dialog on section `selected`, over a stand-in window `window` big.
fn shown<'a>(
    window: Size,
    selected: usize,
    subtitle: &'a str,
    body: Element<'a, Message>,
) -> Element<'a, Message> {
    let under: Element<'a, Message> =
        container(typography::body("The window, inert under the scrim"))
            .padding(tokens::space::XL)
            .width(iced::Length::Fill)
            .height(iced::Length::Fill)
            .class(Box_::App)
            .into();
    container(over(under, selected, subtitle, body))
        .width(window.width)
        .height(window.height)
        .class(Box_::Sunken)
        .into()
}

/// The Settings dialog on section `selected`, over `under`, filling the
/// space it is given.
pub(crate) fn over<'a>(
    under: Element<'a, Message>,
    selected: usize,
    subtitle: &'a str,
    body: Element<'a, Message>,
) -> Element<'a, Message> {
    let sections = SECTIONS
        .iter()
        .map(|&(icon, label)| DialogSection {
            icon,
            label,
            on_press: Message::Noop,
        })
        .collect();
    dialog_layer(
        under,
        Some(large_dialog(
            "Settings",
            sections,
            selected,
            subtitle,
            body,
            Message::Noop,
        )),
        Message::Noop,
    )
}

fn general<'a>() -> Element<'a, Message> {
    settings_group(
        "Sessions",
        [
            setting_row(
                "Scrollback",
                Some("History kept per session."),
                container(select(SCROLLBACK.to_vec(), Some(SCROLLBACK[1]), |_| {
                    Message::Noop
                }))
                .width(tokens::field::SHORT),
            ),
            setting_row(
                "Copy on select",
                Some("Selected text goes to the clipboard right away."),
                switch(true, |_| Message::Noop),
            ),
        ],
    )
}

fn appearance<'a>() -> Element<'a, Message> {
    settings_group(
        "Interface",
        [setting_row(
            "Theme",
            Some("System follows your Mac's light or dark setting."),
            segmented(&[(0, "System"), (1, "Light"), (2, "Dark")], 0, |_| {
                Message::Noop
            }),
        )],
    )
}

fn shortcuts<'a>() -> Element<'a, Message> {
    settings_group(
        "Keyboard",
        [
            ("New tab", "T"),
            ("Find a host", "K"),
            ("Split right", "D"),
            ("Save tab as workspace", "S"),
            ("Settings", ","),
        ]
        .map(|(what, key)| setting_row(what, None, keycaps(&["⌘", key]))),
    )
}

fn safes<'a>() -> Element<'a, Message> {
    let list = settings_group(
        "Safes",
        [
            setting_row(
                "Personal",
                Some("In Tero's folder on this computer"),
                badge("In use", Tone::Accent),
            ),
            setting_row(
                "Work",
                Some("~/Sync/work.tero"),
                Button::secondary("Open")
                    .size(tero_ui::components::Size::Sm)
                    .on_press(Message::Noop),
            ),
        ],
    );
    let add = button_row([
        Button::secondary("Open from file…")
            .icon(Icon::Files)
            .size(tero_ui::components::Size::Sm)
            .on_press(Message::Noop)
            .into(),
        Button::secondary("New safe…")
            .icon(Icon::Add)
            .size(tero_ui::components::Size::Sm)
            .on_press(Message::Noop)
            .into(),
    ]);
    column![list, add].spacing(tokens::form::GROUP_GAP).into()
}

pub fn page() -> Element<'static, Message> {
    let wide = crate::metrics::DIALOG_DEMO;
    column![
        demo(
            "GENERAL: A SELECT AND A SWITCH",
            shown(
                wide,
                0,
                "How sessions behave, saved on this device",
                general()
            )
        ),
        demo(
            "APPEARANCE: THE THEME",
            shown(wide, 3, "How Tero itself looks", appearance())
        ),
        demo(
            "SHORTCUTS: KEYCAPS",
            shown(
                wide,
                4,
                "In the window, and in a terminal that has the keyboard",
                shortcuts()
            )
        ),
        demo(
            "SAFES: THE ONE IN USE, ANOTHER, AND ADDING ONE",
            shown(
                wide,
                5,
                "Where your hosts, keys and snippets are kept",
                safes()
            )
        ),
        demo(
            "A NARROW WINDOW: A SHEET",
            shown(
                crate::metrics::DIALOG_DEMO_NARROW,
                0,
                "How sessions behave, saved on this device",
                general()
            )
        ),
    ]
    .spacing(tokens::space::XL)
    .into()
}
