//! First run in the app: doing what the flow asks (sealing the first
//! safe, reading the ssh folder, adding what was picked, reading Caps
//! Lock) and drawing the step in front. The steps' rules are in
//! `screen::onboarding`.
use super::safes::{Handoff, Opened};
use super::{App, Message};
use crate::keymap::{self, Platform};
use crate::look::LookEdit;
use crate::screen::onboarding::{Action, Flow, Found, FoundKey, Step};
use crate::screen::{onboarding, settings};
use iced::Task;
use iced::widget::{mouse_area, space};
use tero_core::appearance::TerminalLook;
use tero_core::settings::Appearance;
use tero_ui::components::firstrun;
use tero_ui::components::onboarding::{
    BringHosts, CreateSafe, Found as FoundRow, LookAndFeel, Meter, PASSWORD_FIELD, Ready, Welcome,
};
use tero_ui::components::{ThemeSwatch, segmented, stepper, swatch_grid};
use tero_ui::theme::{TerminalStyle, schemes};
use tero_ui::{Element, Icon, tokens};

/// The schemes offered on the Look step: "Match app", then these.
const SCHEMES_SHOWN: usize = 5;
/// The shortcuts the Ready step teaches, in this order, by their names
/// in the keymap.
const TAUGHT: [&str; 4] = ["New tab", "Local terminal", "Split right", "Settings"];

impl App {
    /// No safe yet: first run starts.
    pub(super) fn begin_onboarding(&mut self) -> Task<Message> {
        self.onboarding = Some(Flow::default());
        Task::none()
    }

    pub(super) fn on_onboarding(&mut self, msg: onboarding::Message) -> Task<Message> {
        let Some(flow) = self.onboarding.as_mut() else {
            return Task::none();
        };
        let before = flow.step;
        let action = flow.update(msg);
        let after = flow.step;
        let task = self.onboarding_action(action);
        // The cursor waits in the password field when the safe step opens.
        if before != after && after == Step::Safe {
            return Task::batch([task, iced::widget::operation::focus(PASSWORD_FIELD)]);
        }
        task
    }

    fn onboarding_action(&mut self, action: Action) -> Task<Message> {
        match action {
            Action::None => Task::none(),
            Action::CreateSafe {
                name,
                password,
                remember,
            } => self.make_first_safe(name, password, remember),
            Action::Scan => {
                let found = self.scan_ssh_folder();
                if let Some(flow) = self.onboarding.as_mut() {
                    flow.scanned(found);
                }
                Task::none()
            }
            Action::Import { hosts, keys } => {
                self.import_picked(&hosts, &keys);
                Task::none()
            }
            Action::CheckCapsLock => {
                if let Some(flow) = self.onboarding.as_mut() {
                    flow.caps_lock = crate::platform::caps_lock();
                }
                Task::none()
            }
            Action::Finish => {
                self.onboarding = None;
                self.navigate(super::Screen::Hosts)
            }
        }
    }

    /// The first safe's file came back from being sealed.
    pub(super) fn on_first_safe(&mut self, made: Handoff<Opened>) -> Task<Message> {
        let Some(o) = made.take() else {
            return Task::none();
        };
        let result = self.first_safe_made(o);
        let Some(flow) = self.onboarding.as_mut() else {
            return Task::none();
        };
        match result {
            Ok(()) => {
                let action = flow.created();
                self.onboarding_action(action)
            }
            Err(why) => {
                flow.failed(why);
                iced::widget::operation::focus(PASSWORD_FIELD)
            }
        }
    }

    /// Hosts in the ssh config and key pairs in the ssh folder that the
    /// safe does not hold yet. A demo profile reads its own folder.
    fn scan_ssh_folder(&self) -> Found {
        let Ok(dir) = self.home.ssh_dir() else {
            return Found::default();
        };
        let hosts =
            tero_core::ssh_config::list(&self.safe, &dir.join("config")).unwrap_or_default();
        let keys = tero_core::keys::discover_in(&dir)
            .into_iter()
            .filter(|k| {
                !self
                    .safe
                    .identities
                    .iter()
                    .any(|i| i.private_key_path == k.private_key_path)
            })
            .map(|k| {
                let kind = tero_core::keys::inspect(&k.private_key_path)
                    .map(|i| i.algorithm)
                    .unwrap_or_else(|| "Key".into());
                FoundKey {
                    detail: if k.has_passphrase {
                        format!("{kind} · has a passphrase")
                    } else {
                        kind
                    },
                    name: k.label,
                    path: k.private_key_path,
                }
            })
            .collect();
        Found::new(hosts, keys)
    }

    /// Add the picked hosts (with the keys their config names) and keys.
    fn import_picked(&mut self, hosts: &[String], keys: &[std::path::PathBuf]) {
        let Ok(dir) = self.home.ssh_dir() else {
            return;
        };
        if !hosts.is_empty()
            && let Err(e) =
                tero_core::ssh_config::import_only(&mut self.safe, &dir.join("config"), |a| {
                    hosts.iter().any(|h| h == a)
                })
        {
            self.toast(
                tero_ui::Tone::Danger,
                "Couldn't read ~/.ssh/config",
                format!("{e:#}"),
            );
        }
        for key in tero_core::keys::discover_in(&dir) {
            let picked = keys.contains(&key.private_key_path);
            let held = self
                .safe
                .identities
                .iter()
                .any(|i| i.private_key_path == key.private_key_path);
            if picked && !held {
                self.safe.identities.push(key);
            }
        }
        self.after_keys_changed();
    }

