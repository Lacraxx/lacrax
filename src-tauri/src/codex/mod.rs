//! The only place that knows Codex: how it is spoken to and what its events mean.

mod account;
mod bridge;
mod cli;
mod events;
mod permissions;
mod server;
mod servers;
mod shell;
mod title;

pub use account::account;
pub use bridge::{launch, run};
pub use cli::*;
pub(crate) use events::{is_about, on_event};
pub use permissions::describe;
pub use title::title;
