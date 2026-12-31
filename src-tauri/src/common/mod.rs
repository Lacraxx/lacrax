//! What every part uses: how a failure is told, the log, the clock and the programs of others.

mod copy;
mod files;
mod json;
mod log;
mod problem;
mod program;
#[cfg(test)]
#[path = "../../tests/support/system.rs"]
pub(crate) mod system;
#[cfg(test)]
mod testing;
mod text;
#[cfg(unix)]
mod unix;
pub(crate) mod winget;

pub(crate) use copy::{copy_whole, free_room, weight};
pub(crate) use files::{is_inside, unreadable, write_whole};
pub(crate) use json::{as_list, as_moment, as_text};
pub(crate) use log::Log;
pub use problem::{Problem, Reason};
#[cfg(windows)]
pub(crate) use program::add_to_path;
pub(crate) use program::{Program, drop_variables, find, no_window};
#[cfg(test)]
pub(crate) use testing::TestFolder;
pub(crate) use text::{end_of, is_hidden, plain_text, relative_path, truncate_text, unless_blank};
#[cfg(unix)]
pub(crate) use unix::{learn_path, own_session, see_off};

use std::{
    path::PathBuf,
    sync::{Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};

pub type Res<T> = Result<T, Problem>;

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Also when whoever had it broke: one task that fails leaves the others working.
pub(crate) fn lock<T: ?Sized>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(|e| e.into_inner())
}

/// Makes the folder of Lacrax, and gives its real name: agents say that one, and it can have two.
pub fn make_home(home: PathBuf) -> PathBuf {
    // If it cannot be made, whoever opens what is inside tells why.
    let _ = std::fs::create_dir_all(&home);
    // The real name that Windows gives starts with "\\?\", and git does not take it.
    if cfg!(windows) { home } else { home.canonicalize().unwrap_or(home) }
}
