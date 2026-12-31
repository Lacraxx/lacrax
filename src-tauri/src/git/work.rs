//! What an agent did, as the window shows it: the files of the folder where it works.

use super::{Own, ask, git};
use crate::common::{Reason, Res};
use serde::Serialize;
use std::{
    collections::{BTreeSet, HashMap},
    fs,
    path::Path,
};

/// A larger file is not shown.
pub(super) const MAX_BYTES: u64 = 1024 * 1024;

/// More lines than fit in a file that is shown: its changes come with all that is around them.
const ALL_AROUND: &str = "--unified=1048576";

#[derive(Serialize, Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum FileState {
    New,
    #[default]
    Changed,
    Gone,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct FileChange {
    pub path: String,
    pub added: u32,
    pub removed: u32,
    pub state: FileState,
    /// An image, or any other that has no lines to compare.
    pub is_binary: bool,
    /// What it says now, by the name that git gives to it. Empty: it is gone, or was not named.
    pub version: String,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DiffLine {
    /// "+", "-", " " or "@" where another part of the file starts.
    #[cfg_attr(test, ts(type = "'+' | '-' | ' ' | '@'"))]
    pub sign: char,
    /// Which line it is now, and which one it was.
    pub n: Option<u32>,
    pub was: Option<u32>,
    pub text: String,
}

/// What changed in a file since one of its versions, to know where a line of that one is.
#[derive(Debug)]
pub struct Moves(Vec<Hunk>);

/// Where some lines were and how many, and where those in their place are.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hunk {
    was: u32,
    were: u32,
    is: u32,
    are: u32,
}

impl Moves {
    /// Where that line is now, if anything is in its place, and whether it says something else.
    pub fn follow(&self, line: u32) -> (Option<u32>, bool) {
        let (mut more, mut less) = (0, 0);
        for h in &self.0 {
            // Lines that only came in go after the one that is named.
            let begins = if h.were == 0 { h.was + 1 } else { h.was };
            if line < begins {
                break;
            }
            if line < begins + h.were {
                let last = (h.is + h.are).saturating_sub(1);
                return ((h.are > 0).then(|| (h.is + line - begins).min(last)), true);
            }
            more += h.are;
            less += h.were;
        }
        (Some(line + more - less), false)
    }
}

/// The folder where an agent works, which is the one of the person.
pub struct Work<'a>(pub &'a Path);

