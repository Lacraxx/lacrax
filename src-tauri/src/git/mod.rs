//! The folder where an agent works, through the machine's own `git` and nothing else.

mod index;
mod keys;
mod own;
mod points;
mod remote;
mod work;

use crate::common::{Reason, Res, no_window};
use index::Index;
pub use keys::*;
pub use own::*;
pub use points::*;
pub use remote::github_repo;
use std::{
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};
pub use work::*;

/// Git may look for them in the folder, where an agent could write one that nobody allowed.
const NO_HOOKS: [&str; 4] = ["-c", "core.hooksPath=/dev/null", "-c", "core.fsmonitor=false"];

fn command(folder: &Path) -> Command {
    let mut c = Command::new("git");
    no_window(&mut c)
        .args(["-c", "core.quotepath=off", "-c", "core.longpaths=true"])
        .args(NO_HOOKS)
        // Only looking must not take the lock that a git of the person may want.
        .arg("--no-optional-locks")
        .current_dir(folder);
    c
}

fn call(folder: &Path, args: &[&str]) -> Res<Output> {
    command(folder).args(args).output().map_err(|e| Reason::GitMissing.with(e))
}

/// The same, telling it something too long for a command line.
fn tell(mut c: Command, text: &str) -> Res<Output> {
    let failed = |e: std::io::Error| Reason::GitMissing.with(e);
    let mut child = c
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(failed)?;
    if let Some(mut input) = child.stdin.take() {
        // If it has already closed, what it says next is the reason.
        let _ = input.write_all(text.as_bytes());
    }
    child.wait_with_output().map_err(failed)
}

fn output(folder: &Path, args: &[&str]) -> Res<Vec<u8>> {
    said(call(folder, args)?)
}

fn said(s: Output) -> Res<Vec<u8>> {
    if s.status.success() {
        Ok(s.stdout)
    } else {
        Err(Reason::GitFailed.with(String::from_utf8_lossy(&s.stderr).trim()))
    }
}

fn git(folder: &Path, args: &[&str]) -> Res<String> {
    output(folder, args).map(|s| String::from_utf8_lossy(&s).into_owned())
}

/// The same, without the end of its line: a commit, a branch or a path.
fn ask(folder: &Path, args: &[&str]) -> Res<String> {
    git(folder, args).map(|said| said.trim().to_owned())
}

/// "2.56.0.windows.1"
pub fn version() -> Res<String> {
    let said = ask(&std::env::temp_dir(), &["--version"])?;
    Ok(said.trim_start_matches("git version ").to_owned())
}

/// The root of the repo that holds the folder.
pub fn root(folder: &Path) -> Res<String> {
    let top = ask(folder, &["rev-parse", "--show-toplevel"]).map_err(|_| Reason::NotARepo)?;
    git(folder, &["rev-parse", "--verify", "HEAD"]).map_err(|_| Reason::RepoWithoutCommits)?;
    Ok(top)
}

/// The commit that a folder is on. Nothing: its branch has none yet.
pub fn head(folder: &Path) -> Option<String> {
    ask(folder, &["rev-parse", "--verify", "--quiet", "HEAD"]).ok()
}

/// The branch that the person has open. Nothing: none, as when they look at an old commit.
pub fn current_branch(folder: &Path) -> Option<String> {
    ask(folder, &["symbolic-ref", "--quiet", "--short", "HEAD"]).ok()
}

/// Whether the folder is a working tree of its own: in any other, git would use the one around it.
pub fn is_worktree(folder: &Path) -> bool {
    let real = |p: &Path| p.canonicalize().ok();
    let top = ask(folder, &["rev-parse", "--show-toplevel"]).ok();
    top.and_then(|top| real(Path::new(&top))).is_some_and(|top| real(folder) == Some(top))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::TestFolder;
    use std::fs;

    #[test]
    fn looking_at_a_folder_runs_no_program_that_its_settings_name() {
        let folder = TestFolder::new();
        git(&folder, &["init", "-q"]).unwrap();
        fs::write(folder.join("a.txt"), "one").unwrap();
        // As an agent could leave it. Git opens it with its own shell, also on Windows.
        git(&folder, &["config", "core.fsmonitor", "touch ran.txt; false"]).unwrap();
        Now::of(&folder).unwrap();
        assert!(!folder.join("ran.txt").exists());
    }
}
