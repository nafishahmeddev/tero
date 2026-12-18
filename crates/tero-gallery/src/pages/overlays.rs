//! Which container a task opens in, and the parts the app builds
//! overlays and surfaces from: the modal in its three widths, menus by
//! their control, the list card, the pane frame and the code well.
use super::demo;
use crate::{Message, metrics};
use iced::Length;
use iced::widget::{column, container, row};
use tero_ui::components::{
    Button, ListRow, MenuItem, ModalSize, TextField, code_block, dialog, field_rows, list_card,
    menu, pane_frame, split_button, typography,
};
use tero_ui::{Element, Icon, tokens};

/// A modal drawn in place, at its width, as it would sit over the window.
fn modal_at(
    size: ModalSize,
    title: &'static str,
    field: &'static str,
) -> Element<'static, Message> {
    container(
        dialog(
            title,
            field_rows(vec![
                TextField::new(field, "").on_input(|_| Message::Noop).into(),
            ]),
            vec![
                Button::secondary("Cancel").on_press(Message::Noop).into(),
                Button::primary("Create").on_press(Message::Noop).into(),
            ],
            Message::Noop,
        )
        .size(size),
    )
    .width(size.width())
    .into()
}

pub fn page() -> Element<'static, Message> {
    let rule = column![
        typography::body("Side pane: make or edit one item of the page's own list."),
        typography::body(
            "Centred modal: app-level work (safes, Settings), short flows, confirmations."
        ),
        typography::body("Menu by its control: quick picks that close on the pick."),
    ]
    .spacing(tokens::space::SM);

    let modals = row![
        modal_at(ModalSize::Sm, "New folder", "Name"),
        modal_at(ModalSize::Md, "New safe", "Name"),
    ]
    .spacing(tokens::space::XL);

    let picks = column![
        split_button("New host", Icon::Add, Message::Noop, |_| Message::Noop),
        menu(vec![
            MenuItem::new(Icon::Add, "New host")
                .on_press(Message::Noop)
                .into(),
            MenuItem::new(Icon::Group, "New group…")
                .on_press(Message::Noop)
                .into(),
            MenuItem::new(Icon::Import, "Import ~/.ssh/config")
                .on_press(Message::Noop)
                .into(),
        ]),
    ]
    .spacing(tokens::space::XS);

    let rows = list_card(
        column![
            ListRow::new(Icon::Folder, "deploy").subtitle("12 items"),
            ListRow::new(Icon::File, "notes.txt").subtitle("1 KB"),
        ]
        .spacing(tokens::space::XXS),
    );

    let well = code_block(
        column![
            typography::caption("ED25519 FINGERPRINT"),
            typography::mono_small("SHA256:Zk3hQ0m2L8yJcW1u9rXbVt4sFq6Ea7oN5dPiGk2q9A"),
        ]
        .spacing(tokens::space::SM),
    );

    let frames = row![
        container(pane_frame(
            container(typography::small("A pane on its own: sunk")).center(Length::Fill),
            true
        ))
        .width(Length::Fill)
        .height(metrics::FONT_SAMPLE_HEIGHT),
        container(pane_frame(
            container(typography::small("A split pane: its frame is the split's"))
                .center(Length::Fill),
            false
        ))
        .width(Length::Fill)
        .height(metrics::FONT_SAMPLE_HEIGHT),
    ]
    .spacing(tokens::space::XL);

    column![
        demo("WHICH CONTAINER", rule),
        demo("MODAL: SMALL 380 AND MEDIUM 440 (LARGE 540)", modals),
        demo("A MENU OPENS UNDER ITS CONTROL", picks),
        demo("LIST CARD", rows),
        demo("CODE WELL AND SMALL MONO", well),
        demo("PANE FRAME", frames),
    ]
    .spacing(tokens::space::XL)
    .into()
}
