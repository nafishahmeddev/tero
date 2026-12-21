//! Hosts, keys, snippets, tunnels and settings: the saved library.
use super::prompts::keychain_task;
use super::{App, Message, Prompt, Screen};
use crate::look::LookEdit;
use crate::screen::listing::{self, Listing, Page};
use crate::screen::{editor, hosts, keychain, known_hosts, logs, settings, snippets, tunnels};
use crate::session::SessionId;
use iced::Task;
use std::time::Duration;
use tero_core::keychain::{self as os_keychain, SecretKind};
use tero_core::os::Os;
use tero_ui::Tone;
use uuid::Uuid;

impl App {
    pub(super) fn navigate(&mut self, s: Screen) -> Task<Message> {
        // Going somewhere puts Settings away.
        self.preferences.open = false;
        self.screen = s;
        match s {
            Screen::Keychain => self.keychain.refresh(&self.safe),
            Screen::KnownHosts => self.known_hosts.reload(),
            Screen::Sftp => return self.open_sftp_tab(),
            _ => {}
        }
        Task::none()
    }

    /// A safe page's search, view or sort; its sort and ⋯ menus.
    pub(super) fn on_listing(&mut self, page: Page, msg: listing::Message) -> Task<Message> {
        match listing::update(self.listing_mut(page), msg) {
            listing::Action::None => {}
            listing::Action::SortMenu(at) => self.open_menu(super::MenuFor::Sort(page), at),
            listing::Action::MoreMenu(at) => self.open_menu(super::MenuFor::More(page), at),
        }
        Task::none()
    }

    pub(super) fn listing(&self, page: Page) -> &Listing {
        match page {
            Page::Hosts => &self.hosts.listing,
            Page::Keychain => &self.keychain.listing,
            Page::Snippets => &self.snippets.listing,
            Page::Tunnels => &self.tunnels.listing,
            Page::KnownHosts => &self.known_hosts.listing,
            Page::Logs => &self.logs.listing,
        }
    }

    pub(super) fn listing_mut(&mut self, page: Page) -> &mut Listing {
        match page {
            Page::Hosts => &mut self.hosts.listing,
            Page::Keychain => &mut self.keychain.listing,
            Page::Snippets => &mut self.snippets.listing,
            Page::Tunnels => &mut self.tunnels.listing,
            Page::KnownHosts => &mut self.known_hosts.listing,
            Page::Logs => &mut self.logs.listing,
        }
    }

    pub(super) fn on_hosts(&mut self, msg: hosts::Message) -> Task<Message> {
        if let hosts::Message::List(m) = msg {
            return self.on_listing(Page::Hosts, m);
        }
        match hosts::update(&mut self.hosts, &self.safe, msg) {
            hosts::Action::None => {}
            hosts::Action::Connect(id) => return self.connect(id),
            hosts::Action::Import => self.import_ssh_config(),
            hosts::Action::New => {
                self.hosts.selected = None;
                self.editor = Some(editor::Form::new(&self.safe));
            }
            hosts::Action::Edit(id) => return self.update(Message::EditHost(id)),
            // An open details pane follows the pick; a closed one stays
            // closed, so the page does not reflow under a double-click.
            hosts::Action::Selected(id) => {
                if self.editor.is_some() {
                    return self.update(Message::EditHost(id));
                }
            }
            hosts::Action::QuickConnect(target) => return self.quick_connect(target),
            hosts::Action::Menu(at) => self.open_menu(super::MenuFor::NewHost, at),
            hosts::Action::LocalTerminal => return self.open_local(),
            hosts::Action::TagMenu(at) => self.open_menu(super::MenuFor::Tags, at),
            hosts::Action::HostMenu(id, at) => {
                // A right-click on a picked host keeps the pick.
                if !self.hosts.is_picked(id) {
                    self.hosts.picked.clear();
                }
                self.hosts.selected = Some(id);
                self.open_menu(super::MenuFor::Host(id), at);
            }
            hosts::Action::Picked => {
                self.editor = None;
                self.hosts.group_form = None;
            }
            hosts::Action::Group(ids, group) => self.group_hosts(&ids, group),
            hosts::Action::MakeGroup(ids, name) => self.make_group(&ids, &name),
            hosts::Action::GroupMenu(name, at) => {
                self.hosts.menu_group = Some(name);
                self.open_menu(super::MenuFor::GroupCard, at);
            }
            hosts::Action::RemoveGroup(name) => {
                let n = self.safe.remove_group(&name);
                self.save();
                let what = match n {
                    0 => "It held no hosts".to_owned(),
                    1 => "Its host stays, out of any group".to_owned(),
                    n => format!("Its {n} hosts stay, out of any group"),
                };
                self.toast(Tone::Neutral, format!("Removed {name}"), what);
            }
            hosts::Action::ConnectMany(ids) => {
                return Task::batch(
                    ids.into_iter()
                        .map(|id| self.connect(id))
                        .collect::<Vec<_>>(),
                );
            }
            hosts::Action::RemoveMany(ids) => self.prompts.push_back(Prompt::DeleteHosts(ids)),
            hosts::Action::OpenWorkspace(id) => {
                return self.update(Message::Workspace(super::WorkspaceMessage::Open(id)));
            }
            hosts::Action::WorkspaceMenu(id, at) => {
                self.open_menu(super::MenuFor::Workspace(id), at);
            }
            hosts::Action::MoveMenu(at) => self.open_menu(super::MenuFor::Group, at),
        }
        Task::none()
    }

