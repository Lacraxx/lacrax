//! What an agent did, as the window shows it: from the copy of its task or from its branch.

use super::{git, output};
use crate::common::{Problem, Reason, Res};
use serde::Serialize;
use std::{collections::BTreeSet, fs, path::Path};

/// A larger file is not shown.
pub(super) const MAX_BYTES: u64 = 1024 * 1024;

#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct FileChange {
    pub path: String,
    pub added: u32,
    pub removed: u32,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DiffLine {
    /// "+", "-", " " or "@" where another part of the file starts.
    #[cfg_attr(test, ts(type = "'+' | '-' | ' ' | '@'"))]
    pub sign: char,
    pub n: Option<u32>,
    pub text: String,
}

/// Where the work of a task is: in its copy while it has one, and after that in its branch.
pub enum Work<'a> {
    Copy(&'a Path),
    Branch(&'a Path, String),
}

impl<'a> Work<'a> {
    pub fn branch(repo: &'a Path, name: &str) -> Self {
        Self::Branch(repo, format!("refs/heads/{name}"))
    }

    /// Compares the start with the files as they are, or with how the branch ended.
    fn compare(&self, base: &str, how: &[&str], paths: &[&str]) -> Res<String> {
        let end = match self {
            Self::Copy(_) => None,
            Self::Branch(_, end) => Some(end.as_str()),
        };
        let mut args = vec!["diff", "--no-renames"];
        args.extend(how);
        args.push(base);
        args.extend(end);
        args.push("--");
        args.extend(paths);
        git(self.folder(), &args)
    }

    pub fn changes(&self, base: &str) -> Res<Vec<FileChange>> {
        let mut v = read_counts(&self.compare(base, &["--numstat", "-z"], &[])?);
        for path in self.untracked()? {
            if let Some(i) = v.iter().position(|c| c.path == path) {
                v.remove(i);
                v.extend(read_counts(&self.again(base, &["--numstat", "-z"], &path)?));
                continue;
            }
            let added = self.read(&path).map(|t| t.lines().count() as u32).unwrap_or(0);
            v.push(FileChange { path, added, removed: 0 });
        }
        v.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(v)
    }

    pub fn diff(&self, base: &str, path: &str) -> Res<Vec<DiffLine>> {
        let is_new = self.untracked()?.iter().any(|r| r == path);
        let how = ["--no-color", "--no-ext-diff"];
        let s = if is_new && was_there(self.folder(), base, path) {
            self.again(base, &how, path)?
        } else if is_new {
            let t = self.read(path)?;
            return Ok(t
                .lines()
                .zip(1..)
                .map(|(l, n)| DiffLine { sign: '+', n: Some(n), text: l.to_owned() })
                .collect());
        } else {
            self.compare(base, &how, &[path])?
        };
        let v = read_diff(&s);
        if v.is_empty() && s.contains("Binary files") {
            return Err(Reason::FileBinary.into());
        }
        Ok(v)
    }

    /// The branch deleted it in a commit, and it is here again: git would tell it as two files.
    fn again(&self, base: &str, how: &[&str], path: &str) -> Res<String> {
        let was = format!("{base}:{path}");
        git(self.folder(), &[&["diff"], how, &[&was, "--", path]].concat())
    }

    fn folder(&self) -> &Path {
        match self {
            Self::Copy(folder) | Self::Branch(folder, _) => folder,
        }
    }

    /// What the agent made and git does not know yet. In a branch, git knows everything.
    fn untracked(&self) -> Res<Vec<String>> {
        let Self::Copy(folder) = self else { return Ok(Vec::new()) };
        let s = git(folder, &["ls-files", "--others", "--exclude-standard", "-z"])?;
        Ok(s.split('\0').filter(|r| !r.is_empty()).map(str::to_owned).collect())
    }

    pub fn files(&self) -> Res<Vec<String>> {
        let s = match self {
            Self::Copy(folder) => {
                git(folder, &["ls-files", "--cached", "--others", "--exclude-standard", "-z"])?
            }
            Self::Branch(repo, end) => git(repo, &["ls-tree", "-r", "--name-only", "-z", end])?,
        };
        let all: BTreeSet<&str> = s.split('\0').filter(|r| !r.is_empty()).collect();
        let is_there = |r: &&str| !matches!(self, Self::Copy(f) if !f.join(r).is_file());
        Ok(all.into_iter().filter(is_there).take(20_000).map(str::to_owned).collect())
    }

    pub fn read(&self, path: &str) -> Res<String> {
        let failed = |e: std::io::Error| Reason::FileUnreadable.with(e);
        let bytes = match self {
            Self::Copy(folder) => {
                let p = folder.join(path).canonicalize().map_err(failed)?;
                if !p.starts_with(folder.canonicalize().map_err(failed)?) {
                    return Err(Reason::FileOutside.into());
                }
                if p.metadata().map_err(failed)?.len() > MAX_BYTES {
                    return Err(Reason::FileTooBig.into());
                }
                fs::read(p).map_err(failed)?
            }
            Self::Branch(repo, end) => {
                let file = format!("{end}:{path}");
                let failed = |e: Problem| Reason::FileUnreadable.with(e.detail);
                let size = git(repo, &["cat-file", "-s", &file]).map_err(failed)?;
                if size.trim().parse::<u64>().is_ok_and(|n| n > MAX_BYTES) {
                    return Err(Reason::FileTooBig.into());
                }
                output(repo, &["cat-file", "blob", &file]).map_err(failed)?
            }
        };
        String::from_utf8(bytes).map_err(|_| Reason::FileBinary.into())
    }
}

fn was_there(folder: &Path, base: &str, path: &str) -> bool {
    git(folder, &["cat-file", "-e", &format!("{base}:{path}")]).is_ok()
}

/// "12\t3\tsrc/cart.ts"
fn read_counts(all: &str) -> Vec<FileChange> {
    let read = |l: &str| {
        let mut p = l.splitn(3, '\t');
        let mut n = || p.next().map(|x| x.parse().unwrap_or(0));
        let (added, removed) = (n()?, n()?);
        Some(FileChange { path: p.next()?.to_owned(), added, removed })
    };
    all.split('\0').filter_map(read).collect()
}

fn read_diff(diff: &str) -> Vec<DiffLine> {
    let (mut n, mut inside, mut v) = (0u32, false, Vec::new());
    for l in diff.lines() {
        if let Some(h) = l.strip_prefix("@@") {
            n = h
                .split('+')
                .nth(1)
                .and_then(|x| x.split([',', ' ']).next()?.parse().ok())
                .unwrap_or(1);
            inside = true;
            v.push(DiffLine { sign: '@', n: None, text: String::new() });
        } else if inside && !l.starts_with('\\') {
            let mut c = l.chars();
            let sign = c.next().unwrap_or(' ');
            v.push(DiffLine { sign, n: (sign != '-').then_some(n), text: c.as_str().to_owned() });
            n += u32::from(sign != '-');
        }
    }
    v
}
