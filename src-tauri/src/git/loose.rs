//! What git does not keep and goes with a copy: the keys, and what an AI is told only on this PC.

use super::{git, index::Index, keys_in, work};
use crate::common::{Reason, Res, copy_whole};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fs, path::Path};

/// Where an AI reads what it is told and what it can do. Without it, it would ask for less.
const OF_AN_AI: [&str; 3] = [".claude", ".codex", "CLAUDE.local.md"];

/// Inside of those: other folders of the same project, and a git.
const NOT_OF_IT: [&str; 2] = ["worktrees", ".git"];

/// With more than these, it is not only what an AI is told.
const MOST: usize = 2000;

/// A file, and the name that git would give to what it says.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Loose {
    pub path: String,
    pub version: String,
    /// How it was in the copy when somebody else had changed it too. Empty: nobody had.
    #[serde(default)]
    pub mine: String,
}

/// Those that there are, by their path in the folder. `tree`: what git has of it.
pub fn loose_in(folder: &Path, tree: &str) -> Res<Vec<String>> {
    let kept = git(
        folder,
        &[&["ls-tree", "-r", "--name-only", "-z", tree, "--"], &OF_AN_AI[..]].concat(),
    )?;
    let kept: HashSet<&str> = kept.split('\0').collect();
    let mut found = Vec::new();
    for name in OF_AN_AI {
        files_in(folder, name, &mut found);
    }
    found.retain(|path| !kept.contains(path.as_str()));
    let known: HashSet<String> = found.iter().cloned().collect();
    found.extend(keys_in(folder)?.into_iter().filter(|path| !known.contains(path)));
    if found.len() > MOST {
        return Err(Reason::TaskNotPrepared.with("There are too many files that git ignores"));
    }
    Ok(found)
}

/// Never through a link: what it leads to is not of the folder.
fn files_in(folder: &Path, path: &str, found: &mut Vec<String>) {
    let Ok(about) = folder.join(path).symlink_metadata() else { return };
    if about.is_file() {
        found.push(path.to_owned());
    } else if about.is_dir() && found.len() <= MOST {
        for x in fs::read_dir(folder.join(path)).into_iter().flatten().flatten() {
            let name = x.file_name().to_string_lossy().into_owned();
            if !NOT_OF_IT.contains(&name.as_str()) {
                files_in(folder, &format!("{path}/{name}"), found);
            }
        }
    }
}

/// A file of the folder itself: neither of its git, nor out of it by a link or a step back.
fn is_of_it(folder: &Path, path: &str) -> bool {
    let is_plain =
        |part: &str| !matches!(part, "" | "." | "..") && !part.eq_ignore_ascii_case(".git");
    let is_real = |p: &Path| folder.join(p).symlink_metadata().is_ok_and(|m| m.is_dir());
    path.split('/').all(is_plain)
        && work::is_file(folder, path)
        && Path::new(path).ancestors().skip(1).all(is_real)
}

/// Of some files, those that are there and that git does not have in `tree`.
pub fn not_kept(folder: &Path, tree: &str, paths: Vec<String>) -> Res<Vec<String>> {
    // First: git refuses all of them for one that is out of it.
    let mut left: Vec<_> = paths.into_iter().filter(|p| is_of_it(folder, p)).collect();
    let mut kept = HashSet::new();
    for some in left.chunks(50) {
        let how = ["--literal-pathspecs", "ls-tree", "-r", "--name-only", "-z", tree, "--"];
        let some: Vec<_> = some.iter().map(String::as_str).collect();
        let names = git(folder, &[&how[..], &some].concat())?;
        kept.extend(names.split('\0').map(str::to_owned));
    }
    left.retain(|p| !kept.contains(p));
    Ok(left)
}

/// Each one as it is now. One that is not there has no version.
pub fn as_they_are(folder: &Path, paths: &[String]) -> Vec<Loose> {
    let (there, gone): (Vec<_>, Vec<_>) =
        paths.iter().map(String::as_str).partition(|p| work::is_file(folder, p));
    let names = there.chunks(50).flat_map(|some| work::versions(folder, some));
    let one = |path: &str, version| Loose { path: path.to_owned(), version, mine: String::new() };
    let mut all: Vec<_> = there.iter().zip(names).map(|(path, name)| one(path, name)).collect();
    all.extend(gone.into_iter().map(|path| one(path, String::new())));
    all
}

/// What is new in a folder and git leaves out: a file too heavy, or "web/" with a git of its own.
pub fn left_out(folder: &Path) -> Res<Vec<String>> {
    Index::left_out(folder)
}

/// One of those in another folder. It can be done again on top of what it left halfway.
pub fn put_left_out(from: &Path, to: &Path, path: &str) -> Res<()> {
    match path.strip_suffix('/') {
        Some(inside) => copy_whole(from, to, inside, || true)
            .map_err(|e| Reason::FileNotSaved.with(format!("{path}: {e}"))),
        None => put_loose(from, to, &[path.to_owned()]),
    }
}

/// The same files in another folder.
pub fn put_loose(from: &Path, to: &Path, paths: &[String]) -> Res<()> {
    for path in paths {
        let there = to.join(path);
        let made = there.parent().map_or(Ok(()), fs::create_dir_all);
        made.and_then(|()| fs::copy(from.join(path), &there).map(drop))
            .map_err(|e| Reason::FileNotSaved.with(format!("{path}: {e}")))?;
    }
    Ok(())
}
