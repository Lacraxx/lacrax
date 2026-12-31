//! The files of a folder as they were at one moment, and going back to them. No branch moves.

use super::{Before, Index, git, own, said, tell, work};
use crate::common::{Reason, Res};
use std::{fs, path::Path};

/// Out of the branches and of the history: nobody sees them, and git does not clean them up.
pub(super) const POINTS: &str = "refs/lacrax";

/// The name that git gives to having no files.
pub(super) const NOTHING: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// What going to a point does to the files that are there now.
#[derive(Debug, Default, PartialEq)]
pub struct Way {
    /// They were not there then.
    pub gone: Vec<String>,
    /// They are again as they were.
    pub back: Vec<String>,
}

/// The files of a folder as they are now, looked at apart: what is ready in it stays the same.
pub struct Now<'a> {
    folder: &'a Path,
    index: Index<'a>,
    /// All of them, in one name.
    pub tree: String,
}

impl<'a> Now<'a> {
    pub fn of(folder: &'a Path) -> Res<Self> {
        let index = Index::apart(folder)?;
        index.add_all()?;
        // The agent may be in a branch that has no commits yet.
        index.leave_keys_out("HEAD").or_else(|_| index.leave_keys_out(NOTHING))?;
        let tree = index.ask(&["write-tree"])?;
        index.keep();
        Ok(Self { folder, index, tree })
    }

    /// The same files, but for these, which are as they were.
    pub fn with(&self, files: &[Before]) -> Res<String> {
        let index = Index::empty(self.folder)?;
        index.ask(&["read-tree", &self.tree])?;
        index.put(files)?;
        index.ask(&["write-tree"])
    }

    /// With those that git does not look at now: the point would write over them.
    pub fn covering(mut self, point: &str) -> Res<Self> {
        let Way { gone, back } = way(self.folder, &self.tree, point)?;
        let is_there = |p: &&String| self.folder.join(p).symlink_metadata().is_ok();
        let known = self.index.ask(&["ls-files", "-z"])?;
        let known: std::collections::HashSet<&str> = known.split('\0').collect();
        let hidden: Vec<&String> =
            back.iter().filter(|p| !known.contains(p.as_str())).filter(is_there).collect();
        for some in hidden.chunks(50) {
            let mut add = vec!["add", "--force", "--"];
            add.extend(some.iter().map(|p| p.as_str()));
            self.index.ask(&add)?;
        }
        self.index.look_at_hidden(&gone.iter().chain(&back).collect::<Vec<_>>())?;
        self.tree = self.index.ask(&["write-tree"])?;
        Ok(self)
    }

    /// The files go to that point, all of them or none.
    pub fn go_to(self, point: &str) -> Res<()> {
        let way = self.write(point)?;
        // What was ready for a commit of these files is of the ones that went away: only of these.
        let moved: Vec<&str> = way.gone.iter().chain(&way.back).map(String::as_str).collect();
        for some in moved.chunks(50) {
            let _ = Index::of_the_person(self.folder).unready(some);
        }
        let _ = git(self.folder, &["update-index", "-q", "--refresh"]);
        Ok(())
    }

    /// The same with somebody at work there: what is ready for a commit is not even looked at.
    pub fn bring(self, point: &str) -> Res<()> {
        self.write(point).map(drop)
    }

    fn write(&self, point: &str) -> Res<Way> {
        let way = way(self.folder, &self.tree, point)?;
        let Err(e) = self.index.ask(&["read-tree", "-m", "-u", &self.tree, point]) else {
            return Ok(way);
        };
        // Something had a file open: git leaves those it had already written.
        let left = self.undo(point).err().map_or(String::new(), |e| format!(" {}", e.detail));
        let held = way.gone.iter().chain(&way.back).find(|p| e.detail.contains(p.as_str()));
        let is_held = left.is_empty() && e.detail.contains("unable to");
        Err(match held.filter(|_| is_held) {
            Some(path) => Reason::FileInUse.with(path),
            None => Reason::NotGoneBack.with(format!("{}{left}", e.detail)),
        })
    }

    /// Takes back what git wrote before it failed, and only that: somebody may be at work here.
    fn undo(&self, point: &str) -> Res<()> {
        let steps = own::between(self.folder, &self.tree, point)?;
        let (mut back, mut new) = (Vec::new(), Vec::new());
        for some in steps.chunks(50) {
            let paths: Vec<_> = some.iter().map(|s| s.before.path.as_str()).collect();
            let there: Vec<_> =
                paths.iter().copied().filter(|p| work::is_file(self.folder, p)).collect();
            let names = work::versions(self.folder, &there);
            for step in some {
                let path = step.before.path.as_str();
                let at = there.iter().position(|p| *p == path);
                let now = at.and_then(|i| names.get(i)).map_or("", String::as_str);
                if now != step.after {
                    continue;
                }
                if step.before.version.is_empty() { new.push(path) } else { back.push(path) }
            }
        }
        for path in new {
            fs::remove_file(self.folder.join(path)).map_err(|e| Reason::FileNotSaved.with(e))?;
        }
        let put = ["checkout-index", "--force", "-z", "--stdin"];
        let back: String = back.iter().map(|path| format!("{path}\0")).collect();
        said(tell(self.index.command(&put), &back)?).map(drop)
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

/// From now on git does not clean it up: `name` is the task, and what it is of.
pub fn keep(folder: &Path, name: [&str; 2], point: &str) -> Res<()> {
    git(folder, &["update-ref", &format!("{POINTS}/{}", name.join("/")), point]).map(drop)
}

pub fn forget(folder: &Path, name: [&str; 2]) -> Res<()> {
    git(folder, &["update-ref", "-d", &format!("{POINTS}/{}", name.join("/"))]).map(drop)
}

/// All those of a task.
pub fn forget_all(folder: &Path, task: &str) -> Res<()> {
    let all = git(folder, &["for-each-ref", "--format=%(refname)", &format!("{POINTS}/{task}/")])?;
    all.lines().try_for_each(|name| git(folder, &["update-ref", "-d", name]).map(drop))
}

#[cfg(test)]
mod tests;
