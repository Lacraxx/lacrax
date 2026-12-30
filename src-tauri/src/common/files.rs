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

/// Whether it is in there, by its real name: neither the folder itself nor through a link.
pub(crate) fn is_inside(folder: &Path, path: &Path) -> bool {
    let real = |p: &Path| p.canonicalize().ok();
    real(folder).zip(real(path)).is_some_and(|(folder, p)| p != folder && p.starts_with(folder))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::TestFolder;

    #[test]
    fn only_what_is_really_in_a_folder_is_inside_of_it() {
        let place = TestFolder::new();
        let home = place.join("home");
        fs::create_dir_all(home.join("chats/1")).unwrap();
        fs::create_dir_all(place.join("home-of-ana")).unwrap();
        assert!(is_inside(&home, &home.join("chats/1")));
        for other in [&*home, &place, &place.join("home-of-ana"), &home.join("../home-of-ana")] {
            assert!(!is_inside(&home, other), "{}", other.display());
        }
        assert!(!is_inside(&home, &home.join("gone")), "it is not there");
        #[cfg(windows)]
        let is_linked = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .args([home.join("link"), place.join("home-of-ana")])
            .output()
            .is_ok_and(|s| s.status.success());
        #[cfg(unix)]
        let is_linked =
            std::os::unix::fs::symlink(place.join("home-of-ana"), home.join("link")).is_ok();
        assert!(is_linked && !is_inside(&home, &home.join("link")), "a link leads out of it");
    }
}
