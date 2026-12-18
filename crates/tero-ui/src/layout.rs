//! Responsive layout: window-width breakpoints and the rules that hang off
//! them. Screens never test widths themselves; they ask for the
//! [`Breakpoint`] of the space they are given.
use crate::tokens::layout;

/// How much room a screen has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Breakpoint {
    /// Under [`layout::REGULAR_MIN`]: the sidebar shows icons only and the
    /// side pane floats over the screen.
    Compact,
    /// The side pane still floats; everything else is full size.
    Regular,
    /// From [`layout::WIDE_MIN`]: the side pane sits beside the screen.
    Wide,
}

impl Breakpoint {
    pub fn of(width: f32) -> Self {
        if width < layout::REGULAR_MIN {
            Breakpoint::Compact
        } else if width < layout::WIDE_MIN {
            Breakpoint::Regular
        } else {
            Breakpoint::Wide
        }
    }

    /// The sidebar keeps its labels.
    pub fn labelled_sidebar(self) -> bool {
        self != Breakpoint::Compact
    }

    /// The side pane takes its own column instead of floating.
    pub fn docked_pane(self) -> bool {
        self == Breakpoint::Wide
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths_fall_into_their_breakpoint() {
        assert_eq!(Breakpoint::of(0.0), Breakpoint::Compact);
        assert_eq!(
            Breakpoint::of(layout::REGULAR_MIN - 1.0),
            Breakpoint::Compact
        );
        assert_eq!(Breakpoint::of(layout::REGULAR_MIN), Breakpoint::Regular);
        assert_eq!(Breakpoint::of(layout::WIDE_MIN - 1.0), Breakpoint::Regular);
        assert_eq!(Breakpoint::of(layout::WIDE_MIN), Breakpoint::Wide);
        assert_eq!(Breakpoint::of(4000.0), Breakpoint::Wide);
    }

    #[test]
    fn only_compact_drops_sidebar_labels_and_only_wide_docks_the_pane() {
        assert!(!Breakpoint::Compact.labelled_sidebar());
        assert!(Breakpoint::Regular.labelled_sidebar());
        assert!(!Breakpoint::Regular.docked_pane());
        assert!(Breakpoint::Wide.docked_pane());
    }
}
