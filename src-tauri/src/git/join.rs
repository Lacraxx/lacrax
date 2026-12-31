//! Putting together what two did from the same files, each one in a folder of its own.

use super::{Now, ask, call, git, own, said, way};
use crate::common::{Reason, Res};
use std::{collections::HashSet, path::Path};

/// A line that git leaves where two changed the same: the name of one, and its path if it moved.
const MARK: &str = "^(<{7,}|>{7,}) [0-9a-f]{40,64}(:.*)?[[:space:]]*$";

#[derive(Clone, Debug, PartialEq)]
pub enum Joined {
    /// With what the two did.
    Whole(String),
    /// Both changed the same in some files. In `tree` they have marks around what each one says.
    Clash { tree: String, files: Vec<String> },
}

/// All of it by the name that git gives to the files of a folder. Neither of the two changes.
pub fn join(folder: &Path, from: &str, ours: &str, theirs: &str) -> Res<Joined> {
    merge(folder, &[], [from, ours, theirs])
}

fn merge(folder: &Path, how: &[&str], [from, ours, theirs]: [&str; 3]) -> Res<Joined> {
    // Not with what each one said before, which the person may have chosen for their own.
    let begin = ["-c", "merge.conflictStyle=merge", "merge-tree", "--write-tree"];
    let from = format!("--merge-base={from}");
    let args = [&begin[..], &["--no-messages", "--name-only", "-z"], how, &[&from, ours, theirs]];
    let done = call(folder, &args.concat())?;
    let text = String::from_utf8_lossy(&done.stdout).into_owned();
    let mut parts = text.split('\0').filter(|p| !p.is_empty()).map(str::to_owned);
    match (done.status.code(), parts.next()) {
        (Some(0), Some(tree)) => Ok(Joined::Whole(tree)),
        (Some(1), Some(tree)) => Ok(Joined::Clash { tree, files: parts.collect() }),
        _ => Err(said(done).err().unwrap_or(Reason::GitFailed.into())),
    }
}

/// The files of a moment, with what came later. Where both meet, what came: it is of somebody else.
pub fn with_what_came(folder: &Path, moment: &str, before: &str, after: &str) -> Res<String> {
    match merge(folder, &["-X", "theirs"], [before, moment, after])? {
        Joined::Whole(tree) | Joined::Clash { tree, .. } => Ok(tree),
    }
}

/// The files that still have marks, but for those that already had them in `from`.
pub fn marked(folder: &Path, from: &str, tree: &str) -> Res<Vec<String>> {
    let find = |tree: &str| -> Res<HashSet<String>> {
        let done = call(folder, &["grep", "-l", "-z", "-I", "-E", "-e", MARK, tree])?;
        if done.status.code() == Some(1) {
            return Ok(HashSet::new());
        }
        let all = String::from_utf8_lossy(&said(done)?).into_owned();
        // "7d3fe4…:src/cart.ts"
        Ok(all.split('\0').filter_map(|l| l.split_once(':')).map(|(_, p)| p.to_owned()).collect())
    };
    let now = find(tree)?;
    if now.is_empty() {
        return Ok(Vec::new());
    }
    let mut new: Vec<_> = now.difference(&find(from)?).cloned().collect();
    new.sort();
    Ok(new)
}

/// One that would come over another with its same name in other capitals: it is the same file.
pub fn same_but_for_capitals(folder: &Path, now: &str, after: &str) -> Res<Option<String>> {
    if ask(folder, &["config", "--type=bool", "--get", "core.ignorecase"]).ok().as_deref()
        != Some("true")
    {
        return Ok(None);
    }
    let names = |tree: &str| git(folder, &["ls-tree", "-r", "--name-only", "-z", tree]);
    let (was, all) = (names(now)?, names(after)?);
    let was: HashSet<&str> = was.split('\0').collect();
    let known: HashSet<String> =
        all.split('\0').filter(|p| was.contains(p)).map(str::to_lowercase).collect();
    let back = way(folder, now, after)?.back;
    let mut new = back.into_iter().filter(|p| !was.contains(p.as_str()));
    let mut seen = HashSet::new();
    let is_taken = |p: &String| {
        let name = p.to_lowercase();
        known.contains(&name) || !seen.insert(name)
    };
    Ok(new.find(is_taken))
}

/// Those that got from `before` to `after` go back. What somebody wrote since then stays.
pub fn take_back(folder: &Path, before: &str, after: &str) -> Res<()> {
    let now = Now::of(folder)?;
    let is_apart: HashSet<String> =
        own::between(folder, &now.tree, after)?.into_iter().map(|s| s.before.path).collect();
    let steps = own::between(folder, before, after)?.into_iter().map(|s| s.before);
    let came: Vec<_> = steps.filter(|b| !is_apart.contains(&b.path)).collect();
    let then = now.with(&came)?;
    now.bring(&then)
}

#[cfg(test)]
mod tests;
