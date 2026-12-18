//! Every form the app shows, in each of its states, on the one form
//! layout (`components::form`): questions while connecting, dialogs, side
//! pane forms and dense settings rows.
use super::demo;
use crate::Message;
use iced::Length;
use iced::widget::{column, container, row};
use tero_ui::components::{
    Button, ChallengeCard, HostKeyCard, SecretCard, SidePane, TextField, button_row,
    challenge_card, check, dialog, field_row, field_rows, form, form_section, host_key_card,
    inline_field, secret_card, segmented, stepper, typography,
};
use tero_ui::style::container::Class as Box_;
use tero_ui::{Element, Icon, tokens};

const CHALLENGE_PROMPTS: [(&str, bool); 2] = [("Username:", true), ("Verification code:", false)];

/// A column of the page: one form per demo, side by side in pairs.
fn pair<'a>(a: Element<'a, Message>, b: Element<'a, Message>) -> Element<'a, Message> {
    row![
        container(a).width(Length::Fill),
        container(b).width(Length::Fill)
    ]
    .spacing(tokens::space::XL)
    .into()
}

pub fn page() -> Element<'static, Message> {
    let empty_secret = secret_card(SecretCard {
        what: "Password",
        whose: "deploy@10.0.4.12",
        value: "",
        remember: false,
        on_input: |_| Message::Noop,
        on_remember: |_| Message::Noop,
        on_submit: Message::Noop,
        on_cancel: Message::Noop,
    });
    let filled_secret = secret_card(SecretCard {
        what: "Passphrase",
        whose: "~/.ssh/id_ed25519",
        value: "correct horse",
        remember: true,
        on_input: |_| Message::Noop,
        on_remember: |_| Message::Noop,
        on_submit: Message::Noop,
        on_cancel: Message::Noop,
    });
    let challenge = challenge_card(ChallengeCard {
        name: "Two-factor",
        host: "bastion",
        instructions: "Enter the code from your authenticator app.",
        prompts: CHALLENGE_PROMPTS.to_vec(),
        answers: &[],
        on_input: |_, _| Message::Noop,
        on_submit: Message::Noop,
        on_cancel: Message::Noop,
    });
    let new_key = host_key_card(HostKeyCard {
        address: "10.0.4.12:22".into(),
        algorithm: "ssh-ed25519",
        fingerprint: "SHA256:7Hq3mXv0p9wGk2sJt1bYc4dN8eRf5uL6aZ0iVxQwE2o",
        changed: false,
        on_trust: Message::Noop,
        on_cancel: Message::Noop,
    });
    let changed_key = host_key_card(HostKeyCard {
        address: "db.internal:22".into(),
        algorithm: "ecdsa-sha2-nistp256",
        fingerprint: "SHA256:Qm9vZ2xlIGl0IHlvdXJzZWxmIGl0J3MgZmluZQ",
        changed: true,
        on_trust: Message::Noop,
        on_cancel: Message::Noop,
    });

    let delete = dialog(
        "Delete host",
        typography::body(
            "Delete api-prod-01? Its tunnels go with it. Keys and other hosts are not touched.",
        ),
        vec![
            Button::secondary("Cancel").on_press(Message::Noop).into(),
            Button::danger("Delete")
                .icon(Icon::Delete)
                .on_press(Message::Noop)
                .into(),
        ],
        Message::Noop,
    );
    let new_folder = dialog(
        "New folder",
        form([
            TextField::new("", "releases")
                .label("Name")
                .icon(Icon::Folder)
                .error(Some("A file with that name is already there"))
                .on_input(|_| Message::Noop)
                .into(),
            typography::small("On deploy@10.0.4.12, in /srv/app").into(),
        ]),
        vec![
            Button::secondary("Cancel").on_press(Message::Noop).into(),
            Button::primary("Create").into(),
        ],
        Message::Noop,
    );

    let new_safe: Element<'static, Message> = SidePane {
        title: "Set password",
        actions: vec![],
        on_close: Message::Noop,
        body: form_section(
            Some("Password"),
            form([
                TextField::new("Password", "correct horse")
                    .icon(Icon::Lock)
                    .secure(true)
                    .tall()
                    .on_input(|_| Message::Noop)
                    .into(),
                TextField::new("Again", "correct hors")
                    .icon(Icon::Lock)
                    .secure(true)
                    .tall()
                    .error(Some("The two don’t match"))
                    .on_input(|_| Message::Noop)
                    .into(),
                typography::small(
                    "With the password, this safe’s file opens on any computer. Tero cannot recover a forgotten password.",
                )
                .into(),
            ]),
        ),
        footer: Some(Button::primary("Save password").fill().into()),
    }
    .into();
    let host: Element<'static, Message> = SidePane {
        title: "New host",
        actions: vec![],
        on_close: Message::Noop,
        body: column![
            form_section(
                Some("General"),
                form([
                    TextField::new("Label", "api-prod-01")
                        .icon(Icon::Tag)
                        .on_input(|_| Message::Noop)
                        .into(),
                    TextField::new("Group", "Production")
                        .icon(Icon::Folder)
                        .on_input(|_| Message::Noop)
                        .into(),
                ]),
            ),
            form_section(
                None,
                form([
                    inline_field("SSH on", "22", "port", |_| Message::Noop),
                    TextField::new("Username", "deploy")
                        .icon(Icon::User)
                        .on_input(|_| Message::Noop)
                        .into(),
                    segmented(&[(0, "Key"), (1, "Agent"), (2, "Password")], 0, |_| {
                        Message::Noop
                    },),
                ]),
            ),
        ]
        .spacing(tokens::form::GROUP_GAP)
        .into(),
        footer: Some(button_row([
            Button::secondary("Save").on_press(Message::Noop).into(),
            Button::primary("Connect").on_press(Message::Noop).into(),
        ])),
    }
    .into();

    let dense = container(field_rows([
        field_row(
            "Text size",
            stepper("13 pt".into(), Some(Message::Noop), Some(Message::Noop)),
        ),
        field_row(
            "Line height",
            stepper("130 %".into(), Some(Message::Noop), None),
        ),
        field_row(
            "Cursor",
            segmented(&[(0, "Block"), (1, "Bar"), (2, "Underline")], 0, |_| {
                Message::Noop
            }),
        ),
        field_row(
            "Remember",
            check("In the keychain", true, |_| Message::Noop),
        ),
    ]))
    .width(tokens::layout::SIDE_PANEL_WIDTH);

    column![
        demo(
            "A PASSWORD, EMPTY AND FILLED",
            pair(empty_secret, filled_secret)
        ),
        demo(
            "A SERVER'S QUESTION, AND A NEW SERVER'S KEY",
            pair(challenge, new_key)
        ),
        demo("A KEY THAT CHANGED", changed_key),
        demo(
            "DIALOGS: A DELETE, AND A NAME THAT IS TAKEN",
            row![delete, new_folder].spacing(tokens::space::XL)
        ),
        demo(
            "SIDE PANE FORMS: A HOST, AND A PASSWORD THAT DOESN'T MATCH",
            container(row![host, new_safe].spacing(tokens::space::XL))
                .height(crate::metrics::FORM_DEMO_HEIGHT)
                .class(Box_::Sunken)
        ),
        demo("DENSE ROWS: STEPPERS, A TRACK, A CHECK", dense),
    ]
    .spacing(tokens::space::XL)
    .into()
}
