//! The quiet lines between a terminal's own that offer AI: under a
//! command that failed, and once at the first prompt. The conversation
//! itself is in [`super::thread`].
use super::ai::mark;
use super::{Button, Size, kbd, tip, typography};
use crate::style::{button::Class as Btn, text::Class as TextClass};
use crate::{Element, Icon, Tone, tokens};
use iced::widget::text::Wrapping;
use iced::widget::tooltip::Position;
use iced::widget::{container, row};
use iced::{Length, alignment};

/// ⌘Return, or Ctrl+Return where there is no ⌘.
pub(super) const RUN_KEYS: &[&str] = if cfg!(target_os = "macos") {
    &["⌘", "Return"]
} else {
    &["Ctrl", "Return"]
};

/// The one line under a failed command's output. `says`: how it ended,
/// or what its output shows ("Command not found"). `keys`: ⌘Return
/// presses it.
pub fn fix_hint<'a, M: Clone + 'a>(says: &'a str, keys: bool, on_fix: M) -> Element<'a, M> {
    container(
        row![super::status(says, Tone::Danger), fix_button(on_fix)]
            .push(keys.then(|| kbd(RUN_KEYS)))
            .spacing(tokens::space::SM)
            .align_y(alignment::Vertical::Center),
    )
    .padding([tokens::space::SM, tokens::space::LG])
    .into()
}

/// The line at the prompt that says, once, how to ask.
pub fn ask_hint<'a, M: Clone + 'a>(on_ask: M) -> Element<'a, M> {
    container(
        row![
            mark(),
            typography::small("To ask about this session, or for a command, type"),
            kbd(&["#"]),
            Button::new("Ask", Btn::Soft(Tone::Accent))
                .size(Size::Sm)
                .on_press(on_ask),
        ]
        .spacing(tokens::space::SM)
        .align_y(alignment::Vertical::Center),
    )
    .padding([tokens::space::SM, tokens::space::LG])
    .into()
}

/// The line at the first prompt that offers to go on with the last
/// conversation on this host: the question it began with, and when it
/// was.
pub fn go_on_hint<'a, M: Clone + 'a>(
    began: &'a str,
    when: String,
    on_go: M,
    on_not: M,
) -> Element<'a, M> {
    container(
        row![
            mark(),
            typography::small("Last time"),
            container(
                typography::small(began)
                    .class(TextClass::Primary)
                    .wrapping(Wrapping::None),
            )
            .max_width(tokens::prose::QUESTION)
            .clip(true),
            typography::small(when),
            Button::new("Continue", Btn::Soft(Tone::Accent))
                .size(Size::Sm)
                .on_press(on_go),
            tip(
                Button::icon_only(Icon::Close)
                    .size(Size::Sm)
                    .class(Btn::Ghost)
                    .on_press(on_not),
                "Not now",
                Position::Top,
            ),
        ]
        .spacing(tokens::space::SM)
        .align_y(alignment::Vertical::Center),
    )
    .padding([tokens::space::SM, tokens::space::LG])
    .into()
}

fn fix_button<'a, M: Clone + 'a>(on_fix: M) -> Element<'a, M> {
    Button::new("Suggest a fix", Btn::Soft(Tone::Accent))
        .icon(Icon::Sparkle)
        .size(Size::Sm)
        .on_press(on_fix)
        .into()
}

/// What each key does, quiet, for the end of a line. Each can be pressed.
pub(super) fn keys<'a, M: Clone + 'a, const N: usize>(
    all: [(&'a str, &[&'a str], M); N],
) -> Element<'a, M> {
    row(all.into_iter().map(|(does, key, m)| {
        iced::widget::button(
            row![typography::small(does), kbd(key)]
                .spacing(tokens::space::XS)
                .align_y(alignment::Vertical::Center),
        )
        .padding(tokens::inset::CHIP)
        .class(Btn::Ghost)
        .on_press(m)
        .into()
    }))
    .spacing(tokens::space::XXS)
    .align_y(alignment::Vertical::Center)
    .into()
}

/// The prompt while a suggestion waits on it: `line` as the terminal
/// draws it, then the key that takes it.
pub fn prompt_hint<'a, M: Clone + 'a>(
    line: impl Into<Element<'a, M>>,
    key: &'a str,
    on_take: M,
) -> Element<'a, M> {
    row![
        container(line).width(Length::Fill),
        container(keys([("Take it", &[key], on_take)])).padding([0.0, tokens::space::LG]),
    ]
    .align_y(alignment::Vertical::Center)
    .into()
}
