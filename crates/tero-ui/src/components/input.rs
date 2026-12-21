use super::typography;
use crate::style::text::Class as TextClass;
use crate::style::text_input::Class;
use crate::{Element, Icon, Tone, fonts, tokens};
use iced::widget::{column, container, stack, text_input};
use iced::{Length, Padding, alignment};

/// A password field's eye: shown or not, and the message to flip it.
type Reveal<'a, M> = (bool, Box<dyn Fn(bool) -> M + 'a>);

/// A labelled text input with optional leading icon, help and error text.
pub struct TextField<'a, M> {
    label: Option<&'a str>,
    placeholder: &'a str,
    value: &'a str,
    icon: Option<Icon>,
    secure: bool,
    mono: bool,
    tall: bool,
    /// No frame of its own: the surface around it draws one (the AI
    /// prompt bar).
    bare: bool,
    help: Option<&'a str>,
    error: Option<&'a str>,
    on_input: Option<Box<dyn Fn(String) -> M + 'a>>,
    on_submit: Option<M>,
    /// For focusing the field from code.
    id: Option<&'static str>,
    reveal: Option<Reveal<'a, M>>,
    /// A passing warning about the typing itself (Caps Lock is on).
    note: Option<&'a str>,
}

impl<'a, M: Clone + 'a> TextField<'a, M> {
    pub fn new(placeholder: &'a str, value: &'a str) -> Self {
        Self {
            label: None,
            placeholder,
            value,
            icon: None,
            secure: false,
            mono: false,
            tall: false,
            bare: false,
            help: None,
            error: None,
            on_input: None,
            on_submit: None,
            id: None,
            reveal: None,
            note: None,
        }
    }
    /// Give the field an id, to focus it with
    /// `iced::widget::operation::focus(id)`.
    pub fn id(mut self, id: &'static str) -> Self {
        self.id = Some(id);
        self
    }
    pub fn label(mut self, l: &'a str) -> Self {
        self.label = Some(l);
        self
    }
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    pub fn secure(mut self, s: bool) -> Self {
        self.secure = s;
        self
    }
    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }
    /// Drawn without its own frame, inside a surface that has one.
    pub fn bare(mut self) -> Self {
        self.bare = true;
        self
    }
    /// The roomier field used in side-pane forms.
    pub fn tall(mut self) -> Self {
        self.tall = true;
        self
    }
    pub fn help(mut self, h: &'a str) -> Self {
        self.help = Some(h);
        self
    }
    pub fn error(mut self, e: Option<&'a str>) -> Self {
        self.error = e;
        self
    }
    pub fn on_input(mut self, f: impl Fn(String) -> M + 'a) -> Self {
        self.on_input = Some(Box::new(f));
        self
    }
    /// Editable only with `Some`; `None` shows the field read-only (while
    /// what it holds is being used, say).
    pub fn on_input_maybe(mut self, f: Option<impl Fn(String) -> M + 'a>) -> Self {
        self.on_input = f.map(|f| Box::new(f) as Box<dyn Fn(String) -> M + 'a>);
        self
    }
    /// Enter sends `m` when there is one; nothing otherwise.
    pub fn on_submit_maybe(mut self, m: Option<M>) -> Self {
        self.on_submit = m;
        self
    }

    pub fn on_submit(mut self, m: M) -> Self {
        self.on_submit = Some(m);
        self
    }
    /// A password field with an eye button at its end: the text shows
    /// while `shown`, and the eye sends `on_toggle(!shown)`. Paste works
    /// either way.
    pub fn reveal(mut self, shown: bool, on_toggle: impl Fn(bool) -> M + 'a) -> Self {
        self.secure = true;
        self.reveal = Some((shown, Box::new(on_toggle)));
        self
    }
    /// A warning about the typing, under the field ("Caps Lock is on").
    /// An error, when there is one, is shown instead.
    pub fn note(mut self, n: Option<&'a str>) -> Self {
        self.note = n;
        self
    }
}