    /// The window during first run: the step in front, alone.
    pub(super) fn onboarding_view<'a>(&'a self, flow: &'a Flow) -> Element<'a, Message> {
        let on = Message::Onboarding;
        // The band is where the window is moved from, as everywhere else.
        let band = mouse_area(space().width(iced::Length::Fill).height(iced::Length::Fill))
            .on_press(Message::DragWindow)
            .on_double_click(Message::ZoomWindow);
        let card: firstrun::Step<'a, Message> = match flow.step {
            Step::Welcome => Welcome {
                on_start: on(onboarding::Message::Start),
            }
            .into(),
            Step::Safe => self.safe_card(flow),
            Step::Hosts => self.hosts_card(flow),
            Step::Look => self.look_card(),
            Step::Ready => Ready {
                shortcuts: TAUGHT
                    .iter()
                    .filter_map(|name| {
                        let b = keymap::BINDINGS.iter().find(|b| b.name == *name)?;
                        let chord = *b.chords(Platform::CURRENT).first()?;
                        Some((keymap::keycaps(Platform::CURRENT, chord), b.name))
                    })
                    .collect(),
                on_open: on(onboarding::Message::Open),
            }
            .into(),
        };
        firstrun::screen(band, card)
    }

    fn safe_card<'a>(&'a self, flow: &'a Flow) -> firstrun::Step<'a, Message> {
        let on = Message::Onboarding;
        let (lit, tone, words) = flow.meter();
        CreateSafe {
            name: &flow.name,
            name_error: flow.name_error(),
            password: &flow.password,
            again: &flow.again,
            shown: flow.shown,
            caps_lock: flow.caps_lock,
            meter: Meter { lit, tone, words },
            mismatch: flow.mismatch(),
            remember: flow.remember,
            understood: flow.understood,
            busy: flow.busy,
            error: flow.error.as_deref(),
            on_name: Box::new(move |s| on(onboarding::Message::Name(s))),
            on_password: Box::new(move |s| on(onboarding::Message::Password(s))),
            on_again: Box::new(move |s| on(onboarding::Message::Again(s))),
            on_show: Box::new(move |b| on(onboarding::Message::Show(b))),
            on_remember: Box::new(move |b| on(onboarding::Message::Remember(b))),
            on_understood: Box::new(move |b| on(onboarding::Message::Understood(b))),
            on_back: on(onboarding::Message::Back),
            on_create: flow.can_create().then_some(on(onboarding::Message::Create)),
        }
        .into()
    }

    fn hosts_card<'a>(&'a self, flow: &'a Flow) -> firstrun::Step<'a, Message> {
        let on = Message::Onboarding;
        // Read as the step opens; until then, nothing found.
        const NOTHING: &Found = &Found {
            hosts: Vec::new(),
            keys: Vec::new(),
        };
        let found = flow.found.as_ref().unwrap_or(NOTHING);
        BringHosts {
            hosts: found
                .hosts
                .iter()
                .map(|(h, picked)| FoundRow {
                    glyph: Icon::Host.into(),
                    title: &h.alias,
                    detail: format!("{}@{}:{}", h.user, h.hostname, h.port),
                    checked: *picked,
                })
                .collect(),
            keys: found
                .keys
                .iter()
                .map(|(k, picked)| FoundRow {
                    glyph: Icon::Key.into(),
                    title: &k.name,
                    detail: k.detail.clone(),
                    checked: *picked,
                })
                .collect(),
            on_host: Box::new(move |i, b| on(onboarding::Message::Host(i, b))),
            on_key: Box::new(move |i, b| on(onboarding::Message::Key(i, b))),
            on_all_hosts: Box::new(move |b| on(onboarding::Message::AllHosts(b))),
            on_all_keys: Box::new(move |b| on(onboarding::Message::AllKeys(b))),
            add_label: found.add_label(),
            on_add: flow.can_add().then_some(on(onboarding::Message::Add)),
            on_skip: on(onboarding::Message::Skip),
        }
        .into()
    }

    fn look_card(&self) -> firstrun::Step<'_, Message> {
        let set = Message::Settings;
        let look = &self.settings.terminal.look;
        let font = crate::look::style(look, &self.theme);
        let sample = |colors| {
            TerminalStyle {
                size: tokens::text::SWATCH_SAMPLE,
                ..TerminalStyle::new(colors)
            }
            .with_fonts(font.font, font.bold)
        };
        let scheme = |id: &str| set(settings::Message::Look(LookEdit::Scheme(id.into())));
        let mut cards: Vec<Element<'_, Message>> = vec![
            ThemeSwatch::new("Match app", sample(self.theme.terminal))
                .selected(look.scheme == schemes::MATCH_APP)
                .on_press(scheme(schemes::MATCH_APP))
                .into(),
        ];
        cards.extend(schemes::ALL.iter().take(SCHEMES_SHOWN).map(|s| {
            ThemeSwatch::new(s.name, sample(s.colors))
                .selected(look.scheme == s.id)
                .on_press(scheme(s.id))
                .into()
        }));
        let sizes = TerminalLook::FONT_SIZES;
        LookAndFeel {
            theme: segmented(
                &[
                    (Appearance::System, "System"),
                    (Appearance::Day, "Light"),
                    (Appearance::Night, "Dark"),
                ],
                self.settings.appearance,
                move |a| set(settings::Message::Appearance(a)),
            ),
            schemes: swatch_grid(cards, 3),
            size: stepper(
                format!("{} pt", look.font_size),
                (look.font_size > *sizes.start())
                    .then(|| set(settings::Message::Look(LookEdit::Size(look.font_size - 1)))),
                (look.font_size < *sizes.end())
                    .then(|| set(settings::Message::Look(LookEdit::Size(look.font_size + 1)))),
            ),
            on_continue: Message::Onboarding(onboarding::Message::Continue),
        }
        .into()
    }
}
