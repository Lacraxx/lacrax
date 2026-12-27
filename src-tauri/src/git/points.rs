//! The files of a copy as they were at one moment, and going back to them. No branch moves.

use super::{Index, ask, git};
use crate::common::{Reason, Res};
use std::{fs, path::Path};

/// Out of the branches and of the history: nobody sees them, and git does not clean them up.
const POINTS: &str = "refs/lacrax";

/// What going to a point does to the files that are there now.
#[derive(Debug, Default, PartialEq)]
pub struct Way {
    /// They were not there then.
    pub gone: Vec<String>,
    /// They are again as they were.
    pub back: Vec<String>,
}

/// The files of a copy as they are now, looked at apart: what git has ready in it stays the same.
pub struct Now<'a> {
    copy: &'a Path,
    index: Index<'a>,
    /// All of them, in one name.
    pub tree: String,
}

impl<'a> Now<'a> {
    pub fn of(repo: &Path, copy: &'a Path, branch: &str) -> Res<Self> {
        let index = Index::apart(copy)?;
        index.add_all()?;
        // The agent may be in a branch that has no commits yet.
        index
            .leave_keys_out(repo, "HEAD")
            .or_else(|_| index.leave_keys_out(repo, &format!("refs/heads/{branch}")))?;
        let tree = index.ask(&["write-tree"])?;
        Ok(Self { copy, index, tree })
    }

    /// With those that git ignores now and did not then: the point would write over them.
    pub fn covering(mut self, point: &str) -> Res<Self> {
        let back = way(self.copy, &self.tree, point)?.back;
        let is_there = |p: &&String| self.copy.join(p).symlink_metadata().is_ok();
        let known = self.index.ask(&["ls-files", "-z"])?;
        let known: std::collections::HashSet<&str> = known.split('\0').collect();
        let hidden: Vec<&String> =
            back.iter().filter(|p| !known.contains(p.as_str())).filter(is_there).collect();
        for some in hidden.chunks(50) {
            let mut add = vec!["add", "--force", "--"];
            add.extend(some.iter().map(|p| p.as_str()));
            self.index.ask(&add)?;
        }
        if !hidden.is_empty() {
            self.tree = self.index.ask(&["write-tree"])?;
        }
        Ok(self)
    }

    /// The files go to that point, all of them or none.
    pub fn go_to(self, point: &str) -> Res<()> {
        let way = way(self.copy, &self.tree, point)?;
        let was: Vec<&String> = way.back.iter().filter(|p| !self.copy.join(p).exists()).collect();
        if let Err(e) = self.index.ask(&["read-tree", "-m", "-u", &self.tree, point]) {
            // Something had a file open: git leaves those it had already written.
            for new in was {
                let _ = fs::remove_file(self.copy.join(new));
            }
            let undone = self.index.ask(&["checkout-index", "--force", "--all"]);
            let left = undone.err().map_or(String::new(), |e| format!(" {}", e.detail));
            let held = way.gone.iter().chain(&way.back).find(|p| e.detail.contains(p.as_str()));
            let is_held = left.is_empty() && e.detail.contains("unable to");
            return Err(match held.filter(|_| is_held) {
                Some(path) => Reason::FileInUse.with(path),
                None => Reason::NotGoneBack.with(format!("{}{left}", e.detail)),
            });
        }
        // What was ready for a commit is of the files that went away. Without it nothing is lost.
        let _ = git(self.copy, &["read-tree", "HEAD"]);
        let _ = git(self.copy, &["update-index", "-q", "--refresh"]);
        Ok(())
    }
}

/// From some files to others, both by their name.
pub fn way(folder: &Path, now: &str, point: &str) -> Res<Way> {
    let all = git(folder, &["diff", "--name-status", "--no-renames", "-z", now, point])?;
    let (mut parts, mut way) = (all.split('\0'), Way::default());
    while let (Some(how), Some(path)) = (parts.next(), parts.next()) {
        let list = if how == "D" { &mut way.gone } else { &mut way.back };
        list.push(path.to_owned());
    }
    Ok(way)
}

/// The files that were there then and are not the same now. What is new since then is not one.
pub fn moved(folder: &Path, then: &str, now: &str) -> Res<Vec<String>> {
    let how = ["diff", "--name-only", "--no-renames", "--diff-filter=a", "-z", then, now];
    Ok(git(folder, &how)?.split('\0').filter(|p| !p.is_empty()).map(str::to_owned).collect())
}

/// The files of a branch whose copy is gone.
pub fn tree_of(repo: &Path, branch: &str) -> Res<String> {
    ask(repo, &["rev-parse", &format!("refs/heads/{branch}^{{tree}}")])
}

/// From now on git does not clean it up: `name` is the task, and what it is of.
pub fn keep(repo: &Path, name: [&str; 2], point: &str) -> Res<()> {
    git(repo, &["update-ref", &format!("{POINTS}/{}", name.join("/")), point]).map(drop)
}

pub fn forget(repo: &Path, name: [&str; 2]) -> Res<()> {
    git(repo, &["update-ref", "-d", &format!("{POINTS}/{}", name.join("/"))]).map(drop)
}

/// All those of a task.
pub fn forget_all(repo: &Path, task: &str) -> Res<()> {
    let all = git(repo, &["for-each-ref", "--format=%(refname)", &format!("{POINTS}/{task}/")])?;
    all.lines().try_for_each(|name| git(repo, &["update-ref", "-d", name]).map(drop))
}

#[cfg(test)]
mod tests;
