//! Session tabs and their split panes.
//!
//! [`Workspace`] is one tab: a grid of panes, each showing a session.
//! [`Tabs`] owns every tab, which one is visible, and the rules for moving
//! sessions between panes and tabs by drag and drop. Neither knows about
//! connections: a session here is only its id.
use crate::session::SessionId;
use iced::widget::pane_grid::{
    self, Axis, Configuration, Direction, Edge, Node, Pane, Region, Target,
};
use tero_core::layout::Layout;
use tero_ui::drag::Zone;
use uuid::Uuid;

pub type TabId = u64;

pub struct Workspace {
    pub id: TabId,
    pub panes: pane_grid::State<SessionId>,
    /// The pane that receives the keyboard.
    pub focus: Pane,
    /// Typing in the focused pane goes to every live pane of the tab.
    pub broadcast: bool,
}

impl Workspace {
    pub fn new(id: TabId, session: SessionId) -> Self {
        let (panes, focus) = pane_grid::State::new(session);
        Self {
            id,
            panes,
            focus,
            broadcast: false,
        }
    }

    /// A tab laid out as `config` says, focused on its first pane.
    pub fn from_configuration(id: TabId, config: Configuration<SessionId>) -> Self {
        let panes = pane_grid::State::with_configuration(config);
        let focus = panes
            .layout()
            .pane_regions(0.0, 0.0, iced::Size::new(1.0, 1.0))
            .into_iter()
            .min_by(|(_, a), (_, b)| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)))
            .map(|(p, _)| p);
        let focus = focus.or_else(|| panes.iter().next().map(|(p, _)| *p));
        Self {
            id,
            focus: focus.unwrap_or_else(|| pane_grid::State::new(0).1),
            panes,
            broadcast: false,
        }
    }

    /// This tab's layout to save: its splits and, for each pane, what
    /// `host_of` says the pane's session shows (`None`: this computer).
    pub fn layout(&self, host_of: &impl Fn(SessionId) -> Option<Uuid>) -> Layout {
        fn walk(
            node: &Node,
            panes: &pane_grid::State<SessionId>,
            host_of: &impl Fn(SessionId) -> Option<Uuid>,
        ) -> Layout {
            match node {
                Node::Pane(p) => Layout::Pane {
                    host: panes.get(*p).and_then(|s| host_of(*s)),
                },
                Node::Split {
                    axis, ratio, a, b, ..
                } => Layout::Split {
                    side_by_side: *axis == Axis::Vertical,
                    ratio: *ratio,
                    a: Box::new(walk(a, panes, host_of)),
                    b: Box::new(walk(b, panes, host_of)),
                },
            }
        }
        walk(self.panes.layout(), &self.panes, host_of)
    }

    pub fn sessions(&self) -> impl Iterator<Item = SessionId> + '_ {
        self.panes.iter().map(|(_, s)| *s)
    }

    pub fn focused(&self) -> Option<SessionId> {
        self.panes.get(self.focus).copied()
    }

    pub fn contains(&self, session: SessionId) -> bool {
        self.pane_of(session).is_some()
    }

    pub fn pane_of(&self, session: SessionId) -> Option<Pane> {
        self.panes
            .iter()
            .find(|(_, s)| **s == session)
            .map(|(p, _)| *p)
    }

    pub fn is_split(&self) -> bool {
        self.panes.len() > 1
    }

    pub fn focus_session(&mut self, session: SessionId) {
        if let Some(p) = self.pane_of(session) {
            self.focus = p;
        }
    }

    /// Put `session` next to the focused pane and focus it.
    pub fn split(&mut self, axis: Axis, session: SessionId) {
        if let Some(focused) = self.focused() {
            self.insert(session, focused, edge_of(axis));
        }
    }

    /// Put `session` in a new pane on `edge` of `beside`'s pane and focus
    /// it. False if `beside` is not in this tab.
    pub fn insert(&mut self, session: SessionId, beside: SessionId, edge: Edge) -> bool {
        let Some(target) = self.pane_of(beside) else {
            return false;
        };
        self.panes.restore();
        let axis = match edge {
            Edge::Left | Edge::Right => Axis::Vertical,
            Edge::Top | Edge::Bottom => Axis::Horizontal,
        };
        let Some((pane, _)) = self.panes.split(axis, target, session) else {
            return false;
        };
        // A split always puts the new pane after the old one.
        if matches!(edge, Edge::Left | Edge::Top) {
            self.panes.swap(pane, target);
        }
        self.focus_session(session);
        true
    }

    /// Move `session`'s pane within the tab: beside `onto` on its `region`,
    /// or swap the two for the centre.
    pub fn rearrange(&mut self, session: SessionId, onto: SessionId, region: Region) -> bool {
        let (Some(pane), Some(target)) = (self.pane_of(session), self.pane_of(onto)) else {
            return false;
        };
        if pane == target {
            return false;
        }
        self.panes.restore();
        self.panes.drop(pane, Target::Pane(target, region));
        self.focus_session(session);
        true
    }

    /// Remove a session's pane. Returns false when it was the last one, in
    /// which case the whole tab should close.
    pub fn remove(&mut self, session: SessionId) -> bool {
        let Some(pane) = self.pane_of(session) else {
            return true;
        };
        if self.panes.len() == 1 {
            return false;
        }
        if let Some((_, sibling)) = self.panes.close(pane)
            && pane == self.focus
        {
            self.focus = sibling;
        }
        if self.panes.len() == 1 {
            self.broadcast = false;
        }
        true
    }

    /// Give every split an even share.
    pub fn equalize(&mut self) {
        let splits: Vec<_> = self.panes.layout().splits().copied().collect();
        for split in splits {
            self.panes.resize(split, 0.5);
        }
    }

    /// Move the keyboard to the pane in `direction` of the focused one.
    pub fn focus_toward(&mut self, direction: Direction) {
        if let Some(p) = self.panes.adjacent(self.focus, direction) {
            self.focus = p;
        }
    }

    /// Move the keyboard to the next (or previous) pane in reading order.
    pub fn focus_cycle(&mut self, forward: bool) {
        let order = self.reading_order();
        let Some(at) = order.iter().position(|p| *p == self.focus) else {
            return;
        };
        let n = order.len();
        self.focus = order[if forward {
            (at + 1) % n
        } else {
            (at + n - 1) % n
        }];
    }

    /// Panes top to bottom, then left to right.
    pub fn reading_order(&self) -> Vec<Pane> {
        let regions = self
            .panes
            .layout()
            .pane_regions(0.0, 0.0, iced::Size::new(1.0, 1.0));
        let mut order: Vec<(Pane, iced::Rectangle)> = regions.into_iter().collect();
        order.sort_by(|(_, a), (_, b)| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
        order.into_iter().map(|(p, _)| p).collect()
    }

    /// Focus mode: show `pane` large and give it the keyboard.
    pub fn focus_on(&mut self, pane: Pane) {
        if self.panes.get(pane).is_some() {
            self.focus = pane;
            self.panes.maximize(pane);
        }
    }

    pub fn toggle_maximize(&mut self) {
        if self.panes.maximized().is_some() {
            self.panes.restore();
        } else if self.is_split() {
            self.panes.maximize(self.focus);
        }
    }
}

