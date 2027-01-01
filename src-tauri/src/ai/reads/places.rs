//! Where a command can read without asking: the folder of its task, and what it was given.

use super::commands::Takes;
use crate::common::relative_path;
use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};

/// Another computer, with any mix of the two bars that Windows takes.
fn is_network(path: &str) -> bool {
    path.len() > 1 && path.bytes().take(2).all(|b| matches!(b, b'\\' | b'/'))
}

/// Another computer, `env:` or `cert:`, or the folder of the person, that PowerShell opens.
fn is_odd(path: &str) -> bool {
    let bytes = path.as_bytes();
    let has_drive = bytes.len() > 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    let rest = if has_drive { &path[2..] } else { path };
    let is_other = rest.contains(':') || path.starts_with('~') || is_network(path);
    path.is_empty() || is_other || (has_drive && !rest.starts_with(['\\', '/']))
}

/// Whether a path stays in the folder, also when a link on its way leads somewhere else.
pub(crate) fn is_inside(folder: &Path, from: &Path, path: &str) -> bool {
    // Before the disk is touched: only looking for another computer already says who asks.
    if is_odd(path) || is_network(&from.to_string_lossy()) {
        return false;
    }
    let mut whole = PathBuf::new();
    for part in from.join(path).components() {
        match part {
            Component::ParentDir if !whole.pop() => return false,
            Component::ParentDir | Component::CurDir => {}
            part => whole.push(part),
        }
    }
    let has_pattern = |p: &Path| p.to_string_lossy().contains(['*', '?']);
    if whole.file_name().is_some_and(|n| has_pattern(Path::new(n))) {
        whole.pop();
    }
    if has_pattern(&whole) {
        return false;
    }
    // What does not exist is as safe as the nearest folder that does.
    let real = whole.ancestors().find_map(|p| p.canonicalize().ok());
    real.zip(folder.canonicalize().ok()).is_some_and(|(real, own)| real.starts_with(own))
}

/// Where a task can look, left on disk for the program that answers for it while it works.
#[derive(Serialize, Deserialize)]
pub(crate) struct Place {
    pub folder: PathBuf,
    pub given: Vec<PathBuf>,
}

impl Place {
    /// `given` keep their real names of now: later, a link could lead somewhere else.
    pub(crate) fn new<'a>(folder: &Path, given: impl Iterator<Item = &'a PathBuf>) -> Self {
        let given = given.filter_map(|p| p.canonicalize().ok()).collect();
        Self { folder: folder.to_owned(), given }
    }
}

/// What a task can read without asking: its own folder, and those it was given.
pub(crate) struct Reach<'a> {
    pub folder: &'a Path,
    /// The skills of its agent, and what the person attached. By their real names at the start.
    pub given: &'a [PathBuf],
    /// Where the command would run.
    pub from: &'a Path,
}

impl Reach<'_> {
    pub(super) fn has(&self, takes: Takes, path: &str) -> bool {
        // Never for git: given a file that is not of the folder, it looks at other repositories.
        let given = self.given.iter().filter(|_| takes == Takes::Path);
        // Changed for a link, what it leads to is not what the person gave it.
        let given = given.filter(|s| s.canonicalize().is_ok_and(|real| real == **s));
        // PowerShell takes "[" as a pattern, which could be hiding a link.
        !path.contains('[')
            && std::iter::once(self.folder)
                .chain(given.map(PathBuf::as_path))
                .any(|folder| is_inside(folder, self.from, path))
    }
}

/// How a file of the folder is called in it. Nothing for one that is not of it.
pub(super) fn name_inside(folder: &str, from: &str, path: &str) -> Option<String> {
    if path.contains('[') || is_odd(path) {
        return None;
    }
    let plain = |p: &str| p.replace('\\', "/");
    let path = plain(path);
    let is_whole = path.starts_with('/') || path.contains(':');
    let whole = if is_whole { path } else { format!("{}/{path}", plain(from)) };
    let mut parts = Vec::new();
    for (i, part) in whole.split('/').enumerate() {
        match part {
            ".." => drop(parts.pop()),
            "" | "." if i > 0 => {}
            part => parts.push(part),
        }
    }
    let whole = parts.join("/");
    Some(relative_path(folder, &whole)).filter(|name| *name != whole)
}
