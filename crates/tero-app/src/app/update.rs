//! `update`: routes every [`Message`] to the method that handles it.
use super::{App, Message};
use crate::shot;
use iced::Task;

impl App {
    pub fn update(&mut self, message: Message) -> Task<Message> {
        let before = self.tabs.active().map(|w| w.id);
        let task = self.route(message);
        self.clear_seen();
        if self.tabs.active().map(|w| w.id) == before {
            return task;
        }
        Task::batch([task, self.reveal_active_tab()])
    }

    fn route(&mut self, message: Message) -> Task<Message> {
        match message {
            // Screens and the saved library
            Message::Onboarding(msg) => return self.on_onboarding(msg),
            Message::FirstSafe(made) => return self.on_first_safe(made),
            Message::Navigate(s) => return self.navigate(s),
            Message::Hosts(msg) => return self.on_hosts(msg),
            Message::EditHost(id) => self.edit_host(id),
            Message::DuplicateHost(id) => self.duplicate_host(id),
            Message::RemoveHost(id) => self.ask_remove_host(id),
            Message::CloseSidePane => self.close_side_pane(),
            Message::ImportSshConfig => self.import_ssh_config(),
            Message::Editor(msg) => return self.on_editor(msg),
            Message::Keychain(msg) => return self.on_keychain(msg),
            Message::Snippets(msg) => return self.on_snippets(msg),
            Message::Tunnels(msg) => self.on_tunnels(msg),
            Message::Settings(msg) => return self.on_settings(msg),
            Message::KnownHosts(msg) => return self.on_known_hosts(msg),
            Message::Logs(msg) => return self.on_logs(msg),
            Message::RemoveLogEntry(id) => self.remove_log_entry(id),
            Message::Copy(text, what) => return self.copy(text, what),
            Message::NewTab => return self.new_tab(),
            Message::TabStrip(view) => self.tab_strip = view,
            Message::SystemTheme(mode) => self.system_theme(mode),
            Message::PlaceWindowButtons => {
                return iced::window::latest()
                    .and_then(|id| iced::window::run(id, crate::platform::prepare_window))
                    .discard();
            }
            Message::DragWindow => return iced::window::latest().and_then(iced::window::drag),
            Message::ZoomWindow => return self.title_bar_double_click(),
            Message::FontsLoaded(fonts) => self.fonts_loaded(fonts),
            Message::HostLook(host, edit) => self.edit_host_look(host, edit),
            // Sessions
            Message::Session(id, msg) => return self.on_session(id, msg),
            Message::Reconnect(id) => return self.reconnect(id),
            Message::Away(msg) => return self.on_away(msg),
            Message::WindowFocus(on) => return self.window_focus(on),
            Message::Quiet => self.look_for_questions(),
            Message::Update(m) => return self.on_update(m),
            Message::Link(id, e) => return self.on_link(id, e),
            Message::OpenMenuLink(id) => return self.open_menu_link(id),
            Message::CopyMenuLink(id) => return self.copy_menu_link(id),
            Message::CopyAnswer(id, a) => return self.copy_answered(id, a),
            Message::NotificationClicked(id) => return self.notification_clicked(id),
            Message::NotifyPermission(p) => self.preferences.notify = Some(p),
            Message::Sftp(msg) => return self.on_sftp(msg),
            Message::SftpConnected(id, r) => return self.on_sftp_connected(id, r),
            Message::OpenSftp(id) => return self.sftp_from_session(id),
            Message::RunSnippet(id) => return self.run_snippet(id, true),
            Message::PasteSnippet(id) => return self.run_snippet(id, false),
            // Tabs and panes
            Message::SelectTab(id) => self.select_tab(id),
            Message::CloseTab(id) => self.close_tab(id),
            Message::CloseOtherTabs(keep) => self.close_other_tabs(keep),
            Message::ClosePane(id) => self.close_session(id),
            Message::FocusPane(tab, pane) => self.focus_pane(tab, pane),
            Message::ResizePane(tab, ev) => self.resize_pane(tab, ev),
            Message::ToggleBroadcast => self.toggle_broadcast(),
            Message::ToggleMaximize => self.toggle_maximize(),
            Message::FocusOnPane(tab, pane) => self.focus_on_pane(tab, pane),
            Message::Workspace(msg) => return self.on_workspace(msg),
            Message::EqualizePanes => self.equalize_panes(),
            Message::ToggleSidePanel => self.toggle_side_panel(),
            Message::SideTab(tab) => self.show_side_tab(tab),
            Message::SnippetQuery(q) => self.snippet_query = q,
            Message::Duplicate(s) => return self.duplicate(s),
            Message::DuplicateTab(s) => return self.duplicate_in_new_tab(s),
            Message::MoveToNewTab(s) => self.move_to_new_tab(s),
            // Splitting
            Message::Split(axis) => self.open_split_picker(axis),
            Message::SplitSearch(q) => self.split_search(q),
            Message::SplitCancel => self.split_cancel(),
            Message::SplitWith(host) => return self.split_with(host),
            // Drag and drop, context menus
            Message::Drag(ev) => self.on_drag(ev),
            Message::Drop(item, at) => self.on_drop(item, at),
            Message::OpenMenu(target, at) => self.open_menu(target, at),
            Message::CloseMenu => self.close_menu(),
            Message::FromMenu(action) => return self.choose_from_menu(*action),
            Message::Safe(msg) => return self.on_safe(msg),
            // Prompts
            Message::Ask(session, ask) => self.push_ask(session, ask),
            Message::ChallengeInput(i, v) => self.set_challenge_input(i, v),
            Message::ChallengeSubmit => self.submit_challenge(),
            Message::HostKeyAnswer(trust) => self.answer_host_key(trust),
            Message::SecretInput(v) => self.set_secret_input(v),
            Message::SecretRemember(on) => self.set_remember(on),
            Message::SecretSubmit => return self.submit_secret(),
            Message::SavedSecret(session, kind, found) => {
                return self.on_saved_secret(session, kind, found);
            }
            Message::KeychainDone(result) => self.on_keychain_done(result),
            Message::PromptCancel => self.cancel_prompt(),
            Message::ConfirmDelete(yes) => return self.confirm_delete(yes),
            // Feedback, keys, screenshots
            Message::DismissToast(id) => self.dismiss_toast(id),
            Message::Tick => self.tick(),
            Message::Shortcut(s) => return self.on_shortcut(s),
            Message::Action(a) => return self.on_action(a),
            Message::Ai(msg) => return self.on_ai(msg),
            Message::Shot(ev) => return shot::update(self, ev),
        }
        Task::none()
    }
}