    /// Show a host's details in the side pane of the hosts screen, going
    /// there first (Edit host from a session that couldn't connect).
    pub(super) fn edit_host(&mut self, id: Uuid) {
        if let Some(h) = self.safe.host(id) {
            self.screen = Screen::Hosts;
            self.editor = Some(editor::Form::edit(h));
            self.hosts.selected = Some(id);
        }
    }

    /// Connect to a typed `user@host[:port]`: kept as a host (named after
    /// its address) so it can be found and reused, then opened.
    pub(super) fn duplicate_host(&mut self, id: Uuid) {
        if let Some(copy) = self.safe.duplicate_host(id) {
            self.save();
            self.hosts.selected = Some(copy);
            self.edit_host(copy);
        }
    }

    pub(super) fn ask_remove_host(&mut self, id: Uuid) {
        let ids = if self.hosts.picked.len() > 1 && self.hosts.picked.contains(&id) {
            self.hosts.picked.clone()
        } else {
            vec![id]
        };
        self.prompts.push_back(Prompt::DeleteHosts(ids));
    }

    /// Make group `name` (kept with no hosts in it) and move `ids` into it.
    pub(super) fn make_group(&mut self, ids: &[Uuid], name: &str) {
        self.hosts.group_form = None;
        let Some(group) = self.safe.add_group(name) else {
            return;
        };
        if ids.is_empty() {
            self.save();
            self.toast(
                Tone::Success,
                format!("Made {group}"),
                "Drag hosts onto it to fill it",
            );
        } else {
            self.group_hosts(ids, Some(group));
        }
    }

    /// Move hosts into `group` (`None`: out of any group), save, and say so.
    pub(super) fn group_hosts(&mut self, ids: &[Uuid], group: Option<String>) {
        self.hosts.group_form = None;
        let changed = self.safe.set_group(ids, group.as_deref());
        if changed == 0 {
            return;
        }
        self.save();
        let what = tero_ui::format::count(changed, "host");
        match group {
            Some(g) => self.toast(Tone::Success, format!("Moved to {g}"), what),
            None => self.toast(Tone::Neutral, "Taken out of the group", what),
        }
    }

    pub(super) fn quick_connect(&mut self, t: hosts::Target) -> Task<Message> {
        let existing = self
            .safe
            .hosts
            .iter()
            .find(|h| h.hostname == t.hostname && h.username == t.username && h.port == t.port);
        let id = match existing {
            Some(h) => h.id,
            None => {
                let mut host = tero_core::Host::new(&t.hostname, &t.hostname, &t.username);
                host.port = t.port;
                // Sign in like a new host would: the first saved key.
                if let Some(key) = self.safe.identities.first() {
                    host.auth = tero_core::Auth::Key { identity: key.id };
                }
                let id = host.id;
                self.safe.hosts.push(host);
                self.save();
                id
            }
        };
        self.hosts.search.clear();
        self.connect(id)
    }

