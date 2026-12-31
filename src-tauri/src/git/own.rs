//! What in the folder of the person is of an agent: which files it changed, and how they were.

use super::{NOTHING, ask, git, index::Index};
use crate::common::Res;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::Path};

/// A file as it was before an agent changed it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Before {
    pub path: String,
    pub mode: String,
    /// The name that git gave to what it said. Empty: it was not there.
    pub version: String,
}

/// The work of a task: its files, and how all of them were before it, in one name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Own {
    pub base: String,
    pub files: Vec<String>,
}

impl Own {
    pub fn of(folder: &Path, before: &[Before]) -> Res<Self> {
        let index = Index::empty(folder)?;
        index.put(before)?;
        let files: Vec<_> = before.iter().map(|b| b.path.clone()).collect();
        // With none, git is not asked: a chat, or a task with nothing done.
        let base = if files.is_empty() { NOTHING.into() } else { index.ask(&["write-tree"])? };
        Ok(Self { base, files })
    }
}

/// The first time that each file changed is how it was before all of it.
pub fn first_of(all: impl IntoIterator<Item = Before>) -> Vec<Before> {
    let mut known = std::collections::HashSet::new();
    all.into_iter().filter(|b| known.insert(b.path.clone())).collect()
}

/// A file in two moments: how it was, and the name of what it says later.
pub(super) struct Step {
    pub(super) before: Before,
    pub(super) after: String,
}

/// ":100644 100644 1f3a… 9b2c… M" and its path, for each one.
pub(super) fn between(folder: &Path, from: &str, to: &str) -> Res<Vec<Step>> {
    let all = git(folder, &["diff", "--raw", "--no-renames", "--no-abbrev", "-z", from, to])?;
    let mut parts = all.split('\0');
    let mut steps = Vec::new();
    while let (Some(raw), Some(path)) = (parts.next(), parts.next()) {
        let raw: Vec<_> = raw.trim_start_matches(':').split(' ').collect();
        // With nothing but zeros, it is not there. A repository inside is not a file.
        let name = |v: &str| if v.trim_matches('0').is_empty() { "" } else { v }.to_owned();
        if let [was, is, version, after, _] = raw[..]
            && ![was, is].contains(&"160000")
        {
            let before = Before { path: path.into(), mode: was.into(), version: name(version) };
            steps.push(Step { before, after: name(after) });
        }
    }
    Ok(steps)
}

/// The newest commit that came in since `head` and was made before: the work of somebody else.
pub fn brought(folder: &Path, head: &str, since: i64) -> Option<String> {
    let older = format!("--min-age={}", since - 1);
    let newest = |not: &[&str]| {
        let args = [&["rev-list", "-1", "--topo-order", &older, "HEAD"], not].concat();
        ask(folder, &args).ok().filter(|commit| !commit.is_empty())
    };
    let is_behind = || git(folder, &["merge-base", "--is-ancestor", head, "HEAD"]).is_err();
    // In a branch that does not have `head` nothing came in, and the files are others all the same.
    newest(&["--not", head]).or_else(|| is_behind().then(|| newest(&[])).flatten())
}

/// Whether these files, as they were before, are not how those commits left them.
pub fn would_undo(folder: &Path, head: &str, commit: &str, files: &[Before]) -> Res<bool> {
    let theirs = between(folder, head, commit)?;
    let is_undone =
        |b: &Before| theirs.iter().any(|s| s.before.path == b.path && s.after != b.version);
    Ok(files.iter().any(is_undone))
}

/// What changed from one moment to another, but for what came in with the work of others.
pub fn own_between(
    folder: &Path,
    from: &str,
    to: &str,
    came: Option<(&str, &str)>,
) -> Res<Vec<Before>> {
    let came = came.map(|(head, commit)| between(folder, head, commit)).transpose()?;
    let came: HashMap<_, _> =
        came.into_iter().flatten().map(|s| (s.before.path.clone(), s.after)).collect();
    let mut own = Vec::new();
    for Step { before, after } in between(folder, from, to)? {
        match came.get(&before.path) {
            Some(theirs) if *theirs == after => {}
            // On top of what others did, its own begins there.
            Some(theirs) => own.push(Before { version: theirs.clone(), ..before }),
            None => own.push(before),
        }
    }
    Ok(own)
}

#[cfg(test)]
mod tests;
