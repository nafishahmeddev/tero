//! Questions a connection waits on, asked as cards where the connection
//! is drawn, never as a dialog over the whole window:
//! trusting a server's key, and a password or key passphrase.
use super::typography;
use super::{Button, TextField, TileSize, button_row, check, form, form_card, tile};
use crate::style::{container::Class as Box_, text::Class as TextClass};
use crate::{Element, Icon, Tone, tokens};
use iced::widget::{column, container, row, text};
use iced::{Length, alignment};

/// A server's key, shown the first time (or when it changed).
pub struct HostKeyCard<'a, M> {
    /// `host:port`.
    pub address: String,
    pub algorithm: &'a str,
    pub fingerprint: &'a str,
    /// It is not the key the server showed before.
    pub changed: bool,
    pub on_trust: M,
    pub on_cancel: M,
}

pub fn host_key_card<'a, M: Clone + 'a>(c: HostKeyCard<'a, M>) -> Element<'a, M> {
    let (title, note, tone) = if c.changed {
        (
            "This server's key changed",
            "It is not the key it showed before. That happens when a server is rebuilt, and also when someone sits between you and it. Connect only if you expected the change.",
            Tone::Danger,
        )
    } else {
        (
            "New server",
            "First time here. If you can, check this fingerprint with whoever runs the server.",
            Tone::Warning,
        )
    };
    form_card(form([
        head(Icon::HostKey, tone, title, c.address),
        typography::small(note)
            .wrapping(text::Wrapping::Word)
            .into(),
        container(
            column![
                typography::caption(format!("{} FINGERPRINT", c.algorithm.to_uppercase())),
                typography::mono(c.fingerprint)
                    .size(tokens::text::SMALL)
                    .class(TextClass::Primary)
                    .wrapping(text::Wrapping::Glyph),
            ]
            .spacing(tokens::space::XS),
        )
        .padding(tokens::space::MD)
        .width(Length::Fill)
        .class(Box_::Sunken)
        .into(),
        button_row([
            Button::secondary("Cancel").on_press(c.on_cancel).into(),
            if c.changed {
                Button::danger("Connect anyway").on_press(c.on_trust)
            } else {
                Button::primary("Trust and connect")
                    .icon(Icon::Verified)
                    .on_press(c.on_trust)
            }
            .into(),
        ]),
    ]))
}

/// A password or a key's passphrase.
pub struct SecretCard<'a, M> {
    /// "Password" or "Passphrase".
    pub what: &'static str,
    /// Whose: the server, or the key's file.
    pub whose: &'a str,
    pub value: &'a str,
    pub remember: bool,
    pub on_input: fn(String) -> M,
    pub on_remember: fn(bool) -> M,
    pub on_submit: M,
    pub on_cancel: M,
}

pub fn secret_card<'a, M: Clone + 'a>(c: SecretCard<'a, M>) -> Element<'a, M> {
    form_card(form([
        head(
            Icon::Lock,
            Tone::Accent,
            &format!("{} needed", c.what),
            c.whose.to_owned(),
        ),
        TextField::new("", c.value)
            .label(c.what)
            .icon(Icon::Lock)
            .secure(true)
            .on_input(c.on_input)
            .on_submit(c.on_submit.clone())
            .into(),
        check("Save in the system keychain", c.remember, c.on_remember),
        button_row([
            Button::secondary("Cancel").on_press(c.on_cancel).into(),
            Button::primary("Sign in")
                .icon(Icon::Connect)
                .on_press(c.on_submit)
                .into(),
        ]),
    ]))
}

/// A question the server asks while signing in (keyboard-interactive):
/// a one-time code, a PAM prompt. One field per prompt, in order.
pub struct ChallengeCard<'a, M> {
    /// The server's label for the round ("Two-factor"), may be empty.
    pub name: &'a str,
    /// The host being signed in to.
    pub host: &'a str,
    /// What the server says to do, may be empty.
    pub instructions: &'a str,
    /// Each prompt's text and whether its answer may be shown.
    pub prompts: Vec<(&'a str, bool)>,
    pub answers: &'a [String],
    pub on_input: fn(usize, String) -> M,
    pub on_submit: M,
    pub on_cancel: M,
}

pub fn challenge_card<'a, M: Clone + 'a>(c: ChallengeCard<'a, M>) -> Element<'a, M> {
    let title = if c.name.trim().is_empty() {
        "Verification needed"
    } else {
        c.name.trim()
    };
    let mut fields = vec![head(Icon::Verified, Tone::Accent, title, c.host.to_owned())];
    if !c.instructions.trim().is_empty() {
        fields.push(
            typography::small(c.instructions.trim().to_owned())
                .class(TextClass::Secondary)
                .wrapping(iced::widget::text::Wrapping::Word)
                .into(),
        );
    }
    let last = c.prompts.len().saturating_sub(1);
    for (i, (prompt, echo)) in c.prompts.into_iter().enumerate() {
        let value = c.answers.get(i).map_or("", String::as_str);
        let on_input = c.on_input;
        let mut field = TextField::new("", value)
            .label(prompt.trim().trim_end_matches(':'))
            .icon(if echo { Icon::User } else { Icon::Lock })
            .secure(!echo)
            .on_input(move |v| on_input(i, v));
        if i == last {
            field = field.on_submit(c.on_submit.clone());
        }
        fields.push(field.into());
    }
    fields.push(button_row([
        Button::secondary("Cancel").on_press(c.on_cancel).into(),
        Button::primary("Verify")
            .icon(Icon::Connect)
            .on_press(c.on_submit)
            .into(),
    ]));
    form_card(form(fields))
}

fn head<'a, M: 'a>(icon: Icon, tone: Tone, title: &str, detail: String) -> Element<'a, M> {
    row![
        tile(icon, tone, TileSize::Sm),
        column![
            typography::label(title.to_owned()).class(TextClass::Primary),
            typography::small(detail).class(TextClass::Muted),
        ]
        .spacing(tokens::space::HAIRLINE),
    ]
    .spacing(tokens::space::MD)
    .align_y(alignment::Vertical::Center)
    .into()
}
