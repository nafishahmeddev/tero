//! Saved workspaces: a tab's split layout with the host in each pane, kept
//! in the safe so it opens again the same way.
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A tab's panes: one pane, or two parts side by side or stacked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Layout {
    /// A pane and what it shows: a host, or `None` for this computer.
    Pane { host: Option<Uuid> },
    /// Two parts; `side_by_side` splits left and right, else top and
    /// bottom; `ratio` is the first part's share (0..1).
    Split {
        side_by_side: bool,
        ratio: f32,
        a: Box<Layout>,
        b: Box<Layout>,
    },
}

impl Layout {
    /// What each pane shows, in reading order.
    pub fn panes(&self) -> Vec<Option<Uuid>> {
        match self {
            Layout::Pane { host } => vec![*host],
            Layout::Split { a, b, .. } => {
                let mut all = a.panes();
                all.extend(b.panes());
                all
            }
        }
    }

    /// The layout without the panes of hosts `exists` no longer knows (a
    /// split left with one part becomes that part); `None` when nothing
    /// is left.
    pub fn prune(&self, exists: &impl Fn(Uuid) -> bool) -> Option<Layout> {
        match self {
            Layout::Pane { host } => host.is_none_or(exists).then(|| self.clone()),
            Layout::Split {
                side_by_side,
                ratio,
                a,
                b,
            } => match (a.prune(exists), b.prune(exists)) {
                (Some(a), Some(b)) => Some(Layout::Split {
                    side_by_side: *side_by_side,
                    ratio: ratio.clamp(0.1, 0.9),
                    a: Box::new(a),
                    b: Box::new(b),
                }),
                (one, None) | (None, one) => one,
            },
        }
    }
}

/// A named layout in a safe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedWorkspace {
    pub id: Uuid,
    pub name: String,
    pub layout: Layout,
}

/// A name for a new workspace from the names of its panes:
/// "web + db", "web + db + 2 more"; `taken` names are avoided with " 2",
/// " 3"….
pub fn name_for(panes: &[&str], taken: &[&str]) -> String {
    let base = match panes {
        [] => "Workspace".to_owned(),
        [one] => (*one).to_owned(),
        [a, b] => format!("{a} + {b}"),
        [a, b, rest @ ..] => format!("{a} + {b} + {} more", rest.len()),
    };
    if !taken.contains(&base.as_str()) {
        return base;
    }
    (2..)
        .map(|n| format!("{base} {n}"))
        .find(|n| !taken.contains(&n.as_str()))
        .unwrap_or(base)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pane(h: Option<Uuid>) -> Box<Layout> {
        Box::new(Layout::Pane { host: h })
    }

    #[test]
    fn panes_read_in_order_and_a_gone_host_folds_its_split() {
        let (web, db, gone) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
        let layout = Layout::Split {
            side_by_side: true,
            ratio: 0.5,
            a: pane(Some(web)),
            b: Box::new(Layout::Split {
                side_by_side: false,
                ratio: 0.3,
                a: pane(Some(gone)),
                b: pane(None),
            }),
        };
        assert_eq!(layout.panes(), vec![Some(web), Some(gone), None]);
        let kept = layout.prune(&|h| h != gone).expect("something left");
        assert_eq!(kept.panes(), vec![Some(web), None]);
        let Layout::Split { b, .. } = &kept else {
            panic!("still a split");
        };
        assert_eq!(**b, Layout::Pane { host: None });
        assert!(pane(Some(gone)).prune(&|h| h != gone).is_none());
        let _ = db;
    }

    #[test]
    fn a_workspace_is_named_after_its_panes_and_never_twice() {
        assert_eq!(name_for(&["web"], &[]), "web");
        assert_eq!(name_for(&["web", "db"], &[]), "web + db");
        assert_eq!(name_for(&["web", "db", "a", "b"], &[]), "web + db + 2 more");
        assert_eq!(name_for(&["web", "db"], &["web + db"]), "web + db 2");
        assert_eq!(
            name_for(&["web", "db"], &["web + db", "web + db 2"]),
            "web + db 3"
        );
    }

    #[test]
    fn a_layout_reads_back_what_it_wrote() {
        let w = SavedWorkspace {
            id: Uuid::new_v4(),
            name: "web + db".into(),
            layout: Layout::Split {
                side_by_side: false,
                ratio: 0.25,
                a: pane(None),
                b: pane(Some(Uuid::new_v4())),
            },
        };
        let back: SavedWorkspace =
            serde_json::from_str(&serde_json::to_string(&w).unwrap()).unwrap();
        assert_eq!(back, w);
    }
}