/// The pane grid for a saved `layout`, `open` making each pane's session
/// in reading order (`None` from it drops that pane).
pub fn configuration(
    layout: &Layout,
    open: &mut impl FnMut(Option<Uuid>) -> Option<SessionId>,
) -> Option<Configuration<SessionId>> {
    match layout {
        Layout::Pane { host } => open(*host).map(Configuration::Pane),
        Layout::Split {
            side_by_side,
            ratio,
            a,
            b,
        } => match (configuration(a, open), configuration(b, open)) {
            (Some(a), Some(b)) => Some(Configuration::Split {
                axis: if *side_by_side {
                    Axis::Vertical
                } else {
                    Axis::Horizontal
                },
                ratio: *ratio,
                a: Box::new(a),
                b: Box::new(b),
            }),
            (one, None) | (None, one) => one,
        },
    }
}

/// The edge a toolbar split opens on: right for side by side, below for
/// stacked.
fn edge_of(axis: Axis) -> Edge {
    match axis {
        Axis::Vertical => Edge::Right,
        Axis::Horizontal => Edge::Bottom,
    }
}

/// The pane edge for a drop zone; `None` for the centre.
fn edge_for(zone: Zone) -> Option<Edge> {
    match zone {
        Zone::Left => Some(Edge::Left),
        Zone::Right => Some(Edge::Right),
        Zone::Top => Some(Edge::Top),
        Zone::Bottom => Some(Edge::Bottom),
        Zone::Center | Zone::Whole => None,
    }
}

/// What is being dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dragged {
    /// A whole tab, by its tab in the strip.
    Tab(TabId),
    /// One pane, by its header.
    Pane(SessionId),
}

