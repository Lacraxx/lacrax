//! Files: how one that cannot be read is told, and writing one that somebody may be reading.

use super::{Problem, Reason, Res};
use std::{fs, io, path::Path};

/// Says which one it was.
pub(crate) fn unreadable(path: &Path) -> impl Fn(io::Error) -> Problem {
    move |e| Reason::FileUnreadable.with(format!("{}: {e}", path.display()))
}

/// All of it or nothing: whoever reads it never finds it half written.
pub(crate) fn write_whole(path: &Path, text: &[u8]) -> Res<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, text)
        .and_then(|_| fs::rename(&tmp, path))
        .map_err(|e| Reason::FileNotSaved.with(format!("{}: {e}", path.display())))
}
