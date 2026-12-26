//! Brings the work of a task to the folder of the person, who reads it before making the commit.

use super::{call, git, open_in, same_folder};
use crate::common::{Reason, Res};
use serde::Serialize;
use std::{collections::HashSet, fs, path::Path};

/// How a branch fits in the folder of the person, as both are now.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum Fit {
    Ready,
    /// All it has is already in the last commit.
    Merged,
    /// It is in the folder, waiting for the person to make the commit.
    Placed,
    /// Both changed the same lines.
    Clash,
    /// The person has changes with no commit.
    Changed,
    /// It would write over files of the person that git does not watch.
    InTheWay,
    NoBranch,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct MergeCheck {
    pub fit: Fit,
    /// The branch that the person has open.
    pub into: String,
    /// Those that stop it.
    pub files: Vec<String>,
}

/// The branch open in a folder, if there is one.
pub fn current_branch(folder: &Path) -> Option<String> {
    let name = git(folder, &["symbolic-ref", "--quiet", "--short", "HEAD"]).ok()?;
    Some(name.trim().to_owned())
}

pub fn check_merge(repo: &Path, branch: &str) -> Res<MergeCheck> {
    look(repo, branch).map(|(check, _)| check)
}

/// Leaves the changes in the folder, ready for a commit that only the person makes.
pub fn merge(repo: &Path, branch: &str, into: &str) -> Res<()> {
    // Again, since the person goes on working: what they saw may no longer be so.
    let (check, trees) = look(repo, branch)?;
    let files = || check.files.join(", ");
    match check.fit {
        Fit::NoBranch => return Err(Reason::NoBranchOpen.into()),
        _ if check.into != into => return Err(Reason::OtherBranchOpen.with(check.into)),
        Fit::Merged | Fit::Placed => return Ok(()),
        Fit::Clash => return Err(Reason::MergeClash.with(files())),
        Fit::Changed => return Err(Reason::FolderChanged.with(files())),
        Fit::InTheWay => return Err(Reason::FilesInTheWay.with(files())),
        Fit::Ready => {}
    }
    // Not "git merge", which would write over what git ignores, with nothing said.
    let done = git(repo, &["read-tree", "-m", "-u", &trees.before, &trees.after]);
    done.map(drop).map_err(|e| {
        // Something had a file open: git leaves those it had already written.
        let left = undo(repo, &trees).err().map_or(String::new(), |e| format!(" {}", e.detail));
        Reason::MergeFailed.with(format!("{}{left}", e.detail))
    })
}

/// Takes back what a merge wrote before it failed, and only that: the rest is of the person.
fn undo(repo: &Path, trees: &Trees) -> Res<()> {
    let all = git(repo, &["diff-tree", "-r", "--no-renames", "-z", &trees.before, &trees.after])?;
    let mut parts = all.split('\0');
    let (mut written, mut back, mut new) = (vec![], vec![], vec![]);
    while let (Some(about), Some(path)) = (parts.next(), parts.next()) {
        // ":100644 100644 <before> <after> M"
        let about: Vec<&str> = about.split(' ').collect();
        let (Some(after), Some(kind)) = (about.get(3), about.get(4)) else { continue };
        match (repo.join(path).symlink_metadata().is_ok(), *kind) {
            (false, "D") => back.push(path),
            (true, "A" | "M" | "T") => written.push((path, *after, *kind == "A")),
            _ => {}
        }
    }
    // As long as the command line of Windows takes.
    for some in written.chunks(50) {
        let mut ask = vec!["hash-object", "--"];
        ask.extend(some.iter().map(|(path, ..)| *path));
        let now = git(repo, &ask)?;
        for ((path, after, is_new), now) in some.iter().zip(now.lines()) {
            match (now == *after, is_new) {
                (true, true) => new.push(*path),
                (true, false) => back.push(*path),
                _ => {}
            }
        }
    }
    for path in new {
        fs::remove_file(repo.join(path)).map_err(|e| Reason::FileNotSaved.with(e))?;
    }
    for some in back.chunks(50) {
        let mut ask = vec!["checkout-index", "--force", "--index", "--"];
        ask.extend(some);
        git(repo, &ask)?;
    }
    Ok(())
}

#[derive(Default)]
struct Trees {
    before: String,
    after: String,
}

