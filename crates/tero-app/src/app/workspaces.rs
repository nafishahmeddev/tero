//! Saved workspaces: a tab's layout kept in the safe (⌘S), opened again
//! from the Hosts page, renamed or deleted there.
use super::{App, Message, Screen};
use crate::workspace::{self, Workspace};
use iced::Task;
use tero_core::layout::{SavedWorkspace, name_for};
use tero_ui::Tone;
use uuid::Uuid;

/// Saving, opening, renaming and deleting saved workspaces.
#[derive(Debug, Clone)]
pub enum WorkspaceMessage {
    /// ⌘S, or Save as workspace in a tab's menu.
    Save,
    Open(Uuid),
    /// Open the rename pane.
    Rename(Uuid),
    Name(String),
    SaveName,
    CloseRename,
    Delete(Uuid),
}

/// The rename pane's form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rename {
    pub id: Uuid,
    pub name: String,
}

impl App {
    pub(super) fn on_workspace(&mut self, msg: WorkspaceMessage) -> Task<Message> {
        match msg {
            WorkspaceMessage::Save => self.save_workspace(),
            WorkspaceMessage::Open(id) => return self.open_workspace(id),
            WorkspaceMessage::Rename(id) => {
                if let Some(w) = self.safe.workspaces.iter().find(|w| w.id == id) {
                    self.editor = None;
                    self.hosts.group_form = None;
                    self.rename = Some(Rename {
                        id,
                        name: w.name.clone(),
                    });
                }
            }
            WorkspaceMessage::Name(n) => {
                if let Some(r) = &mut self.rename {
                    r.name = n;
                }
            }
            WorkspaceMessage::SaveName => {
                let Some(r) = self.rename.take_if(|r| !r.name.trim().is_empty()) else {
                    return Task::none();
                };
                if let Some(w) = self.safe.workspaces.iter_mut().find(|w| w.id == r.id) {
                    w.name = r.name.trim().to_owned();
                    self.save();
                }
            }
            WorkspaceMessage::CloseRename => self.rename = None,
            WorkspaceMessage::Delete(id) => {
                let before = self.safe.workspaces.len();
                self.safe.workspaces.retain(|w| w.id != id);
                if self.safe.workspaces.len() != before {
                    self.save();
                }
                if self.rename.as_ref().is_some_and(|r| r.id == id) {
                    self.rename = None;
                }
            }
        }
        Task::none()
    }

    /// Keep the visible tab's layout in the safe, named after its panes.
    fn save_workspace(&mut self) {
        let Some(w) = self.tabs.active() else {
            return;
        };
        let host_of = |s| {
            self.sessions
                .iter()
                .find(|x| x.id == s)
                .and_then(|x| x.host)
        };
        let layout = w.layout(&host_of);
        let labels: Vec<String> = w
            .sessions()
            .filter_map(|s| self.sessions.iter().find(|x| x.id == s))
            .map(|s| s.name(&self.sessions))
            .collect();
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        let taken: Vec<&str> = self
            .safe
            .workspaces
            .iter()
            .map(|w| w.name.as_str())
            .collect();
        let name = name_for(&labels, &taken);
        self.safe.workspaces.push(SavedWorkspace {
            id: Uuid::new_v4(),
            name: name.clone(),
            layout,
        });
        self.save();
        self.toast(
            Tone::Success,
            "Workspace saved",
            format!("{name} · open it from Hosts"),
        );
    }

    /// Open a saved workspace in a new tab: one session per pane, every
    /// one started. Panes of hosts no longer in the safe are left out.
    fn open_workspace(&mut self, id: Uuid) -> Task<Message> {
        let Some(saved) = self.safe.workspaces.iter().find(|w| w.id == id) else {
            return Task::none();
        };
        let Some(layout) = saved.layout.prune(&|h| self.safe.host(h).is_some()) else {
            self.toast(
                Tone::Warning,
                "Nothing to open",
                "The hosts of this workspace are no longer in this safe.",
            );
            return Task::none();
        };
        let mut made = Vec::new();
        let config = workspace::configuration(&layout, &mut |host| {
            let s = self.new_session(host)?;
            made.push(s);
            Some(s)
        });
        let Some(config) = config else {
            return Task::none();
        };
        let tab = self.id();
        self.tabs
            .open_workspace(Workspace::from_configuration(tab, config));
        self.screen = Screen::Sessions;
        Task::batch(made.into_iter().map(|s| self.start(s)).collect::<Vec<_>>())
    }
}