impl Work<'_> {
    /// Compares how some files were with how they are.
    fn compare(&self, base: &str, how: &[&str], paths: &[&str]) -> Res<String> {
        // By their very names: one like "[id].ts" would bring others that match it.
        let args = ["--literal-pathspecs", "diff", "--no-renames"];
        git(self.0, &[&args[..], how, &[base, "--"], paths].concat())
    }

    /// Only of its own files: the person goes on with theirs in the same folder.
    pub fn changes(&self, own: &Own) -> Res<Vec<FileChange>> {
        let mut all = Vec::new();
        let paths: Vec<&str> = own.files.iter().map(String::as_str).collect();
        // Fewer than fit in a command line.
        for some in paths.chunks(100) {
            all.extend(self.changes_of(&own.base, some)?);
        }
        all.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(all)
    }

    fn changes_of(&self, base: &str, paths: &[&str]) -> Res<Vec<FileChange>> {
        const HOW: [&str; 4] = ["--raw", "--numstat", "--no-abbrev", "-z"];
        let mut v = read_changes(&self.compare(base, &HOW, paths)?);
        for path in self.untracked(paths)? {
            if let Some(i) = v.iter().position(|c| c.path == path) {
                v.remove(i);
                v.extend(read_changes(&self.again(base, &HOW, &path)?));
                continue;
            }
            let text = self.read(&path);
            v.push(FileChange {
                path,
                added: text.as_ref().map_or(0, |t| t.lines().count() as u32),
                removed: 0,
                state: FileState::New,
                is_binary: text.is_err_and(|e| e.reason == Reason::FileBinary),
                version: String::new(),
            });
        }
        Ok(v)
    }

    /// The same, each one with its version. Apart: git has to read those that it did not keep.
    pub fn named_changes(&self, own: &Own) -> Res<Vec<FileChange>> {
        let mut v = self.changes(own)?;
        let unnamed = |c: &&mut FileChange| c.version.is_empty() && is_file(self.0, &c.path);
        let mut unnamed: Vec<_> = v.iter_mut().filter(unnamed).collect();
        for some in unnamed.chunks_mut(50) {
            let paths: Vec<_> = some.iter().map(|c| c.path.as_str()).collect();
            let names = versions(self.0, &paths);
            some.iter_mut().zip(names).for_each(|(c, name)| c.version = name);
        }
        Ok(v)
    }

    /// The file as it is now, for git to have it whatever comes after.
    pub fn version(&self, path: &str) -> Res<String> {
        // Through a link it would keep what is out of the folder.
        if !is_file(self.0, path) {
            return Err(Reason::FileUnreadable.with(path));
        }
        ask(self.0, &["hash-object", "-w", "--", path])
    }

    pub fn lines_of(&self, version: &str) -> Res<Vec<String>> {
        let text = git(self.0, &["cat-file", "blob", version])?;
        Ok(text.lines().map(str::to_owned).collect())
    }

    /// What changed in a file since that version. Nothing: it is not there any more.
    pub fn moves(&self, path: &str, version: &str) -> Res<Option<Moves>> {
        const HOW: [&str; 4] =
            ["--unified=0", "--inter-hunk-context=0", "--no-color", "--no-ext-diff"];
        if !is_file(self.0, path) {
            return Ok(None);
        }
        let said = git(self.0, &[&["diff"], &HOW[..], &[version, "--", path]].concat())?;
        Ok(Some(Moves(said.lines().filter_map(read_hunk).collect())))
    }

    pub fn diff(&self, base: &str, path: &str) -> Res<Vec<DiffLine>> {
        let is_new = !self.untracked(&[path])?.is_empty();
        let around = if self.is_large(path) { "--unified=3" } else { ALL_AROUND };
        let how = ["--no-color", "--no-ext-diff", around];
        let s = if is_new && was_there(self.0, base, path) {
            self.again(base, &how, path)?
        } else if is_new {
            let t = self.read(path)?;
            return Ok(t
                .lines()
                .zip(1..)
                .map(|(l, n)| DiffLine { sign: '+', n: Some(n), was: None, text: l.to_owned() })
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

    /// It was deleted in a commit, and it is here again: git would tell it as two files.
    fn again(&self, base: &str, how: &[&str], path: &str) -> Res<String> {
        let was = format!("{base}:{path}");
        git(self.0, &[&["diff"], how, &[&was, "--", path]].concat())
    }

    /// Of one that is gone, or cannot be looked at, the changes are all there is.
    fn is_large(&self, path: &str) -> bool {
        self.0.join(path).metadata().is_ok_and(|m| m.len() > MAX_BYTES)
    }

    /// Those of them that are there and git does not know yet.
    fn untracked(&self, paths: &[&str]) -> Res<Vec<String>> {
        let args =
            ["--literal-pathspecs", "ls-files", "--others", "--exclude-standard", "-z", "--"];
        let s = git(self.0, &[&args[..], paths].concat())?;
        Ok(s.split('\0').filter(|r| !r.is_empty()).map(str::to_owned).collect())
    }

    pub fn files(&self) -> Res<Vec<String>> {
        let s = git(self.0, &["ls-files", "--cached", "--others", "--exclude-standard", "-z"])?;
        let all: BTreeSet<&str> = s.split('\0').filter(|r| !r.is_empty()).collect();
        let is_there = |r: &&str| self.0.join(r).is_file();
        Ok(all.into_iter().filter(is_there).take(20_000).map(str::to_owned).collect())
    }

    pub fn read(&self, path: &str) -> Res<String> {
        let failed = |e: std::io::Error| Reason::FileUnreadable.with(e);
        let p = self.0.join(path).canonicalize().map_err(failed)?;
        if !p.starts_with(self.0.canonicalize().map_err(failed)?) {
            return Err(Reason::FileOutside.into());
        }
        if p.metadata().map_err(failed)?.len() > MAX_BYTES {
            return Err(Reason::FileTooBig.into());
        }
        let bytes = fs::read(p).map_err(failed)?;
        String::from_utf8(bytes).map_err(|_| Reason::FileBinary.into())
    }
}

/// What a file said before its agent changed it. Nothing: it was not there, or is not text.
pub fn read_before(folder: &Path, base: &str, path: &str) -> Option<String> {
    git(folder, &["cat-file", "blob", &format!("{base}:{path}")]).ok()
}

fn was_there(folder: &Path, base: &str, path: &str) -> bool {
    git(folder, &["cat-file", "-e", &format!("{base}:{path}")]).is_ok()
}

pub(super) fn is_file(folder: &Path, path: &str) -> bool {
    folder.join(path).symlink_metadata().is_ok_and(|m| m.is_file())
}

/// Each file by the name that git would give to it. One that cannot be read has none.
pub(super) fn versions(folder: &Path, paths: &[&str]) -> Vec<String> {
    let names = git(folder, &[&["hash-object", "--"], paths].concat()).unwrap_or_default();
    let names: Vec<_> = names.lines().map(str::to_owned).collect();
    match paths {
        _ if names.len() == paths.len() => names,
        [_] => vec![String::new()],
        // One of them went away in between, and with it git does not say the others.
        _ => paths.iter().flat_map(|path| versions(folder, &[path])).collect(),
    }
}

/// First ":100644 100644 1f3a… 9b2c… M" and its path, for each file. Then "12\t3\tsrc/cart.ts".
fn read_changes(all: &str) -> Vec<FileChange> {
    let (mut parts, mut v, mut places) = (all.split('\0'), Vec::new(), HashMap::new());
    while let Some(part) = parts.next() {
        if let Some(raw) = part.strip_prefix(':') {
            let (Some(path), [_, _, _, version, how, ..]) =
                (parts.next(), &raw.split(' ').collect::<Vec<_>>()[..])
            else {
                break;
            };
            // Of what is only in the copy, git writes a name with nothing but zeros.
            let version = if version.trim_matches('0').is_empty() { "" } else { version };
            let state = match *how {
                "A" => FileState::New,
                "D" => FileState::Gone,
                _ => FileState::Changed,
            };
            places.insert(path, v.len());
            let (path, version) = (path.to_owned(), version.to_owned());
            v.push(FileChange { path, added: 0, removed: 0, state, is_binary: false, version });
        } else if let [added, removed, path] = part.splitn(3, '\t').collect::<Vec<_>>()[..]
            && let Some(at) = places.get(path)
        {
            let c: &mut FileChange = &mut v[*at];
            c.is_binary = added == "-";
            c.added = added.parse().unwrap_or(0);
            c.removed = removed.parse().unwrap_or(0);
        }
    }
    v
}

/// "@@ -21,4 +22 @@ fn total()"
fn read_hunk(line: &str) -> Option<Hunk> {
    let mut parts = line.strip_prefix("@@ -")?.split(' ');
    let mut read = || {
        let part = parts.next()?.trim_start_matches('+');
        let (at, many) = part.split_once(',').unwrap_or((part, "1"));
        Some((at.parse().ok()?, many.parse().ok()?))
    };
    let ((was, were), (is, are)) = (read()?, read()?);
    Some(Hunk { was, were, is, are })
}

fn read_diff(diff: &str) -> Vec<DiffLine> {
    let (mut n, mut was, mut inside, mut v) = (0u32, 0u32, false, Vec::new());
    for l in diff.lines() {
        if let Some(h) = read_hunk(l) {
            (n, was, inside) = (h.is, h.was, true);
            v.push(DiffLine { sign: '@', n: None, was: None, text: String::new() });
        } else if inside && !l.starts_with('\\') {
            let mut c = l.chars();
            let sign = c.next().unwrap_or(' ');
            let (is_now, was_then) = (sign != '-', sign != '+');
            v.push(DiffLine {
                sign,
                n: is_now.then_some(n),
                was: was_then.then_some(was),
                text: c.as_str().to_owned(),
            });
            n += u32::from(is_now);
            was += u32::from(was_then);
        }
    }
    v
}

#[cfg(test)]
mod tests;
