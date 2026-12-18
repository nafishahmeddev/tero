use super::{Button, typography};
use crate::style::container::Class;
use crate::{Element, Icon, tokens};
use iced::widget::{column, container, row, space};
use iced::{Length, alignment};

/// Show `overlay` centred on top of `base` with a dimmed scrim.
/// Clicking the scrim emits `on_dismiss`.
pub fn modal<'a, M: Clone + 'a>(
    base: impl Into<Element<'a, M>>,
    overlay: impl Into<Element<'a, M>>,
    on_dismiss: M,
) -> Element<'a, M> {
    super::layers(base).modal(overlay, on_dismiss).into()
}

/// How wide a modal is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ModalSize {
    /// A confirmation: a sentence and two buttons.
    Sm,
    /// A short form.
    #[default]
    Md,
    /// A form with a list or a long note.
    Lg,
}

impl ModalSize {
    pub fn width(self) -> f32 {
        match self {
            ModalSize::Sm => tokens::layout::MODAL_SM_WIDTH,
            ModalSize::Md => tokens::layout::MODAL_WIDTH,
            ModalSize::Lg => tokens::layout::MODAL_WIDE_WIDTH,
        }
    }
}

/// The one modal every centred task uses: a title with a close button
/// (Esc does the same, handled by the app), the body (laid out with the
/// shared form parts), and the actions at the bottom right, the main one
/// last. Flat: depth is the scrim, a hairline and a raised surface. Show
/// it with [`super::Layers::modal`], which keeps Tab inside it.
pub struct Modal<'a, M> {
    title: &'a str,
    body: Element<'a, M>,
    actions: Vec<Element<'a, M>>,
    on_close: M,
    size: ModalSize,
}

/// A [`Modal`] of the middle size.
pub fn dialog<'a, M: Clone + 'a>(
    title: &'a str,
    body: impl Into<Element<'a, M>>,
    actions: Vec<Element<'a, M>>,
    on_close: M,
) -> Modal<'a, M> {
    Modal {
        title,
        body: body.into(),
        actions,
        on_close,
        size: ModalSize::Md,
    }
}

impl<'a, M: Clone + 'a> Modal<'a, M> {
    pub fn size(mut self, size: ModalSize) -> Self {
        self.size = size;
        self
    }
}

impl<'a, M: Clone + 'a> From<Modal<'a, M>> for Element<'a, M> {
    fn from(m: Modal<'a, M>) -> Self {
        let header = row![
            typography::heading(m.title),
            space::horizontal(),
            super::tip(
                Button::icon_only(Icon::Close)
                    .size(super::Size::Sm)
                    .on_press(m.on_close),
                "Close  Esc",
                iced::widget::tooltip::Position::Bottom,
            ),
        ]
        .align_y(alignment::Vertical::Center);
        let mut parts = column![header, m.body].spacing(tokens::space::LG);
        if !m.actions.is_empty() {
            parts = parts.push(super::button_row(m.actions));
        }
        container(parts)
            .padding(tokens::space::XL)
            .width(Length::Fixed(m.size.width()))
            .class(Class::Modal)
            .into()
    }
}
