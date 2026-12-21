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

mod blocks;
mod colors;
mod flow;
mod guess;
mod highlight;
mod input;
mod links;
mod marks;
mod model;
mod prompt;
mod view;

pub use blocks::{BlockId, Rail};
pub use highlight::Highlights;
pub use links::{Link, Target};
pub use marks::{Progress, Prompt, Ran};
pub use model::{COPY_MAX, Cursor, Options, Output, Select, SelectKind, Terminal};
pub use prompt::PromptLine;
pub use view::{LinkEvent, TerminalView};
