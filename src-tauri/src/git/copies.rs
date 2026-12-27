//! The copy of a task: made, saved in its branch, taken away and put back.

use super::{ask, branch_exists, git, same_folder};
use crate::common::{Problem, Reason, Res};
use std::{fs, path::Path, thread, time::Duration};

/// Creates the worktree with its branch and returns the commit it starts from.
pub fn create_worktree(repo: &Path, target: &Path, branch: &str) -> Res<String> {
    let base = ask(repo, &["rev-parse", "HEAD"])?;
    // On its own, so that what is undone below is only what was made here.
    git(repo, &["branch", "--no-track", branch, &base])
        .map_err(|e| Reason::WorktreeFailed.with(e.detail))?;
    if let Err(e) = add_worktree(repo, target, branch) {
        let _ = git(repo, &["branch", "-D", branch]);
        return Err(e);
    }
    Ok(base)
}

/// Puts the copy of a closed task back in its place, as its branch says.
pub fn restore_worktree(repo: &Path, target: &Path, branch: &str) -> Res<()> {
    if !branch_exists(repo, branch) {
        return Err(Reason::BranchMissing.with(branch));
    }
    forget_worktree(repo, target);
    if let Some(folder) = open_in(repo, branch)? {
        return Err(Reason::BranchInUse.with(folder));
    }
    add_worktree(repo, target, branch)
}

/// The folder that has this branch checked out.
fn open_in(repo: &Path, branch: &str) -> Res<Option<String>> {
    let all = git(repo, &["worktree", "list", "--porcelain"])?;
    // Each one is a few lines, and its folder is the first.
    let head = format!("branch refs/heads/{branch}");
    let found = all.split("\n\n").find(|w| w.lines().any(|l| l == head));
    let folder = found.and_then(|w| w.lines().next()?.strip_prefix("worktree "));
    Ok(folder.map(str::to_owned))
}

/// Whether somebody has the branch open outside the copy of its task.
pub fn open_elsewhere(repo: &Path, branch: &str, copy: &Path) -> Res<Option<String>> {
    Ok(open_in(repo, branch)?.filter(|f| !same_folder(Path::new(f), copy)))
}

fn add_worktree(repo: &Path, target: &Path, branch: &str) -> Res<()> {
    let failed = |e: Problem| Reason::WorktreeFailed.with(e.detail);
    // Git undoes what it could not finish: anything still there is of somebody else.
    git(repo, &["worktree", "add", &target.to_string_lossy(), branch]).map_err(failed)?;
    bring_env_files(repo, target).map_err(|e| {
        forget_worktree(repo, target);
        failed(e)
    })
}

/// Git also keeps a note of each worktree: with an old one, it refuses to make it again.
fn forget_worktree(repo: &Path, target: &Path) {
    let _ = git(repo, &["worktree", "remove", "--force", &target.to_string_lossy()]);
}

/// Git does not keep them, and an agent without them says that the project has none.
fn bring_env_files(repo: &Path, target: &Path) -> Res<()> {
    // With --directory, a whole ignored folder such as node_modules is not walked.
    let ignored = git(
        repo,
        &["ls-files", "--others", "--ignored", "--exclude-standard", "--directory", "-z"],
    )?;
    for path in ignored.split('\0').filter(|p| is_env(p)) {
        // What git does not ignore there too, the agent could commit.
        if !is_ignored(target, path) {
            continue;
        }
        let copy = target.join(path);
        copy.parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|_| fs::copy(repo.join(path), &copy))
            .map_err(|e| Reason::FileUnreadable.with(format!("{path}: {e}")))?;
    }
    Ok(())
}

pub(super) fn is_env(path: &str) -> bool {
    path.rsplit('/').next().is_some_and(|name| name.starts_with(".env"))
}

pub(super) fn is_ignored(folder: &Path, path: &str) -> bool {
    git(folder, &["check-ignore", "--quiet", "--", path]).is_ok()
}

