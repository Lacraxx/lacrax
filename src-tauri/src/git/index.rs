//! A list of files for git to read, apart from the one that the person has ready for a commit.

use super::{Before, apart, command, git, keys, not_opened, said, tell};
use crate::common::{Reason, Res};
use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    process::Output,
};

/// One that git does not know yet and weighs more than this stays out: git would keep it whole.
pub(super) const HEAVY: u64 = 50 * 1024 * 1024;

/// With more than these left out, git takes minutes to look at the folder.
const MOST_OUT: usize = 1000;

pub(super) struct Index<'a> {
    folder: &'a Path,
    /// Nothing: it is the one of the person.
    file: Option<PathBuf>,
}

/// With its hour: by it git knows which files it has to read again, those of that same second.
fn copy(from: &Path, to: &Path) -> io::Result<()> {
    let hour = from.metadata()?.modified()?;
    fs::copy(from, to)?;
    File::options().write(true).open(to)?.set_modified(hour)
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
            copy(&own, file).map_err(|e| Reason::FileNotSaved.with(e))?;
        }
        Ok(index)
    }

    /// What git read of each file is there for the next time. Only where the index is of Lacrax.
    pub(super) fn keep(&self) {
        if let (Some(file), Some(apart)) = (&self.file, apart::of(self.folder)) {
            let new = apart.index.with_file_name(format!("index-{}", uuid::Uuid::new_v4()));
            // Without it, the next time takes longer and nothing else.
            if copy(file, &new).and_then(|()| fs::rename(&new, &apart.index)).is_err() {
                let _ = fs::remove_file(new);
            }
        }
    }

    fn told(s: Output) -> Res<String> {
        Ok(String::from_utf8_lossy(&said(s)?).trim_end_matches(['\r', '\n']).to_owned())
    }

    pub(super) fn command(&self, args: &[&str]) -> std::process::Command {
        let mut c = command(self.folder);
        if let Some(file) = &self.file {
            c.env("GIT_INDEX_FILE", file);
        }
        c.args(args);
        c
    }

    pub(super) fn ask(&self, args: &[&str]) -> Res<String> {
        Self::told(self.command(args).output().map_err(|e| not_opened(self.folder, &e))?)
    }

    /// What is new in the folder and stays out: another repository, with "/" at its end, or heavy.
    pub(super) fn left_out(folder: &Path) -> Res<Vec<String>> {
        let new = git(folder, &["ls-files", "--others", "--exclude-standard", "-z"])?;
        let largest = apart::of(folder).map_or(HEAVY, |apart| apart.largest);
        let is_heavy = |p: &str| {
            folder.join(p).symlink_metadata().is_ok_and(|m| m.is_file() && m.len() > largest)
        };
        // Git names another repository inside without keeping it, or refuses: it stays out too.
        let left = new.split('\0').filter(|p| p.ends_with('/') || is_heavy(p));
        Ok(left.map(str::to_owned).collect())
    }

    /// Every file of the folder that git does not ignore.
    pub(super) fn add_all(&self) -> Res<()> {
        let left = Self::left_out(self.folder)?;
        let left =
            left.iter().map(|p| format!(":(top,exclude,literal){}", p.trim_end_matches('/')));
        let whole: Vec<_> = std::iter::once(".".to_owned()).chain(left).collect();
        if whole.len() > MOST_OUT {
            return Err(Reason::GitFailed.with("There are too many large files"));
        }
        let add = [
            "-c",
            "core.safecrlf=false",
            "add",
            "--all",
            "--pathspec-from-file=-",
            "--pathspec-file-nul",
        ];
        // The first look keeps all of them in one file: one by one it takes six times as long.
        let is_first = apart::of(self.folder).is_some_and(|apart| !apart.index.exists());
        let how = if is_first { &["-c", "core.bigFileThreshold=1"][..] } else { &[] };
        Self::told(tell(self.command(&[how, &add].concat()), &whole.join("\0"))?).map(drop)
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

    /// The person told git not to look at some of them: here it does, or it would write over them.
    pub(super) fn look_at_hidden(&self, paths: &[&String]) -> Res<()> {
        let all = self.ask(&["ls-files", "-v", "-z"])?;
        // "H" is a normal one. In small letters, or with an "S", it is not looked at.
        let is_hidden = |l: &&str| l.starts_with(|c: char| c.is_ascii_lowercase() || c == 'S');
        let hidden: std::collections::HashSet<&str> =
            all.split('\0').filter(is_hidden).filter_map(|l| l.get(2..)).collect();
        let is_there = |p: &&&String| self.folder.join(p).symlink_metadata().is_ok();
        let found = paths.iter().filter(|p| hidden.contains(p.as_str())).filter(is_there);
        let found: Vec<&str> = found.map(|p| p.as_str()).collect();
        for some in found.chunks(50) {
            for how in ["--no-assume-unchanged", "--no-skip-worktree"] {
                self.ask(&[&["update-index", how, "--"], some].concat())?;
            }
            self.ask(&[&["add", "--force", "--"], some].concat())?;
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