    pub(super) fn on_editor(&mut self, msg: editor::Message) -> Task<Message> {
        let Some(form) = &mut self.editor else {
            return Task::none();
        };
        match editor::update(form, msg) {
            editor::Action::None => {}
            editor::Action::Close => {
                self.editor = None;
                self.hosts.selected = None;
            }
            editor::Action::Changed(host) => {
                if let Some(existing) = self.safe.hosts.iter_mut().find(|h| h.id == host.id) {
                    *existing = *host;
                    self.save();
                    self.restyle_terminals();
                }
            }
            editor::Action::Create { host, connect } => {
                let id = host.id;
                self.safe.hosts.push(*host);
                self.save();
                self.hosts.selected = Some(id);
                if let Some(h) = self.safe.host(id) {
                    self.editor = Some(editor::Form::edit(h));
                }
                if connect {
                    return self.connect(id);
                }
            }
            editor::Action::Connect(id) => return self.connect(id),
            editor::Action::Menu(id, at) => self.open_menu(super::MenuFor::Host(id), at),
        }
        Task::none()
    }

    pub(super) fn on_keychain(&mut self, msg: keychain::Message) -> Task<Message> {
        if let keychain::Message::List(m) = msg {
            return self.on_listing(Page::Keychain, m);
        }
        match keychain::update(&mut self.keychain, &self.safe, msg) {
            keychain::Action::None => {}
            keychain::Action::Menu(id, at) => self.open_menu(super::MenuFor::Key(id), at),
            keychain::Action::Add(i) => {
                let label = i.label.clone();
                self.safe.identities.push(i);
                self.after_keys_changed();
                self.toast(Tone::Success, "Key added", label);
            }
            keychain::Action::AddMany(list) => {
                let n = list.len();
                self.safe.identities.extend(list);
                self.after_keys_changed();
                self.toast(Tone::Success, "Keys imported", format!("{n} from ~/.ssh"));
            }
            keychain::Action::Generate(new) => {
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            tero_core::keys::generate(
                                &new.dir,
                                &new.name,
                                &new.comment,
                                new.passphrase.as_deref(),
                            )
                            .map_err(|e| e.to_string())
                        })
                        .await
                        .unwrap_or_else(|e| Err(e.to_string()))
                    },
                    |made| Message::Keychain(keychain::Message::Made(made)),
                );
            }
            keychain::Action::Nothing(note) => self.toast(Tone::Neutral, "Keychain", note),
            keychain::Action::Remove(id) => {
                if self
                    .safe
                    .hosts
                    .iter()
                    .any(|h| matches!(h.auth, tero_core::Auth::Key { identity } if identity == id))
                {
                    self.toast(
                        Tone::Warning,
                        "Key is in use",
                        "Switch those hosts to another key first.",
                    );
                } else {
                    self.safe.identities.retain(|i| i.id != id);
                    self.after_keys_changed();
                    self.secrets.passphrases.remove(&id);
                    return keychain_task(move || os_keychain::forget(SecretKind::Passphrase(id)));
                }
            }
        }
        Task::none()
    }

    pub(super) fn on_snippets(&mut self, msg: snippets::Message) -> Task<Message> {
        if let snippets::Message::List(m) = msg {
            return self.on_listing(Page::Snippets, m);
        }
        match snippets::update(&mut self.snippets, &self.safe, msg) {
            snippets::Action::None => {}
            snippets::Action::Menu(id, at) => self.open_menu(super::MenuFor::Snippet(id), at),
            snippets::Action::Save(s) => {
                match self.safe.snippets.iter_mut().find(|x| x.id == s.id) {
                    Some(x) => *x = s,
                    None => self.safe.snippets.push(s),
                }
                self.save();
            }
            snippets::Action::Delete(id) => {
                self.safe.snippets.retain(|s| s.id != id);
                self.save();
            }
            snippets::Action::Run(id) => return self.update(Message::RunSnippet(id)),
        }
        Task::none()
    }

    pub(super) fn on_known_hosts(&mut self, msg: known_hosts::Message) -> Task<Message> {
        if let known_hosts::Message::List(m) = msg {
            return self.on_listing(Page::KnownHosts, m);
        }
        match known_hosts::update(&mut self.known_hosts, msg) {
            known_hosts::Action::None => Task::none(),
            known_hosts::Action::Notify(tone, title, body) => {
                self.toast(tone, title, body);
                Task::none()
            }
            known_hosts::Action::Copy(text) => {
                self.copy(text, "The fingerprint is on the clipboard.")
            }
        }
    }

    pub(super) fn on_settings(&mut self, msg: settings::Message) -> Task<Message> {
        // The dialog comes up alone: no menu or drag left over it.
        if matches!(msg, settings::Message::Open) {
            self.menu = None;
            self.drag = None;
        }
        let looks = matches!(
            msg,
            settings::Message::Open
                | settings::Message::Section(_)
                | settings::Message::Assist(_)
                | settings::Message::Provider(_)
                | settings::Message::Address(_)
                | settings::Message::ModelName(_)
                | settings::Message::Reset
        );
        match settings::update(&mut self.preferences, &self.settings, msg) {
            settings::Action::None => {}
            settings::Action::CheckForUpdates => {
                return self.on_update(super::UpdateMessage::Now);
            }
            settings::Action::SeeWhatsNew => {
                return self.on_update(super::UpdateMessage::SeeWhatsNew);
            }
            settings::Action::NotificationSettings => {
                crate::platform::notify::open_settings();
            }
            settings::Action::Changed(next) => {
                let forget = self.settings.ai.remember && !next.ai.remember;
                self.apply_settings(*next);
                if forget {
                    // What was kept goes at once, not with the next save.
                    self.save();
                }
            }
            settings::Action::Ai(a) => return self.on_ai_setting(a),
            settings::Action::Safe(m) => return self.on_safe(m),
        }
        // General says whether the system has notifications off for Tero.
        if looks && self.preferences.open && self.preferences.section == settings::Section::General
        {
            return self.check_notifications();
        }
        // The AI section says whether the model is ready.
        if looks && self.preferences.open && self.preferences.section == settings::Section::Ai {
            return self.on_ai(super::AiMessage::Check);
        }
        Task::none()
    }

    /// Whether the Settings dialog is up (the window under it is inert).
    pub(super) fn settings_open(&self) -> bool {
        self.preferences.open
    }

    pub(super) fn on_tunnels(&mut self, msg: tunnels::Message) {
        if let tunnels::Message::List(m) = msg {
            let _ = self.on_listing(Page::Tunnels, m);
            return;
        }
        match tunnels::update(&mut self.tunnels, &self.safe, msg) {
            tunnels::Action::None => {}
            tunnels::Action::Menu(h, i, at) => self.open_menu(super::MenuFor::Forward(h, i), at),
            tunnels::Action::Add(host, t) => {
                if let Some(h) = self.safe.hosts.iter_mut().find(|h| h.id == host) {
                    h.tunnels.push(t);
                    let label = h.label.clone();
                    self.save();
                    self.toast(
                        Tone::Success,
                        "Tunnel added",
                        format!("Starts next time {label} connects"),
                    );
                }
            }
            tunnels::Action::Delete(host, i) => {
                if let Some(h) = self.safe.hosts.iter_mut().find(|h| h.id == host)
                    && i < h.tunnels.len()
                {
                    h.tunnels.remove(i);
                    self.save();
                }
            }
        }
    }

    pub(super) fn system_theme(&mut self, mode: iced::theme::Mode) {
        let dark = mode != iced::theme::Mode::Light;
        // Screenshot runs start in Night whatever the Mac is set to, so
        // their file names mean the same theme every time.
        if dark == self.system_dark || self.shooter.is_some() {
            return;
        }
        self.system_dark = dark;
        self.theme = super::theme_for(self.settings.appearance, dark);
        self.restyle_terminals();
    }

    pub(super) fn fonts_loaded(&mut self, fonts: Vec<String>) {
        self.installed_fonts = fonts;
    }

    /// A host's own terminal look changed from the session side panel.
    /// Keep what a login saw the host run, so its tile shows the OS mark.
    pub(super) fn remember_os(&mut self, session: SessionId, os: Option<Os>) {
        let Some(os) = os else { return };
        let Some(host_id) = self
            .sessions
            .iter()
            .find(|s| s.id == session)
            .and_then(|s| s.host)
        else {
            return;
        };
        if let Some(host) = self.safe.hosts.iter_mut().find(|h| h.id == host_id)
            && host.os != Some(os)
        {
            host.os = Some(os);
            self.save();
        }
    }

    pub(super) fn edit_host_look(&mut self, host: Uuid, edit: LookEdit) {
        let Some(h) = self.safe.hosts.iter_mut().find(|h| h.id == host) else {
            return;
        };
        edit.apply_to(&mut h.appearance);
        self.save();
        self.restyle_terminals();
    }

    pub(super) fn dismiss_toast(&mut self, id: u64) {
        self.toasts.retain(|t| t.id != id);
    }

    pub(super) fn tick(&mut self) {
        self.toasts
            .retain(|t| t.action.is_some() || t.born.elapsed() < Duration::from_millis(4500));
    }

    pub(super) fn after_keys_changed(&mut self) {
        self.keychain.refresh(&self.safe);
        self.save();
    }

    pub(super) fn delete_hosts(&mut self, ids: &[Uuid]) {
        let gone = self.delete_hosts_quietly(ids);
        match gone.as_slice() {
            [] => {}
            [one] => self.toast(Tone::Neutral, "Host deleted", one.clone()),
            many => self.toast(
                Tone::Neutral,
                "Hosts deleted",
                tero_ui::format::count(many.len(), "host"),
            ),
        }
    }

    /// Take hosts `ids` out of the safe and save; returns their names.
    pub(super) fn delete_hosts_quietly(&mut self, ids: &[Uuid]) -> Vec<String> {
        let gone = self.safe.remove_hosts(ids);
        if gone.is_empty() {
            return gone;
        }
        if self.hosts.selected.is_some_and(|s| ids.contains(&s)) {
            self.hosts.selected = None;
        }
        self.hosts.picked.retain(|p| !ids.contains(p));
        if self.hosts.picked.len() < 2 {
            self.hosts.picked.clear();
        }
        if self
            .editor
            .as_ref()
            .and_then(|e| e.id)
            .is_some_and(|e| ids.contains(&e))
        {
            self.editor = None;
        }
        self.save();
        gone
    }

    pub(super) fn import_ssh_config(&mut self) {
        let Some(path) = tero_core::ssh_config::default_path() else {
            self.toast(Tone::Warning, "Nothing to import", "No ~/.ssh/config found");
            return;
        };
        match tero_core::ssh_config::import(&mut self.safe, &path) {
            Ok(0) => self.toast(
                Tone::Info,
                "Already up to date",
                "Every host in ~/.ssh/config is already here",
            ),
            Ok(n) => {
                self.after_keys_changed();
                self.toast(
                    Tone::Success,
                    "Imported from ~/.ssh/config",
                    format!("{} added", tero_ui::format::count(n, "host")),
                );
            }
            Err(e) => self.toast(Tone::Danger, "Import failed", format!("{e:#}")),
        }
    }
}

/// A list message for `page`, as the app receives it from that page.
pub(super) fn list_message(page: Page, m: listing::Message) -> Message {
    match page {
        Page::Hosts => Message::Hosts(hosts::Message::List(m)),
        Page::Keychain => Message::Keychain(keychain::Message::List(m)),
        Page::Snippets => Message::Snippets(snippets::Message::List(m)),
        Page::Tunnels => Message::Tunnels(tunnels::Message::List(m)),
        Page::KnownHosts => Message::KnownHosts(known_hosts::Message::List(m)),
        Page::Logs => Message::Logs(logs::Message::List(m)),
    }
}
