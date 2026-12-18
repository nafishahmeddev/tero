//! The brand colour study: every candidate ramp worn by the same real
//! components, on the Night and Day backgrounds side by side.
use crate::{Message, metrics};
use iced::widget::{column, container, row, space, text, themer};
use iced::{Length, alignment};
use tero_ui::components::library::Item;
use tero_ui::components::{Button, Size, logo, nav_item, switch, typography};
use tero_ui::style::{button::Class as Btn, container::Class as Box_, text::Class as TextClass};
use tero_ui::theme::brand::{Brand, CANDIDATES};
use tero_ui::{Element, Icon, Theme, Tone, fonts, tokens};

pub fn page<'a>() -> Element<'a, Message> {
    column![super::header_for(super::Page::BrandColors)]
        .extend(CANDIDATES.iter().map(candidate))
        .spacing(tokens::space::LG)
        .into()
}

fn candidate<'a>(b: &'a Brand) -> Element<'a, Message> {
    let swatches = row(b.ramp.iter().map(|c| {
        container(space())
            .width(metrics::RAMP_CHIP)
            .height(metrics::RAMP_CHIP)
            .class(Box_::Brand(*c))
            .into()
    }));
    let name = row![
        typography::heading(b.name),
        typography::small(b.note),
        space::horizontal(),
        swatches,
    ]
    .spacing(tokens::space::MD)
    .align_y(alignment::Vertical::Center);
    column![
        name,
        row![wear(b, Theme::night()), wear(b, Theme::day())].spacing(tokens::space::MD)
    ]
    .spacing(tokens::space::SM)
    .into()
}

/// The same set of controls in `base` with `b` as its accent.
fn wear<'a>(b: &Brand, base: Theme) -> Element<'a, Message> {
    let theme = base.with_brand(b);
    let c = theme.colors;
    let cursor = row![
        text("~$ ")
            .font(fonts::MONO)
            .size(tokens::text::SMALL)
            .class(TextClass::Secondary),
        container(
            text("ls -la")
                .font(fonts::MONO)
                .size(tokens::text::SMALL)
                .class(TextClass::Primary)
        )
        .class(Box_::Brand(c.selection)),
        container(space())
            .width(metrics::CURSOR_WIDTH)
            .height(tokens::text::SMALL + tokens::space::XXS)
            .class(Box_::Brand(c.accent.solid)),
    ]
    .align_y(alignment::Vertical::Center);
    let body = row![
        logo(tokens::size::TILE_MD),
        Button::primary("Connect")
            .size(Size::Sm)
            .on_press(Message::Noop),
        container(nav_item(Icon::Host, "Hosts", true, Message::Noop))
            .width(metrics::NAV_DEMO_WIDTH),
        switch(true, |_| Message::Noop),
        Button::ghost("Docs")
            .size(Size::Sm)
            .class(Btn::Link)
            .on_press(Message::Noop),
        container(
            Item::new(Icon::Host, Tone::Accent, "api-prod-01", "deploy@10.0.4.12")
                .selected(true)
                .on_select(Message::Noop)
                .card(),
        )
        .width(metrics::CARD_DEMO_WIDTH),
        container(cursor)
            .padding(tokens::space::SM)
            .class(Box_::Sunken),
    ]
    .spacing(tokens::space::SM)
    .align_y(alignment::Vertical::Center);
    themer(
        Some(theme),
        container(body)
            .padding(tokens::space::MD)
            .width(Length::Fill)
            .class(Box_::App),
    )
    .into()
}
