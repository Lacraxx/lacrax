//! The programs of others that Lacrax opens: where each one is, its version and its sign-in.

use super::{Reason, Res, truncate_text};
use std::{
    env, io,
    path::PathBuf,
    process::{Child, Command, Stdio},
};

/// One of them: what the person is told when something is wrong with it.
pub(crate) struct Program {
    pub missing: Reason,
    /// It is not where the person said.
    pub moved: Reason,
    pub not_opened: Reason,
    pub silent: Reason,
    /// Which word of what it says is its version, from 0: in "codex-cli 0.180.0", the 1.
    pub version_at: usize,
}

impl Program {
    /// The path chosen in settings or, without one, the first that `search` finds.
    pub(crate) fn locate(
        &self,
        chosen: &str,
        search: impl FnOnce() -> Option<PathBuf>,
    ) -> Res<PathBuf> {
        if chosen.is_empty() {
            return search().ok_or(self.missing.into());
        }
        Some(PathBuf::from(chosen)).filter(|p| p.is_file()).ok_or(self.moved.into())
    }

    /// Without going out to the network.
    pub(crate) fn version(&self, c: &mut Command) -> Res<String> {
        let done = c.arg("--version").stdin(Stdio::null()).output();
        let said = done.map_err(|e| self.not_opened.with(e))?.stdout;
        let said = String::from_utf8_lossy(&said);
        let version = said.split_whitespace().nth(self.version_at);
        version.map(str::to_owned).ok_or(self.silent.into())
    }

    /// In a window of its own, between the person and it. Nothing: nobody can tell when it closes.
    pub(crate) fn sign_in(&self, c: &mut Command) -> Res<Option<Child>> {
        open_console(c).map_err(|e| self.not_opened.with(e))
    }

    /// Something that is not work, until it is done. `failed`: it says that it could not.
    pub(crate) fn ask(&self, c: &mut Command, failed: Reason) -> Res<()> {
        let done = c.stdin(Stdio::null()).output().map_err(|e| self.not_opened.with(e))?;
        if done.status.success() {
            return Ok(());
        }
        let said = [&done.stderr, &done.stdout].map(|t| String::from_utf8_lossy(t).into_owned());
        let said = said.iter().map(|t| t.trim()).find(|t| !t.is_empty()).unwrap_or_default();
        Err(failed.with(truncate_text(said, 400)))
    }
}

/// The first of these files, in the PATH and then where their installers leave them.
pub(crate) fn find(names: &[&str], places: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    let path = env::var_os("PATH").unwrap_or_default();
    // Without the PATH of the person, the usual places: `learn_path` may not get an answer.
    let usual = ["/usr/local/bin", "/opt/homebrew/bin"].iter().filter(|_| cfg!(unix));
    env::split_paths(&path)
        .chain(places)
        .chain(usual.map(PathBuf::from))
        .flat_map(|d| names.iter().map(move |n| d.join(n)))
        .find(|p| p.is_file())
}

/// From now on Lacrax finds what is in that folder, and so does all that it opens.
#[cfg(windows)]
pub(crate) fn add_to_path(folder: PathBuf) {
    let path = env::var_os("PATH").unwrap_or_default();
    let all = env::split_paths(&path).chain([folder]);
    if let Ok(path) = env::join_paths(all) {
        // SAFETY: on Windows the variables of a process can change while others read them.
        unsafe { env::set_var("PATH", path) };
    }
}

/// Lacrax can be opened from a session of the same program, whose variables are not for this one.
pub(crate) fn drop_variables(c: &mut Command, is_of_a_session: impl Fn(&str) -> bool) {
    for (name, _) in env::vars_os() {
        if is_of_a_session(&name.to_string_lossy().to_uppercase()) {
            c.env_remove(name);
        }
    }
}

/// Keeps each process from opening a console window.
pub(crate) fn no_window(c: &mut Command) -> &mut Command {
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(c, 0x0800_0000);
    c
}

/// Opens a program in a console of its own, where the person answers it.
fn open_console(c: &mut Command) -> io::Result<Option<Child>> {
    #[cfg(windows)]
    return std::os::windows::process::CommandExt::creation_flags(c, 0x0000_0010).spawn().map(Some);
    #[cfg(unix)]
    super::unix::open_terminal(c).map(|()| None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::TestFolder;

    #[test]
    fn one_that_moved_is_told_apart_from_one_that_is_not_there() {
        let program = Program {
            missing: Reason::CodexMissing,
            moved: Reason::CodexMoved,
            not_opened: Reason::CodexNotOpened,
            silent: Reason::CodexSilent,
            version_at: 1,
        };
        let folder = TestFolder::new();
        let file = folder.join("codex.exe");
        let chosen = file.to_string_lossy();
        let found = || Some(PathBuf::from("found"));
        assert_eq!(program.locate("", found), Ok("found".into()));
        assert_eq!(program.locate("", || None), Err(Reason::CodexMissing.into()));
        // The one that was chosen, or none: another one could be of another account.
        assert_eq!(program.locate(&chosen, found), Err(Reason::CodexMoved.into()));
        std::fs::write(&file, "").unwrap();
        assert_eq!(program.locate(&chosen, found), Ok(file.clone()));
        let gone = program.version(&mut Command::new(folder.join("gone"))).unwrap_err();
        assert_eq!(gone.reason, Reason::CodexNotOpened);
    }
}
