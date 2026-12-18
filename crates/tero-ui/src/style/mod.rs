//! Style classes for every iced widget Tero uses.
//!
//! Each module defines a `Class` enum and implements the widget's `Catalog`
//! for [`Theme`](crate::Theme). Use them with `.class(...)`:
//!
//! ```ignore
//! button("Connect").class(style::button::Class::Primary)
//! ```

pub mod button;
pub mod checkbox;
pub mod container;
pub mod drop;
pub mod float;
pub mod pane_grid;
pub mod pick_list;
pub mod progress_bar;
pub mod rule;
pub mod scrollable;
pub mod text;
pub mod text_editor;
pub mod text_input;
pub mod toggler;
