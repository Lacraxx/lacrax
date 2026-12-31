//! The folder where an agent works, through the machine's own `git` and nothing else.

mod apart;
mod copy;
mod index;
mod join;
mod keys;
mod loose;
mod own;
mod points;
mod remote;
mod work;

use crate::common::{Problem, Reason, Res, no_window};
pub use apart::{beside, forget_copy, get_ready, is_too_wide, remember, remember_copy, tidy};
pub use copy::*;
use index::Index;
pub use join::*;
pub use keys::*;
pub use loose::*;
pub use own::*;
pub use points::*;
pub use remote::github_repo;
#[cfg(windows)]
use std::path::PathBuf;
use std::{
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};
pub use work::*;

/// Git may look for them in the folder, where an agent could write one that nobody allowed.
const NO_HOOKS: [&str; 4] = ["-c", "core.hooksPath=/dev/null", "-c", "core.fsmonitor=false"];

/// In the git that knows this folder, which may be one that Lacrax has apart.
fn command(folder: &Path) -> Command {
    let mut c = plain(folder);
    if let Some(apart) = apart::of(folder) {
        c.env("GIT_DIR", apart.git).env("GIT_WORK_TREE", folder);
        c.env("GIT_INDEX_FILE", apart.index);
    }
    c
}

fn plain(folder: &Path) -> Command {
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
    command(folder).args(args).output().map_err(|e| not_opened(folder, &e))
}

/// Without the folder where it would open, the system also says that it did not find it.
fn not_opened(folder: &Path, e: &std::io::Error) -> Problem {
    if folder.is_dir() {
        Reason::GitMissing.with(e)
    } else {
        Reason::FolderGone.with(folder.display())
    }
}

/// What the folder itself says, whatever Lacrax has apart. Always in English, to be read here.
fn alone(folder: &Path, args: &[&str]) -> Res<String> {
    let done = plain(folder).env("LC_ALL", "C").args(args).output();
    let said = said(done.map_err(|e| not_opened(folder, &e))?)?;
    Ok(String::from_utf8_lossy(&said).trim().to_owned())
}

/// What it says where there is no repository.
fn is_none(e: &Problem) -> bool {
    e.reason == Reason::GitFailed && e.detail.contains("not a git repository")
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
        let why = String::from_utf8_lossy(&s.stderr);
        // Windows may end it before it gets to say anything, with no memory left.
        let why = if why.trim().is_empty() { s.status.to_string() } else { why.trim().into() };
        Err(Reason::GitFailed.with(why))
    }
}

fn git(folder: &Path, args: &[&str]) -> Res<String> {
    output(folder, args).map(|s| String::from_utf8_lossy(&s).into_owned())
}

/// The same, without the end of its line: a commit, a branch or a path.
fn ask(folder: &Path, args: &[&str]) -> Res<String> {
    git(folder, args).map(|said| said.trim().to_owned())
}

/// How winget calls it.
pub(crate) const PACKAGE: &str = "Git.Git";

/// Just installed, only what opens from then on has its folder in the PATH: here it is added.
#[cfg(windows)]
fn learn_place() {
    let has_it = |folder: &PathBuf| folder.join("git.exe").is_file();
    let path = std::env::var_os("PATH").unwrap_or_default();
    if std::env::split_paths(&path).any(|folder| has_it(&folder)) {
        return;
    }
    let places = [("LOCALAPPDATA", "Programs/Git/cmd"), ("ProgramFiles", "Git/cmd")];
    let mut places = places.iter().filter_map(|(of, folder)| Some((std::env::var_os(of)?, folder)));
    let found = places.find_map(|(of, folder)| Some(PathBuf::from(of).join(folder)).filter(has_it));
    if let Some(folder) = found {
        crate::common::add_to_path(folder);
    }
}

/// "2.56.0.windows.1"
pub fn version() -> Res<String> {
    #[cfg(windows)]
    learn_place();
    let said = ask(&std::env::temp_dir(), &["--version"])?;
    Ok(said.trim_start_matches("git version ").to_owned())
}

/// The root of the repository that holds the folder or, if none does, the folder.
pub fn root(folder: &Path) -> Res<String> {
    let holder = folder.ancestors().find(|p| p.join(".git").exists());
    let own = |p: &Path| {
        let path = p.to_string_lossy();
        // As git writes it.
        if cfg!(windows) { path.replace('\\', "/") } else { path.into_owned() }
    };
    match alone(folder, &["rev-parse", "--show-toplevel"]) {
        Ok(top) => Ok(top),
        Err(e) if e.reason == Reason::GitMissing => Ok(own(holder.unwrap_or(folder))),
        Err(e) if is_none(&e) => Ok(own(folder)),
        // One that git refuses is told: what is in it would not be seen.
        Err(e) => Err(e),
    }
}

/// The commit that a folder is on. Nothing: its branch has none yet.
pub fn head(folder: &Path) -> Option<String> {
    ask(folder, &["rev-parse", "--verify", "--quiet", "HEAD"]).ok()
}

/// The branch that the person has open. Nothing: none, as when they look at an old commit.
pub fn current_branch(folder: &Path) -> Option<String> {
    if apart::of(folder).is_some() {
        return None;
    }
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