/// Where a drag was dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropAt {
    /// On a pane of the visible tab, in one of its zones.
    Pane(SessionId, Zone),
    /// On a tab in the strip: its left or right half.
    Tab(TabId, Zone),
    /// On the free space of the strip.
    NewTab,
}

/// Every open tab, in strip order, and the visible one.
#[derive(Default)]
pub struct Tabs {
    list: Vec<Workspace>,
    active: Option<TabId>,
}

impl Tabs {
    pub fn iter(&self) -> impl Iterator<Item = &Workspace> {
        self.list.iter()
    }

    pub fn active(&self) -> Option<&Workspace> {
        self.active.and_then(|id| self.get(id))
    }

    pub fn active_mut(&mut self) -> Option<&mut Workspace> {
        let id = self.active?;
        self.get_mut(id)
    }

    pub fn get(&self, id: TabId) -> Option<&Workspace> {
        self.list.iter().find(|t| t.id == id)
    }

    pub fn get_mut(&mut self, id: TabId) -> Option<&mut Workspace> {
        self.list.iter_mut().find(|t| t.id == id)
    }

    /// The tab showing `session`.
    pub fn of_session(&self, session: SessionId) -> Option<&Workspace> {
        self.list.iter().find(|t| t.contains(session))
    }

    /// The focused session of the visible tab.
    pub fn focused(&self) -> Option<SessionId> {
        self.active().and_then(Workspace::focused)
    }

    pub fn select(&mut self, id: TabId) {
        if self.get(id).is_some() {
            self.active = Some(id);
        }
    }

    /// Show the `n`th tab (0-based), if there is one.
    pub fn select_index(&mut self, n: usize) -> bool {
        match self.list.get(n) {
            Some(t) => {
                self.active = Some(t.id);
                true
            }
            None => false,
        }
    }

    /// Show the tab after (`forward`) or before the one shown, going
    /// round at the ends. `false` when there is no tab.
    pub fn select_next(&mut self, forward: bool) -> bool {
        let n = self.list.len();
        if n == 0 {
            return false;
        }
        let at = self
            .active
            .and_then(|a| self.list.iter().position(|t| t.id == a));
        let next = match (at, forward) {
            (None, _) => 0,
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
        };
        self.active = Some(self.list[next].id);
        true
    }

    /// Add a laid-out tab at the end and show it.
    pub fn open_workspace(&mut self, w: Workspace) {
        self.active = Some(w.id);
        self.list.push(w);
    }

    /// Open `session` in a new tab `id` at the end and show it.
    pub fn open(&mut self, id: TabId, session: SessionId) {
        self.list.push(Workspace::new(id, session));
        self.active = Some(id);
    }

    /// Take `session` out of its pane. A tab left empty closes, and the
    /// visible tab moves to its neighbour.
    pub fn remove_session(&mut self, session: SessionId) {
        let Some(pos) = self.list.iter().position(|t| t.contains(session)) else {
            return;
        };
        if self.list[pos].remove(session) {
            return;
        }
        let gone = self.list.remove(pos).id;
        if self.active == Some(gone) {
            self.active = self
                .list
                .get(pos.min(self.list.len().saturating_sub(1)))
                .map(|t| t.id);
        }
    }

    /// Whether `item` may be dropped `at`. Targets light up only for
    /// drops this accepts.
    pub fn accepts(&self, item: Dragged, at: DropAt) -> bool {
        match (item, at) {
            // A tab onto its own panes, or on itself, means nothing.
            (Dragged::Tab(tab), DropAt::Pane(onto, zone)) => {
                zone != Zone::Center && self.of_session(onto).is_some_and(|t| t.id != tab)
            }
            (Dragged::Tab(tab), DropAt::Tab(onto, _)) => tab != onto,
            (Dragged::Tab(_), DropAt::NewTab) => false,
            (Dragged::Pane(s), DropAt::Pane(onto, zone)) => {
                s != onto
                    && (zone != Zone::Center
                        || self.of_session(s).map(|t| t.id) == self.of_session(onto).map(|t| t.id))
            }
            (Dragged::Pane(s), DropAt::Tab(onto, _)) => {
                self.of_session(s).is_some_and(|t| t.id != onto)
            }
            // Its own tab already.
            (Dragged::Pane(s), DropAt::NewTab) => {
                self.of_session(s).is_some_and(Workspace::is_split)
            }
        }
    }

