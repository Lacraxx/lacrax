//! A list of files for git to read, apart from the one that the person has ready for a commit.

use super::{Before, command, git, keys, said, tell};
use crate::common::{Reason, Res};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Output,
};

/// One that git does not know yet and weighs more than this stays out: git would keep it whole.
const HEAVY: u64 = 50 * 1024 * 1024;

pub(super) struct Index<'a> {
    folder: &'a Path,
    /// Nothing: it is the one of the person.
    file: Option<PathBuf>,
}

impl<'a> Index<'a> {
    pub(super) fn of_the_person(folder: &'a Path) -> Self {
        Self { folder, file: None }
    }

    pub(super) fn empty(folder: &'a Path) -> Res<Self> {
        let file = std::env::temp_dir().join(format!("lacrax-index-{}", uuid::Uuid::new_v4()));
        Ok(Self { folder, file: Some(file) })
    }

    /// Starts as the one of the person: what git already read of each file, it does not read again.
    pub(super) fn apart(folder: &'a Path) -> Res<Self> {
        let index = Self::empty(folder)?;
        let own = git(folder, &["rev-parse", "--git-path", "index"])?;
        let own = folder.join(own.trim_end_matches(['\r', '\n']));
        if let (Some(file), true) = (&index.file, own.exists()) {
            fs::copy(own, file).map_err(|e| Reason::FileNotSaved.with(e))?;
        }
        Ok(index)
    }

    fn told(s: Output) -> Res<String> {
        Ok(String::from_utf8_lossy(&said(s)?).trim_end_matches(['\r', '\n']).to_owned())
    }

    fn command(&self, args: &[&str]) -> std::process::Command {
        let mut c = command(self.folder);
        if let Some(file) = &self.file {
            c.env("GIT_INDEX_FILE", file);
        }
        c.args(args);
        c
    }

    pub(super) fn ask(&self, args: &[&str]) -> Res<String> {
        Self::told(self.command(args).output().map_err(|e| Reason::GitMissing.with(e))?)
    }

    /// Every file of the folder that git does not ignore.
    pub(super) fn add_all(&self) -> Res<()> {
        let new = git(self.folder, &["ls-files", "--others", "--exclude-standard", "-z"])?;
        let is_heavy = |p: &str| {
            self.folder.join(p).symlink_metadata().is_ok_and(|m| m.is_file() && m.len() > HEAVY)
        };
        // Git names another repository inside without keeping it, or refuses: it stays out too.
        let left = new.split('\0').filter(|p| p.ends_with('/') || is_heavy(p));
        let left = left.map(|p| format!(":(top,exclude,literal){}", p.trim_end_matches('/')));
        let whole: Vec<_> = std::iter::once(".".to_owned()).chain(left).collect();
        let add = [
            "-c",
            "core.safecrlf=false",
            "add",
            "--all",
            "--pathspec-from-file=-",
            "--pathspec-file-nul",
        ];
        Self::told(tell(self.command(&add), &whole.join("\0"))?).map(drop)
    }

    /// Whether git ignores them or not: the agent may have changed that, and nobody would see it.
    pub(super) fn leave_keys_out(&self, from: &str) -> Res<()> {
        let new =
            ["diff", "--cached", "--name-only", "--no-renames", "--diff-filter=A", "-z", from];
        for path in self.ask(&new)?.split('\0').filter(|p| keys::has_keys(p)) {
            self.ask(&["rm", "--cached", "--quiet", "--", path])?;
        }
        Ok(())
    }

    /// Nothing of these files is ready for a commit any more. What is of others stays ready.
    pub(super) fn unready(&self, paths: &[&str]) -> Res<()> {
        let tree = ["--literal-pathspecs", "ls-tree", "-r", "-z", "HEAD", "--"];
        // "100644 blob 1f3a…	src/cart.ts"
        let known = git(self.folder, &[&tree[..], paths].concat()).unwrap_or_default();
        let known: std::collections::HashMap<&str, &str> =
            known.split('\0').filter_map(|l| l.split_once('\t').map(|(of, p)| (p, of))).collect();
        let of_head = paths.iter().map(|path| {
            let mut of = known.get(path).unwrap_or(&"").split(' ');
            let (mode, version) = (of.next(), of.nth(1));
            let own = |s: Option<&str>| s.unwrap_or_default().to_owned();
            Before { path: (*path).to_owned(), mode: own(mode), version: own(version) }
        });
        self.put(&of_head.collect::<Vec<_>>())
    }

    /// Those files, as they were. One that was not there goes away.
    pub(super) fn put(&self, files: &[Before]) -> Res<()> {
        let gone = files.iter().filter(|b| b.version.is_empty());
        let gone: String = gone.map(|b| format!("{}\0", b.path)).collect();
        let back = files.iter().filter(|b| !b.version.is_empty());
        let back: String =
            back.map(|b| format!("{} {}\t{}\0", b.mode, b.version, b.path)).collect();
        // First those that go: one may have been where there is a folder now.
        for (how, text) in [("--force-remove", gone), ("--replace", back)] {
            if text.is_empty() {
                continue;
            }
            let read = if how == "--replace" { "--index-info" } else { "--stdin" };
            Self::told(tell(self.command(&["update-index", how, "-z", read]), &text)?)?;
        }
        Ok(())
    }
}

impl Drop for Index<'_> {
    fn drop(&mut self) {
        if let Some(file) = &self.file {
            let _ = fs::remove_file(file);
        }
    }
}
