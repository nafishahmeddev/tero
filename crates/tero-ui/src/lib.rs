//! # Tero design system
//!
//! Layers, from the bottom up:
//!
//! * [`tokens`]: spacing, radius, type scale and motion constants.
//! * [`theme`]: the [`Theme`] type (semantic colours for dark/light) which
//!   implements every iced widget `Catalog`, so plain iced widgets pick up
//!   the Tero look automatically.
//! * [`style`]: the per-widget style classes (`button::Class::Primary`, ...).
//! * [`format`]: shared formatting for sizes, times and permissions.
//! * [`drag`]: drag-and-drop sources and drop targets.
//! * [`components`]: higher-level building blocks (host cards, tabs, nav
//!   items, modals, toasts...) composed from the layers above.
//!
//! Apps should only reach for `components` and `style` classes; raw colours
//! are an implementation detail of the theme.

pub mod components;
pub mod drag;
pub mod focus;
pub mod fonts;
pub mod format;
pub mod headless;
pub mod icon;
pub mod layout;
pub mod os_mark;
pub mod style;
pub mod theme;
pub mod tokens;

pub use icon::Icon;
pub use layout::Breakpoint;
pub use os_mark::{Glyph, OsMark};
pub use theme::{Theme, Tone, wear};

/// An [`iced::Element`] bound to the Tero [`Theme`].
pub type Element<'a, Message> = iced::Element<'a, Message, Theme, iced::Renderer>;