fn input_icon(i: Icon) -> text_input::Icon<iced::Font> {
    text_input::Icon {
        font: fonts::ICON,
        code_point: i.codepoint(tokens::icon::SM),
        size: Some(tokens::icon::SM.into()),
        spacing: tokens::space::SM,
        side: text_input::Side::Left,
    }
}

impl<'a, M: Clone + 'a> From<TextField<'a, M>> for Element<'a, M> {
    fn from(f: TextField<'a, M>) -> Self {
        let shown = f.reveal.as_ref().is_some_and(|(s, _)| *s);
        let mut padding = Padding::from(if f.tall {
            tokens::inset::FIELD_TALL
        } else {
            tokens::inset::FIELD
        });
        if f.bare {
            // No box of its own: its words start where the plain text it
            // gives way to does.
            padding = padding.horizontal(0.0);
        }
        if f.reveal.is_some() {
            // Room for the eye at the end, so text never runs under it.
            padding.right += tokens::control::XS;
        }
        let mut input = text_input(f.placeholder, f.value)
            .secure(f.secure && !shown)
            .size(tokens::text::BODY)
            .font(if f.mono { fonts::MONO } else { fonts::UI })
            .padding(padding)
            .class(if f.error.is_some() {
                Class::Invalid
            } else if f.bare {
                Class::Bare
            } else {
                Class::Default
            });
        if let Some(i) = f.icon {
            input = input.icon(input_icon(i));
        }
        if let Some(id) = f.id {
            input = input.id(id);
        }
        if let Some(cb) = f.on_input {
            input = input.on_input(cb);
        }
        if let Some(m) = f.on_submit {
            input = input.on_submit(m);
        }
        let mut col = column![]
            .spacing(tokens::form::LABEL_GAP)
            .width(Length::Fill);
        if let Some(l) = f.label {
            col = col.push(typography::field_label(l));
        }
        let input = super::shortcuts_pass(input);
        let field: Element<'a, M> = match f.reveal {
            None => input,
            Some((shown, toggle)) => {
                let (icon, tip) = if shown {
                    (Icon::Hide, "Hide")
                } else {
                    (Icon::Show, "Show")
                };
                stack![
                    input,
                    container(super::tip(
                        super::Button::icon_only(icon)
                            .size(super::Size::Xs)
                            .on_press(toggle(!shown)),
                        tip,
                        iced::widget::tooltip::Position::Top,
                    ))
                    .padding([0.0, tokens::space::XS])
                    .height(Length::Fill)
                    .width(Length::Fill)
                    .align_x(alignment::Horizontal::Right)
                    .align_y(alignment::Vertical::Center),
                ]
                .into()
            }
        };
        col = col.push(field);
        if let (None, Some(n)) = (f.error, f.note) {
            col = col.push(
                iced::widget::row![
                    Icon::Warning.view(tokens::icon::SM, TextClass::Tone(Tone::Warning)),
                    typography::small(n).class(TextClass::Tone(Tone::Warning)),
                ]
                .spacing(tokens::space::INLINE)
                .align_y(alignment::Vertical::Center),
            );
        }
        if let Some(e) = f.error {
            col = col.push(typography::small(e).class(TextClass::Tone(Tone::Danger)));
        } else if let Some(h) = f.help {
            col = col.push(typography::small(h));
        }
        col.into()
    }
}

/// Search input with a leading icon and a trailing shortcut hint.
pub fn search_field<'a, M: Clone + 'a>(
    placeholder: &'a str,
    value: &'a str,
    on_input: impl Fn(String) -> M + 'a,
    hint: Option<Element<'a, M>>,
) -> Element<'a, M> {
    let input = text_input(placeholder, value)
        .on_input(on_input)
        .icon(input_icon(Icon::Search))
        .size(tokens::text::BODY)
        .padding(Padding::from(tokens::inset::FIELD));
    let input = super::shortcuts_pass(input);
    match hint {
        None => input,
        Some(h) => stack![
            input,
            container(h)
                .padding([0.0, tokens::inset::CHIP[1]])
                .height(Length::Fill)
                .width(Length::Fill)
                .align_x(alignment::Horizontal::Right)
                .align_y(alignment::Vertical::Center),
        ]
        .into(),
    }
}
