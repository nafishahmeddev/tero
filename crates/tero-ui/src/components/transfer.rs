use super::typography::Type;
use super::{AvatarSize, Button, Size, avatar, typography};
use crate::style::{button::Class, progress_bar, text::Class as TextClass};
use crate::{Element, Icon, Tone, tokens};
use iced::widget::{column, progress_bar as bar, row, space};
use iced::{Length, alignment};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Upload,
    Download,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferState {
    Running,
    Done,
    Failed,
}

/// One upload or download with its progress.
pub struct Transfer<'a, M> {
    pub direction: Direction,
    pub name: &'a str,
    /// Cancels a running transfer or clears a finished one.
    pub on_dismiss: Option<M>,
    /// Secondary line: `3.1 MB of 12 MB · 8 MB/s`, or the error.
    pub detail: String,
    /// 0.0 ..= 1.0
    pub progress: f32,
    pub state: TransferState,
}

impl<'a, M: Clone + 'a> From<Transfer<'a, M>> for Element<'a, M> {
    fn from(t: Transfer<'a, M>) -> Self {
        let tone = match t.state {
            TransferState::Running => Tone::Accent,
            TransferState::Done => Tone::Success,
            TransferState::Failed => Tone::Danger,
        };
        let icon = match (t.state, t.direction) {
            (TransferState::Done, _) => Icon::Check,
            (TransferState::Failed, _) => Icon::Warning,
            (_, Direction::Upload) => Icon::Upload,
            (_, Direction::Download) => Icon::Download,
        };
        let detail_class = match t.state {
            TransferState::Failed => TextClass::Tone(Tone::Danger),
            _ => TextClass::Muted,
        };
        let text_col = column![
            row![
                typography::fit(t.name, Type::LABEL, TextClass::Primary),
                space::horizontal(),
            ],
            typography::fit(t.detail, Type::SMALL, detail_class),
            bar(0.0..=1.0, t.progress.clamp(0.0, 1.0))
                .girth(4)
                .class(progress_bar::Class(tone)),
        ]
        .spacing(tokens::space::XS)
        .width(Length::Fill);
        let mut r = row![avatar(icon, tone, AvatarSize::Sm), text_col]
            .spacing(tokens::space::MD)
            .align_y(alignment::Vertical::Center);
        // The trailing slot is always reserved so bars line up in a list.
        r = r.push(match t.on_dismiss {
            Some(m) => Element::from(
                Button::icon_only(Icon::Close)
                    .size(Size::Sm)
                    .class(Class::Ghost)
                    .on_press(m),
            ),
            None => space().width(tokens::control::SM).into(),
        });
        r.into()
    }
}