/// Leaves in the branch what the copy has now. No other branch moves, wherever the agent went.
pub fn save(repo: &Path, copy: &Path, branch: &str, message: &str) -> Res<()> {
    let ask = |args: &[&str]| ask(copy, args);
    // Git names another repository inside without keeping it, or refuses: it stays out.
    let inside: Vec<String> =
        repos_inside(copy)?.iter().map(|p| format!(":(top,exclude,literal){p}")).collect();
    let mut add = vec!["-c", "core.safecrlf=false", "add", "--all", "--", "."];
    add.extend(inside.iter().map(String::as_str));
    ask(&add).or_else(|e| if unlock(copy) { ask(&add) } else { Err(e) })?;
    let name = format!("refs/heads/{branch}");
    // The agent may have renamed the branch, or be in one that has no commits yet.
    let tip = |of: &str| ask(&["rev-parse", "--verify", "--quiet", of]).ok();
    let (before, head) = (tip(&name), tip("HEAD"));
    let from = head.as_deref().or(before.as_deref()).unwrap_or("HEAD");
    let new = ["diff", "--cached", "--name-only", "--no-renames", "--diff-filter=A", "-z", from];
    for path in ask(&new)?.split('\0').filter(|p| is_env(p) && is_ignored(repo, p)) {
        // The agent changed what git ignores, but these are the keys of the person.
        ask(&["rm", "--cached", "--quiet", "--", path])?;
    }
    let tree = ask(&["write-tree"])?;
    let has = |commit: &str, older: &str| {
        commit == older || ask(&["merge-base", "--is-ancestor", older, commit]).is_ok()
    };
    let same =
        |commit: &str| ask(&["rev-parse", &format!("{commit}^{{tree}}")]) == Ok(tree.clone());
    let parents: Vec<&str> = match (&before, &head) {
        (Some(b), Some(h)) if has(b, h) => vec![b],
        (Some(b), Some(h)) if !has(h, b) => vec![b, h],
        (_, Some(h)) => vec![h],
        _ => vec![from],
    };
    let commit = if parents.len() == 1 && same(parents[0]) {
        parents[0].to_owned()
    } else {
        // Not "git commit": it would run the hooks of the person and ask for their signature.
        let mut args = vec!["commit-tree", &tree, "-m", message];
        args.extend(parents.iter().flat_map(|p| ["-p", p]));
        // Git makes no commit for somebody who never told it their name.
        let who = ["-c", "user.name=Lacrax", "-c", "user.email=lacrax@localhost"];
        ask(&args).or_else(|_| ask(&[&who[..], &args].concat()))?
    };
    if before.as_ref() != Some(&commit) {
        // With the agent in another branch, the person may have opened this one.
        if let Some(other) = open_elsewhere(repo, branch, copy)? {
            return Err(Reason::BranchInUse.with(other));
        }
        ask(&["update-ref", &name, &commit])?;
    }
    Ok(())
}

/// A git that was stopped halfway leaves its lock, and nobody else would ever take it off.
fn unlock(copy: &Path) -> bool {
    let lock = ask(copy, &["rev-parse", "--git-path", "index.lock"]).unwrap_or_default();
    let lock = copy.join(lock);
    let age = lock.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
    age.is_some_and(|age| age > Duration::from_secs(60)) && fs::remove_file(lock).is_ok()
}

/// The repositories inside that git sees as one thing, and not as files.
fn repos_inside(copy: &Path) -> Res<Vec<String>> {
    let all = git(copy, &["ls-files", "--others", "--exclude-standard", "-z"])?;
    Ok(all.split('\0').filter_map(|p| p.strip_suffix('/')).map(str::to_owned).collect())
}

/// Whether there is another repository inside, whose work is in no branch of this one.
pub fn holds_a_repo(copy: &Path) -> Res<bool> {
    let all = git(copy, &["ls-files", "--stage", "-z"])?;
    // What the agent added by itself, and submodules.
    let mut named = all.split('\0').filter(|l| l.starts_with("160000 "));
    let is_full =
        |l: &str| l.split('\t').nth(1).is_some_and(|p| copy.join(p).join(".git").exists());
    Ok(named.any(is_full) || !repos_inside(copy)?.is_empty())
}

/// Takes the copy out of its place, whole or not at all: Windows moves nothing that is open.
pub fn take_out(repo: &Path, copy: &Path, to: &Path) -> std::io::Result<()> {
    let mut moved = fs::rename(copy, to);
    // An antivirus holds what has just been written, for a moment.
    for _ in 0..5 {
        if moved.is_ok() {
            break;
        }
        thread::sleep(Duration::from_millis(100));
        moved = fs::rename(copy, to);
    }
    moved.map(|_| forget_worktree(repo, copy))
}

#[cfg(test)]
mod tests;