fn look(repo: &Path, branch: &str) -> Res<(MergeCheck, Trees)> {
    let found = |fit, into: &str, files| MergeCheck { fit, into: into.to_owned(), files };
    let Some(into) = current_branch(repo) else {
        return Ok((found(Fit::NoBranch, "", vec![]), Trees::default()));
    };
    let tip = format!("refs/heads/{branch}");
    if git(repo, &["rev-parse", "--verify", "--quiet", &tip]).is_err() {
        return Err(Reason::BranchMissing.with(branch));
    }
    let tree = |of: &str| git(repo, &["rev-parse", of]).map(|s| s.trim().to_owned());
    let before = tree("HEAD^{tree}")?;
    // It only writes objects: neither the folder nor a branch.
    let args = ["merge-tree", "--write-tree", "--no-messages", "--name-only", "-z", "HEAD", &tip];
    let merged = call(repo, &args)?;
    let text = String::from_utf8_lossy(&merged.stdout).into_owned();
    let mut parts = text.split('\0').filter(|p| !p.is_empty()).map(str::to_owned);
    let after = parts.next().unwrap_or_default();
    match merged.status.code() {
        Some(0) => {}
        Some(1) => return Ok((found(Fit::Clash, &into, parts.collect()), Trees::default())),
        Some(129) => return Err(Reason::GitTooOld.into()),
        _ => return Err(Reason::GitFailed.with(String::from_utf8_lossy(&merged.stderr).trim())),
    }
    let is_placed = || git(repo, &["diff-index", "--cached", "--quiet", &after, "--"]).is_ok();
    let (fit, files) = if after == before {
        (Fit::Merged, vec![])
    } else if is_placed() {
        (Fit::Placed, vec![])
    } else {
        let changed = changed_files(repo)?;
        let in_the_way =
            if changed.is_empty() { in_the_way(repo, &before, &after)? } else { vec![] };
        if !changed.is_empty() {
            (Fit::Changed, changed)
        } else if !in_the_way.is_empty() {
            (Fit::InTheWay, in_the_way)
        } else {
            (Fit::Ready, vec![])
        }
    };
    Ok((found(fit, &into, files), Trees { before, after }))
}

fn changed_files(repo: &Path) -> Res<Vec<String>> {
    let all = git(repo, &["status", "--porcelain", "--no-renames", "--untracked-files=no", "-z"])?;
    Ok(all.split('\0').filter_map(|l| l.get(3..)).map(str::to_owned).collect())
}

/// Those that git was told not to look at: it would write over them, and shows none as changed.
fn hidden(repo: &Path, before: &str, after: &str) -> Res<Vec<String>> {
    let all = git(repo, &["ls-files", "-v", "-z"])?;
    // "H" is a normal one. In small letters, or with an "S", it is not looked at.
    let is_hidden = |l: &&str| l.starts_with(|c: char| c.is_ascii_lowercase() || c == 'S');
    let hidden: HashSet<&str> =
        all.split('\0').filter(is_hidden).filter_map(|l| l.get(2..)).collect();
    if hidden.is_empty() {
        return Ok(vec![]);
    }
    let touched = git(repo, &["diff", "--name-only", "--no-renames", "-z", before, after])?;
    let is_there = |p: &&str| hidden.contains(p) && repo.join(p).symlink_metadata().is_ok();
    Ok(touched.split('\0').filter(is_there).map(str::to_owned).collect())
}

/// Git refuses to write over a file it does not know, but not over one it was told to ignore.
fn in_the_way(repo: &Path, before: &str, after: &str) -> Res<Vec<String>> {
    let new = ["diff", "--name-only", "--no-renames", "--diff-filter=A", "-z", before, after];
    let known = git(repo, &["ls-files", "-z"])?;
    // Windows does not tell a file from the same one in capitals.
    let known: HashSet<String> = known.split('\0').map(str::to_lowercase).collect();
    let is_in_the_way = |path: &&str| {
        let steps = path.match_indices('/').map(|(i, _)| &path[..i]).chain([*path]);
        // The first one that is not a folder on the way to it, or whatever is in its place.
        steps.into_iter().any(|step| {
            let there = repo.join(step).symlink_metadata();
            there.is_ok_and(|m| step == *path || !m.is_dir())
                && !known.contains(&step.to_lowercase())
        })
    };
    let new = git(repo, &new)?;
    let new = new.split('\0').filter(|p| !p.is_empty()).filter(is_in_the_way);
    let mut all: Vec<String> = new.map(str::to_owned).collect();
    all.extend(hidden(repo, before, after)?);
    Ok(all)
}

/// Where the work of the agent starts, once it has brought to its branch what others did.
pub fn moved_base(repo: &Path, copy: &Path, base: &str, started_from: &str) -> String {
    let ask = |folder: &Path, args: &[&str]| git(folder, args).ok().map(|s| s.trim().to_owned());
    let mut base = base.to_owned();
    let from = format!("refs/heads/{started_from}");
    for other in [ask(repo, &["rev-parse", "HEAD"]), Some(from)].into_iter().flatten() {
        let Some(shared) = ask(copy, &["merge-base", "HEAD", &other]) else { continue };
        // Never back: the person may have an older branch open.
        if shared != base && ask(copy, &["merge-base", "--is-ancestor", &base, &shared]).is_some() {
            base = shared;
        }
    }
    base
}

/// Whether somebody has the branch open outside the copy of its task.
pub fn open_elsewhere(repo: &Path, branch: &str, copy: &Path) -> Res<Option<String>> {
    Ok(open_in(repo, branch)?.filter(|f| !same_folder(Path::new(f), copy)))
}

/// Also while its copy has it open, which "git branch -D" would refuse.
pub fn delete_branch(repo: &Path, branch: &str) -> Res<()> {
    if !super::branch_exists(repo, branch) {
        return Ok(());
    }
    git(repo, &["update-ref", "-d", &format!("refs/heads/{branch}")]).map(drop)
}

#[cfg(test)]
mod tests;
