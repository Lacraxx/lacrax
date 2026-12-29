//! The only place that knows Claude Code: how it is launched and what its events mean.

mod account;
mod cli;
mod context;
mod control;
mod events;
pub mod permissions;
mod pieces;
pub mod plugin;
mod title;
pub mod told;
pub mod took;

pub use account::*;
pub use cli::*;
pub use context::context;
pub use control::last_kept;
pub(crate) use events::{is_about, on_event};
pub use pieces::*;
pub use title::title;
