//! # tero-term
//!
//! A terminal emulator split in two:
//!
//! * [`Terminal`]: the emulator state (grid, scrollback, modes). Feed it the
//!   bytes a remote shell prints; it reports what must be written back.
//! * [`TerminalView`]: an iced widget that draws a [`Terminal`] with the Tero
//!   theme and turns keyboard/mouse input into bytes for the remote side.
//!
//! The crate knows nothing about SSH: any byte stream works.

mod colors;
mod input;
mod marks;
mod model;
mod view;

pub use marks::Failure;
pub use model::{Cursor, Options, Output, Select, SelectKind, Terminal};
pub use view::TerminalView;