    /// Carry out a drop. `new_tab` gives the id for a tab this creates.
    /// Returns whether anything changed.
    pub fn drop(&mut self, item: Dragged, at: DropAt, new_tab: impl FnOnce() -> TabId) -> bool {
        if !self.accepts(item, at) {
            return false;
        }
        match (item, at) {
            (Dragged::Tab(tab), DropAt::Pane(onto, zone)) => {
                let Some(edge) = edge_for(zone) else {
                    return false;
                };
                self.merge(tab, onto, edge)
            }
            (Dragged::Tab(tab), DropAt::Tab(onto, zone)) => {
                self.reorder(tab, onto, zone == Zone::Right);
                true
            }
            (Dragged::Pane(s), DropAt::Pane(onto, zone)) => self.move_pane(s, onto, zone),
            (Dragged::Pane(s), DropAt::Tab(onto, _)) => {
                let Some(beside) = self.get(onto).and_then(Workspace::focused) else {
                    return false;
                };
                self.move_pane(s, beside, Zone::Right)
            }
            (Dragged::Pane(s), DropAt::NewTab) => {
                self.remove_session(s);
                self.open(new_tab(), s);
                true
            }
            (Dragged::Tab(_), DropAt::NewTab) => false,
        }
    }

    /// Move a pane beside `onto` (any tab), or swap within a tab.
    fn move_pane(&mut self, s: SessionId, onto: SessionId, zone: Zone) -> bool {
        let (Some(from), Some(to)) = (
            self.of_session(s).map(|t| t.id),
            self.of_session(onto).map(|t| t.id),
        ) else {
            return false;
        };
        if from == to {
            let region = edge_for(zone).map_or(Region::Center, Region::Edge);
            return self
                .get_mut(to)
                .is_some_and(|w| w.rearrange(s, onto, region));
        }
        let Some(edge) = edge_for(zone) else {
            return false;
        };
        self.remove_session(s);
        let placed = self.get_mut(to).is_some_and(|w| w.insert(s, onto, edge));
        if placed {
            self.active = Some(to);
        }
        placed
    }

    /// Move every pane of tab `from` next to `onto` and close `from`. The
    /// focused pane lands on `edge`; the others follow it in a row or
    /// column, in their order.
    fn merge(&mut self, from: TabId, onto: SessionId, edge: Edge) -> bool {
        let Some(source) = self.get(from) else {
            return false;
        };
        let lead = source.focused();
        let mut moving: Vec<SessionId> = lead.into_iter().collect();
        moving.extend(source.sessions().filter(|s| Some(*s) != lead));
        let Some(to) = self.of_session(onto).map(|t| t.id) else {
            return false;
        };
        let Some(pos) = self.list.iter().position(|t| t.id == from) else {
            return false;
        };
        self.list.remove(pos);
        let Some(w) = self.get_mut(to) else {
            return false;
        };
        let follow = match edge {
            Edge::Left | Edge::Right => Edge::Right,
            Edge::Top | Edge::Bottom => Edge::Bottom,
        };
        let mut beside = onto;
        for (i, s) in moving.iter().enumerate() {
            w.insert(*s, beside, if i == 0 { edge } else { follow });
            beside = *s;
        }
        if let Some(first) = moving.first() {
            w.focus_session(*first);
        }
        self.active = Some(to);
        true
    }

    /// Move tab `tab` just before (or after) tab `onto`.
    fn reorder(&mut self, tab: TabId, onto: TabId, after: bool) {
        let Some(from) = self.list.iter().position(|t| t.id == tab) else {
            return;
        };
        let moved = self.list.remove(from);
        let at = self
            .list
            .iter()
            .position(|t| t.id == onto)
            .map_or(self.list.len(), |i| if after { i + 1 } else { i });
        self.list.insert(at, moved);
    }

