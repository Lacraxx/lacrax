//! A copy of a folder for one more agent: its files, and a git from which nothing is uploaded.

use super::{Joined, alone, ask, current_branch, git, join, plain, remember_copy, said, tell};
use crate::common::{Reason, Res};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// How the person has git here, as far as it changes what a file says or whose a commit is.
const KEPT: [&str; 7] = [
    "core.autocrlf",
    "core.eol",
    "core.safecrlf",
    "core.filemode",
    "core.ignorecase",
    "user.name",
    "user.email",
];

/// What a copy is made of.
#[derive(Debug)]
pub struct Source {
    /// The git that knows the folder.
    pub git: PathBuf,
    settings: Vec<(String, String)>,
}

/// Nothing: a copy would not be like the folder, or what is done in it could not come back.
pub fn source_of(folder: &Path, tree: &str) -> Res<Option<Source>> {
    let all = git(folder, &["config", "--list", "-z"])?;
    let mut settings = Vec::new();
    for line in all.split('\0') {
        let (name, value) = line.split_once('\n').unwrap_or((line, "true"));
        // Only a part of its files is there, or git brings each one the first time it is asked.
        let is_partial = name == "core.sparsecheckout" || name.ends_with(".promisor");
        if (is_partial && value == "true") || name == "extensions.partialclone" {
            return Ok(None);
        }
        if KEPT.contains(&name) {
            settings.retain(|(known, _)| known != name);
            settings.push((name.to_owned(), value.to_owned()));
        }
    }
    // Another repository inside: git has its name, and none of its files.
    let has_another = git(folder, &["ls-tree", "-r", "-z", tree])?;
    if has_another.split('\0').any(|l| l.starts_with("160000 ")) {
        return Ok(None);
    }
    // Before 2.45 git does not know how to do it, and better to know it now than at the end.
    if join(folder, tree, tree, tree).ok() != Some(Joined::Whole(tree.to_owned())) {
        return Ok(None);
    }
    let git = ask(folder, &["rev-parse", "--absolute-git-dir"])?.into();
    Ok(Some(Source { git, settings }))
}

/// How much the files of a tree take, more or less.
pub fn size_of(folder: &Path, tree: &str) -> Res<u64> {
    let all = git(folder, &["ls-tree", "-r", "-l", "-z", tree])?;
    // "100644 blob 1f3a…    1204	src/cart.ts"
    let size = |l: &str| l.split_once('\t')?.0.rsplit(' ').next()?.parse::<u64>().ok();
    Ok(all.split('\0').filter_map(size).sum())
}

/// The folders with what the project needs to run, by their path in it.
pub fn modules_in(folder: &Path) -> Res<Vec<String>> {
    let how = ["ls-files", "--others", "--ignored", "--exclude-standard", "--directory", "-z"];
    let all = git(folder, &how)?;
    let all = all.split('\0').filter_map(|p| p.strip_suffix('/'));
    let is_one = |p: &&str| p.rsplit('/').next() == Some("node_modules");
    let is_real = |p: &&str| folder.join(p).symlink_metadata().is_ok_and(|m| m.is_dir());
    Ok(all.filter(is_one).filter(is_real).map(str::to_owned).collect())
}

/// The files of `tree` in `copy`, which is not there yet.
pub fn make_copy(folder: &Path, copy: &Path, source: &Source, tree: &str) -> Res<()> {
    let failed = |e: io::Error| Reason::TaskNotPrepared.with(e);
    fs::create_dir_all(copy).map_err(failed)?;
    remember_copy(copy, &source.git);
    // In a large project, several at once.
    git(copy, &["-c", "checkout.workers=0", "read-tree", "--reset", "-u", tree])?;
    make_git(folder, copy, source)
}

/// What its agent sees as git. It reads the history of the person, and what it does stays there.
fn make_git(folder: &Path, copy: &Path, source: &Source) -> Res<()> {
    let failed = |e: io::Error| Reason::TaskNotPrepared.with(e);
    let format = ask(folder, &["rev-parse", "--show-object-format"])?;
    let format = format!("--object-format={format}");
    alone(copy, &["init", "--quiet", "--template=", &format])?;
    let of_the_person = |what: &str| -> Res<PathBuf> {
        Ok(folder.join(ask(folder, &["rev-parse", "--git-path", what])?))
    };
    let at = copy.join(".git");
    for folder in ["info", "objects/info"] {
        fs::create_dir_all(at.join(folder)).map_err(failed)?;
    }
    let objects = of_the_person("objects")?.to_string_lossy().replace('\\', "/");
    fs::write(at.join("objects/info/alternates"), format!("{objects}\n")).map_err(failed)?;
    for what in ["info/exclude", "info/attributes", "shallow"] {
        let own = of_the_person(what)?;
        if own.exists() {
            fs::copy(own, at.join(what)).map_err(failed)?;
        }
    }
    for (name, value) in &source.settings {
        alone(copy, &["config", name, value])?;
    }
    let how = "--format=create %(refname) %(objectname)";
    let names = ["refs/heads", "refs/remotes", "refs/tags"];
    let branches = git(folder, &[&["for-each-ref", how], &names[..]].concat())?;
    let mut all = plain(copy);
    all.args(["update-ref", "--stdin"]);
    said(tell(all, &branches)?)?;
    match current_branch(folder) {
        Some(branch) => alone(copy, &["symbolic-ref", "HEAD", &format!("refs/heads/{branch}")])?,
        None => {
            let head = ask(folder, &["rev-parse", "HEAD"])?;
            alone(copy, &["update-ref", "--no-deref", "HEAD", &head])?
        }
    };
    alone(copy, &["read-tree", "HEAD"])?;
    // It says no when something changed, which is most of the time.
    let _ = alone(copy, &["update-index", "-q", "--refresh"]);
    Ok(())
}

#[cfg(test)]
mod tests;
