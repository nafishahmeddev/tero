use crate::style::{button::Class, text::Class as TextClass};
use crate::{Element, Icon, fonts, tokens};
use iced::widget::{button, row, text};
use iced::{Length, alignment};

/// How many trailing segments stay visible before the path collapses to `…`.
const VISIBLE: usize = 4;

/// A clickable path. `root` is where the path starts (`~` for home, `/`
/// for the file-system root); each crumb is a label and the message that
/// navigates to it. The last entry is the current location and is not
/// clickable.
pub fn breadcrumbs<'a, M: Clone + 'a>(
    root: (impl text::IntoFragment<'a>, M),
    crumbs: Vec<(String, M)>,
) -> Element<'a, M> {
    let crumb = |content: Element<'a, M>, msg: Option<M>| -> Element<'a, M> {
        button(content)
            .padding(tokens::inset::CRUMB)
            .class(Class::Ghost)
            .on_press_maybe(msg)
            .into()
    };
    let sep = || Icon::PathSeparator.view(tokens::icon::XS, TextClass::Muted);

    let at_root = crumbs.is_empty();
    let mut r = row![crumb(
        text(root.0)
            .size(tokens::text::SMALL)
            .font(if at_root {
                fonts::MONO_BOLD_FONT
            } else {
                fonts::MONO
            })
            .class(if at_root {
                TextClass::Primary
            } else {
                TextClass::Secondary
            })
            .into(),
        (!at_root).then_some(root.1)
    )]
    .spacing(tokens::space::XXS)
    .align_y(alignment::Vertical::Center);

    let n = crumbs.len();
    let skip = n.saturating_sub(VISIBLE);
    if skip > 0 {
        r = r
            .push(sep())
            .push(text("…").size(tokens::text::SMALL).class(TextClass::Muted));
    }
    for (i, (label, msg)) in crumbs.into_iter().enumerate().skip(skip) {
        let last = i + 1 == n;
        let t = text(label)
            .size(tokens::text::SMALL)
            .font(if last {
                fonts::UI_SEMIBOLD
            } else {
                fonts::UI_MEDIUM
            })
            .class(if last {
                TextClass::Primary
            } else {
                TextClass::Secondary
            })
            .wrapping(text::Wrapping::None);
        r = r.push(sep()).push(crumb(t.into(), (!last).then_some(msg)));
    }
    iced::widget::container(r)
        .width(Length::Fill)
        .clip(true)
        .into()
}