    /// Close every tab but `keep`; returns the sessions of the closed ones.
    pub fn close_others(&mut self, keep: TabId) -> Vec<SessionId> {
        let mut gone = vec![];
        self.list.retain(|t| {
            if t.id == keep {
                true
            } else {
                gone.extend(t.sessions());
                false
            }
        });
        if self.get(keep).is_some() {
            self.active = Some(keep);
        }
        gone
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sessions of a tab, top to bottom then left to right.
    fn reading_order(w: &Workspace) -> Vec<SessionId> {
        let regions = w
            .panes
            .layout()
            .pane_regions(0.0, 0.0, iced::Size::new(100.0, 100.0));
        let mut v: Vec<_> = regions
            .into_iter()
            .map(|(p, r)| ((r.y as i32, r.x as i32), *w.panes.get(p).unwrap()))
            .collect();
        v.sort();
        v.into_iter().map(|(_, s)| s).collect()
    }

    fn ids(t: &Tabs) -> Vec<TabId> {
        t.iter().map(|w| w.id).collect()
    }

    #[test]
    fn a_saved_layout_opens_as_the_same_tab() {
        let (web, db) = (Uuid::new_v4(), Uuid::new_v4());
        let mut w = Workspace::new(1, 10);
        w.split(Axis::Vertical, 11);
        w.split(Axis::Horizontal, 12);
        let hosts = std::collections::HashMap::from([(10, web), (11, db)]);
        let saved = w.layout(&|s| hosts.get(&s).copied());
        assert_eq!(saved.panes(), vec![Some(web), Some(db), None]);

        let mut next = 20;
        let mut made = Vec::new();
        let config = configuration(&saved, &mut |h| {
            next += 1;
            made.push((next, h));
            Some(next)
        })
        .expect("a layout");
        let back = Workspace::from_configuration(2, config);
        assert_eq!(back.sessions().count(), 3);
        assert_eq!(reading_order(&back), vec![21, 22, 23]);
        assert_eq!(back.focused(), Some(21));
        let again: std::collections::HashMap<_, _> = made.into_iter().collect();
        assert_eq!(back.layout(&|s| again.get(&s).copied().flatten()), saved);

        // A pane that cannot open folds its split away.
        let mut tabs = Tabs::default();
        let only =
            configuration(&saved, &mut |h| h.filter(|h| *h == web).map(|_| 30)).expect("one pane");
        tabs.open_workspace(Workspace::from_configuration(3, only));
        assert_eq!(tabs.focused(), Some(30));
        assert!(!tabs.active().unwrap().is_split());
    }

    #[test]
    fn split_focus_and_close() {
        let mut w = Workspace::new(1, 10);
        assert!(!w.is_split());
        w.split(Axis::Vertical, 11);
        assert_eq!(w.focused(), Some(11));
        w.split(Axis::Horizontal, 12);
        assert_eq!(w.sessions().count(), 3);
        assert!(w.remove(12));
        assert!(matches!(w.focused(), Some(10 | 11)));
        assert!(w.remove(11));
        assert!(!w.remove(10), "last pane closes the tab");
    }

    #[test]
    fn insert_on_every_edge() {
        let mut w = Workspace::new(1, 10);
        assert!(w.insert(11, 10, Edge::Left));
        assert_eq!(reading_order(&w), vec![11, 10]);
        assert_eq!(w.focused(), Some(11));
        assert!(w.insert(12, 10, Edge::Right));
        assert_eq!(reading_order(&w), vec![11, 10, 12]);
        assert!(w.insert(13, 11, Edge::Top));
        assert_eq!(reading_order(&w)[0], 13);
        assert!(w.insert(14, 12, Edge::Bottom));
        assert_eq!(*reading_order(&w).last().unwrap(), 14);
        assert!(!w.insert(15, 99, Edge::Left), "unknown neighbour");
    }

    #[test]
    fn rearrange_and_swap() {
        let mut w = Workspace::new(1, 10);
        w.insert(11, 10, Edge::Right);
        assert!(w.rearrange(11, 10, Region::Edge(Edge::Left)));
        assert_eq!(reading_order(&w), vec![11, 10]);
        assert!(w.rearrange(11, 10, Region::Center));
        assert_eq!(reading_order(&w), vec![10, 11]);
        assert!(!w.rearrange(10, 10, Region::Center), "onto itself");
    }

    #[test]
    fn equalize_and_cycle() {
        let mut w = Workspace::new(1, 10);
        w.insert(11, 10, Edge::Right);
        w.insert(12, 11, Edge::Right);
        let split = *w.panes.layout().splits().next().unwrap();
        w.panes.resize(split, 0.9);
        w.equalize();
        let widths: Vec<i32> = w
            .panes
            .layout()
            .pane_regions(0.0, 0.0, iced::Size::new(400.0, 100.0))
            .values()
            .map(|r| r.width.round() as i32)
            .collect();
        assert!(widths.iter().all(|x| *x >= 100), "{widths:?}");
        w.focus_session(10);
        w.focus_cycle(true);
        assert_eq!(w.focused(), Some(11));
        w.focus_cycle(false);
        w.focus_cycle(false);
        assert_eq!(w.focused(), Some(12), "wraps around");
        w.focus_session(10);
        w.focus_toward(Direction::Right);
        assert_eq!(w.focused(), Some(11));
    }

    fn three_tabs() -> Tabs {
        let mut t = Tabs::default();
        t.open(1, 10);
        t.open(2, 20);
        t.open(3, 30);
        t
    }

    #[test]
    fn drag_tab_onto_pane_merges() {
        let mut t = three_tabs();
        t.select(1);
        assert!(t.drop(Dragged::Tab(2), DropAt::Pane(10, Zone::Right), || 9));
        assert_eq!(ids(&t), vec![1, 3]);
        assert_eq!(reading_order(t.get(1).unwrap()), vec![10, 20]);
        assert_eq!(t.active().map(|w| w.id), Some(1));
        assert_eq!(t.focused(), Some(20));
    }

    #[test]
    fn drag_split_tab_brings_all_its_panes() {
        let mut t = three_tabs();
        t.get_mut(2).unwrap().split(Axis::Vertical, 21);
        assert!(t.drop(Dragged::Tab(2), DropAt::Pane(10, Zone::Bottom), || 9));
        assert_eq!(t.get(1).unwrap().sessions().count(), 3);
        assert_eq!(t.focused(), Some(21), "the focused pane leads");
    }

    #[test]
    fn refused_drops_change_nothing() {
        let mut t = three_tabs();
        assert!(!t.drop(Dragged::Tab(1), DropAt::Pane(10, Zone::Left), || 9));
        assert!(!t.drop(Dragged::Tab(1), DropAt::Tab(1, Zone::Left), || 9));
        assert!(!t.drop(Dragged::Tab(1), DropAt::NewTab, || 9));
        assert!(
            !t.drop(Dragged::Pane(10), DropAt::NewTab, || 9),
            "already alone"
        );
        assert!(!t.drop(Dragged::Pane(10), DropAt::Pane(10, Zone::Left), || 9));
        assert!(
            !t.drop(Dragged::Pane(10), DropAt::Pane(20, Zone::Center), || 9),
            "no swap across tabs"
        );
        assert_eq!(ids(&t), vec![1, 2, 3]);
    }

    #[test]
    fn reorder_tabs() {
        let mut t = three_tabs();
        assert!(t.drop(Dragged::Tab(1), DropAt::Tab(3, Zone::Right), || 9));
        assert_eq!(ids(&t), vec![2, 3, 1]);
        assert!(t.drop(Dragged::Tab(1), DropAt::Tab(2, Zone::Left), || 9));
        assert_eq!(ids(&t), vec![1, 2, 3]);
    }

    #[test]
    fn pane_to_new_tab_and_into_another() {
        let mut t = three_tabs();
        t.get_mut(1).unwrap().split(Axis::Vertical, 11);
        assert!(t.drop(Dragged::Pane(11), DropAt::NewTab, || 9));
        assert_eq!(ids(&t), vec![1, 2, 3, 9]);
        assert_eq!(t.active().map(|w| w.id), Some(9));
        assert!(!t.get(1).unwrap().is_split());
        // A pane dropped on another tab joins it; its own tab closes.
        assert!(t.drop(Dragged::Pane(11), DropAt::Tab(2, Zone::Left), || 8));
        assert_eq!(ids(&t), vec![1, 2, 3]);
        assert_eq!(reading_order(t.get(2).unwrap()), vec![20, 11]);
        assert_eq!(t.active().map(|w| w.id), Some(2));
    }

    #[test]
    fn closing_a_tab_shows_its_neighbour() {
        let mut t = three_tabs();
        t.select(2);
        t.remove_session(20);
        assert_eq!(ids(&t), vec![1, 3]);
        assert_eq!(t.active().map(|w| w.id), Some(3));
        assert_eq!(t.close_others(1), vec![30]);
        assert_eq!(t.active().map(|w| w.id), Some(1));
    }

    #[test]
    fn next_and_previous_tab_go_round() {
        let mut t = Tabs::default();
        assert!(!t.select_next(true));
        for (tab, session) in [(1, 10), (2, 20), (3, 30)] {
            t.open(tab, session);
        }
        assert_eq!(t.active().map(|w| w.id), Some(3));
        t.select_next(true);
        assert_eq!(t.active().map(|w| w.id), Some(1));
        t.select_next(false);
        t.select_next(false);
        assert_eq!(t.active().map(|w| w.id), Some(2));
    }
}
