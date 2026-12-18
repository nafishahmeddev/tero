//! The connecting view's states: the route (one hop, through jump hosts),
//! the steps, the questions asked in place, and failure at each step.
use super::demo;
use crate::Message;
use iced::widget::{column, container, row};
use iced::{Length, alignment};
use tero_ui::components::{
    ChallengeCard, Hop, HostKeyCard, SecretCard, StepState, Stop, challenge_card, host_key_card,
    route, secret_card, steps, typography,
};
use tero_ui::style::container::Class as Box_;
use tero_ui::{Element, Icon, OsMark, Tone, tokens};

const STEPS: [&str; 4] = [
    "Reaching api-prod-01",
    "Checking api-prod-01's host key",
    "Signing in as deploy with a key",
    "Opening the shell",
];

fn stops(names: &[(&str, OsMark)], hops: &[Hop]) -> Vec<Stop> {
    let mut v = vec![Stop {
        glyph: Icon::ThisComputer.into(),
        tone: Tone::Accent,
        label: "This computer".into(),
        hop: Hop::Reached,
    }];
    for ((name, os), hop) in names.iter().zip(hops) {
        v.push(Stop {
            glyph: (*os).into(),
            tone: Tone::Neutral,
            label: (*name).into(),
            hop: *hop,
        });
    }
    v
}

/// The steps with `now` the one under way in `state`; earlier ones done.
fn rows(now: usize, state: StepState) -> Vec<(String, StepState, Option<String>)> {
    STEPS
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let (st, took) = match i.cmp(&now) {
                std::cmp::Ordering::Less => (StepState::Done, Some(format!("0.{}4 s", i + 1))),
                std::cmp::Ordering::Equal => (state, None),
                std::cmp::Ordering::Greater => (StepState::Ahead, None),
            };
            ((*l).to_owned(), st, took)
        })
        .collect()
}

/// One connecting view, as a pane shows it.
fn view<'a>(
    title: &'a str,
    way: Vec<Stop>,
    ask: Option<Element<'a, Message>>,
    list: Vec<(String, StepState, Option<String>)>,
) -> Element<'a, Message> {
    let mut col = column![
        route(way),
        column![
            typography::label(title),
            typography::small("deploy@10.0.4.12:22"),
        ]
        .spacing(tokens::space::HAIRLINE),
    ]
    .spacing(tokens::space::XL);
    if let Some(a) = ask {
        col = col.push(a);
    }
    col = col.push(steps(list));
    container(container(col).width(tokens::layout::CONNECT_WIDTH))
        .center_x(Length::Fill)
        .padding(tokens::space::XL)
        .class(Box_::Sunken)
        .width(Length::Fill)
        .into()
}

const ONE: &[(&str, OsMark)] = &[("api-prod-01", OsMark::Ubuntu)];
const JUMPS: &[(&str, OsMark)] = &[
    ("bastion", OsMark::Debian),
    ("edge-02", OsMark::Alpine),
    ("db-primary", OsMark::Ubuntu),
];

pub fn page<'a>() -> Element<'a, Message> {
    let pair = |a: Element<'a, Message>, b: Element<'a, Message>| -> Element<'a, Message> {
        row![a, b]
            .spacing(tokens::space::LG)
            .align_y(alignment::Vertical::Top)
            .into()
    };
    column![
        demo(
            "ONE HOP: REACHING, THEN CONNECTED",
            pair(
                view(
                    "Connecting to api-prod-01",
                    stops(ONE, &[Hop::Now]),
                    None,
                    rows(0, StepState::Now)
                ),
                view(
                    "Connecting to api-prod-01",
                    stops(ONE, &[Hop::Reached]),
                    None,
                    rows(3, StepState::Now)
                ),
            )
        ),
        demo(
            "TWO JUMP HOSTS: THROUGH THE SECOND, THEN FAILED AT THE LAST",
            pair(
                view(
                    "Connecting to db-primary",
                    stops(JUMPS, &[Hop::Reached, Hop::Now, Hop::Ahead]),
                    None,
                    rows(1, StepState::Now)
                ),
                view(
                    "Couldn't connect to db-primary",
                    stops(JUMPS, &[Hop::Reached, Hop::Reached, Hop::Failed]),
                    None,
                    rows(2, StepState::Failed)
                ),
            )
        ),
        demo(
            "QUESTIONS IN PLACE: NEW SERVER, CHANGED KEY",
            pair(
                view(
                    "Connecting to api-prod-01",
                    stops(ONE, &[Hop::Now]),
                    Some(host_key_card(HostKeyCard {
                        address: "10.0.4.12:22".into(),
                        algorithm: "ssh-ed25519",
                        fingerprint: "SHA256:yDQ5HVg0jJvPzA0Ce6FwTbGV8QxYbaEkbgLwcyLKmiY",
                        changed: false,
                        on_trust: Message::Noop,
                        on_cancel: Message::Noop,
                    })),
                    rows(1, StepState::Waiting)
                ),
                view(
                    "Connecting to api-prod-01",
                    stops(ONE, &[Hop::Now]),
                    Some(host_key_card(HostKeyCard {
                        address: "10.0.4.12:22".into(),
                        algorithm: "ssh-ed25519",
                        fingerprint: "SHA256:Qm0f9k2xV7cLr1pTzW8sYb3nHaE5dJ6uGiK4oP1qRsT",
                        changed: true,
                        on_trust: Message::Noop,
                        on_cancel: Message::Noop,
                    })),
                    rows(1, StepState::Waiting)
                ),
            )
        ),
        demo(
            "QUESTIONS IN PLACE: PASSWORD, FAILED AT THE FIRST STEP",
            pair(
                view(
                    "Connecting to api-prod-01",
                    stops(ONE, &[Hop::Now]),
                    Some(secret_card(SecretCard {
                        what: "Password",
                        whose: "deploy@10.0.4.12",
                        value: "",
                        remember: true,
                        on_input: |_| Message::Noop,
                        on_remember: |_| Message::Noop,
                        on_submit: Message::Noop,
                        on_cancel: Message::Noop,
                    })),
                    rows(2, StepState::Waiting)
                ),
                view(
                    "Couldn't connect to api-prod-01",
                    stops(ONE, &[Hop::Failed]),
                    None,
                    rows(0, StepState::Failed)
                ),
            )
        ),
        demo(
            "QUESTIONS IN PLACE: A SECOND FACTOR, A PAM ROUND OF TWO",
            pair(
                view(
                    "Connecting to api-prod-01",
                    stops(ONE, &[Hop::Now]),
                    Some(challenge_card(ChallengeCard {
                        name: "Two-factor",
                        host: "api-prod-01",
                        instructions: "Open your authenticator app.",
                        prompts: vec![("Verification code: ", false)],
                        answers: &[],
                        on_input: |_, _| Message::Noop,
                        on_submit: Message::Noop,
                        on_cancel: Message::Noop,
                    })),
                    rows(2, StepState::Waiting)
                ),
                view(
                    "Connecting to api-prod-01",
                    stops(ONE, &[Hop::Now]),
                    Some(challenge_card(ChallengeCard {
                        name: "",
                        host: "api-prod-01",
                        instructions: "",
                        prompts: vec![("Username:", true), ("Password:", false)],
                        answers: &[],
                        on_input: |_, _| Message::Noop,
                        on_submit: Message::Noop,
                        on_cancel: Message::Noop,
                    })),
                    rows(2, StepState::Waiting)
                ),
            )
        ),
    ]
    .spacing(tokens::space::SECTION_GAP)
    .into()
}
