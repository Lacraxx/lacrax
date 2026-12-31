//! The git that knows a folder and is not in it: of one that has none, or of a copy of another.

use super::{alone, git, index::HEAVY, is_none, points::POINTS};
use crate::common::{Reason, Res};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{PoisonError, RwLock},
};

/// What programs make again by themselves, and the keys of the person: git keeps none of it.
const LEFT_OUT: &str = "node_modules/\n.venv/\nvenv/\n__pycache__/\n.next/\n.nuxt/\n.turbo/\n\
.gradle/\n.cache/\n.DS_Store\nThumbs.db\ndesktop.ini\n~$*\n\
.env*\n!.env*.example\n!.env*.sample\n!.env*.template\n!.env*.dist\n";

/// Every file comes back as it was, with the ends of its lines: nobody asked git to change them.
const AS_THEY_ARE: &str = "* -text -filter -ident\n";

/// All that Lacrax keeps of a folder at first. In one with more, the largest files stay out.
const ROOM: u64 = 1024 * 1024 * 1024;

/// How large a file can be to be kept. It is there once all the rest is ready.
const LARGEST: &str = "lacrax-largest";

#[derive(Clone, Debug)]
pub(super) struct Apart {
    pub(super) git: PathBuf,
    /// The list of its files, which is only of Lacrax.
    pub(super) index: PathBuf,
    pub(super) largest: u64,
}

impl Apart {
    fn alone(at: &Path, largest: u64) -> Self {
        Self { git: at.into(), index: at.join("index"), largest }
    }
}

/// Each folder that has one.
static KNOWN: RwLock<BTreeMap<PathBuf, Apart>> = RwLock::new(BTreeMap::new());

pub(super) fn of(folder: &Path) -> Option<Apart> {
    KNOWN.read().unwrap_or_else(PoisonError::into_inner).get(folder).cloned()
}

fn know(folder: &Path, apart: Option<Apart>) {
    let mut known = KNOWN.write().unwrap_or_else(PoisonError::into_inner);
    match apart {
        Some(apart) => known.insert(folder.to_owned(), apart),
        None => known.remove(folder),
    };
}

/// The list of the files of a copy, next to it: its agent can write in all that is inside.
pub fn beside(copy: &Path) -> PathBuf {
    copy.with_extension("index")
}

/// From now on a copy is looked at with the git of the folder that it is of.
pub fn remember_copy(copy: &Path, git: &Path) {
    know(copy, Some(Apart { git: git.into(), index: beside(copy), largest: HEAVY }));
}

pub fn forget_copy(copy: &Path) {
    know(copy, None);
}

/// It has a git of its own, and that one tells what changes in it.
fn has_its_own(folder: &Path) -> Res<bool> {
    if !folder.join(".git").exists() {
        return Ok(false);
    }
    let real = |p: &Path| p.canonicalize().ok();
    match alone(folder, &["rev-parse", "--show-toplevel"]) {
        Ok(top) => Ok(real(Path::new(&top)) == real(folder)),
        // Broken, or of another account and not trusted. Any other failure says nothing of it.
        Err(e) if is_none(&e) || e.detail.contains("dubious ownership") => Ok(false),
        Err(e) => Err(e),
    }
}

/// The one that was made before, without looking at the folder: it may take long to answer.
pub fn remember(folder: &Path, at: &Path) -> bool {
    let largest = fs::read_to_string(at.join(LARGEST)).ok().and_then(|n| n.trim().parse().ok());
    if let Some(largest) = largest {
        know(folder, Some(Apart::alone(at, largest)));
    }
    largest.is_some()
}

/// Makes sure that some git knows how this folder is. True: what was in `at` is not needed.
pub fn get_ready(folder: &Path, at: &Path) -> Res<bool> {
    if !folder.is_dir() {
        return Err(Reason::FolderGone.with(folder.display()));
    }
    if has_its_own(folder)? {
        know(folder, None);
        if at.exists() {
            hand_over(folder, at)?;
        }
        return Ok(at.exists());
    }
    if of(folder).is_none() {
        make(folder, at)?;
    }
    Ok(false)
}

fn make(folder: &Path, at: &Path) -> Res<()> {
    if remember(folder, at) {
        return Ok(());
    }
    let failed = |e: std::io::Error| Reason::TaskNotPrepared.with(e);
    fs::create_dir_all(at.join("info")).map_err(failed)?;
    alone(at, &["init", "--quiet", "--bare", "--template=", "."])?;
    // Not "bare": it has a folder, and it is told which one each time.
    for (name, value) in [("core.bare", "false"), ("gc.pruneExpire", "1.day.ago")] {
        alone(at, &["--git-dir=.", "config", name, value])?;
    }
    fs::write(at.join("info/exclude"), LEFT_OUT).map_err(failed)?;
    fs::write(at.join("info/attributes"), AS_THEY_ARE).map_err(failed)?;
    know(folder, Some(Apart::alone(at, HEAVY)));
    let done = largest_in(folder).and_then(|largest| {
        fs::write(at.join(LARGEST), largest.to_string()).map_err(failed)?;
        know(folder, Some(Apart::alone(at, largest)));
        Ok(())
    });
    // The next time it begins again.
    done.inspect_err(|_| know(folder, None))
}

/// The smaller ones first, for as many as there is room for.
fn largest_in(folder: &Path) -> Res<u64> {
    let all = git(folder, &["ls-files", "--others", "--exclude-standard", "-z"])?;
    let size = |p: &str| folder.join(p).symlink_metadata().ok().map(|m| m.len());
    let sizes = all.split('\0').filter(|p| !p.is_empty() && !p.ends_with('/')).filter_map(size);
    Ok(up_to(sizes.collect(), ROOM).min(HEAVY))
}

fn up_to(mut sizes: Vec<u64>, mut room: u64) -> u64 {
    sizes.sort_unstable();
    for size in sizes {
        if size > room {
            return size.saturating_sub(1);
        }
        room -= size;
    }
    u64::MAX
}

/// What no point holds any more goes away, from time to time: here nobody else runs git.
pub fn tidy(folder: &Path) -> Res<()> {
    if of(folder).is_none() {
        return Ok(());
    }
    let when = ["-c", "gc.auto=2000", "-c", "gc.autoDetach=false"];
    git(folder, &[&when[..], &["gc", "--auto", "--quiet"]].concat()).map(drop)
}

/// The person began to use git in it: how it was before each message goes there.
fn hand_over(folder: &Path, at: &Path) -> Res<()> {
    let from = at.to_string_lossy();
    let points = format!("{POINTS}/*:{POINTS}/*");
    // Nothing of what git does on its own from time to time: it is their repository.
    let quiet = ["-c", "gc.auto=0", "-c", "maintenance.auto=false"];
    let only = ["--no-tags", "--no-prune", "--no-write-fetch-head"];
    let fetch = [&quiet[..], &["fetch", "--quiet"], &only, &[&from, &points]].concat();
    git(folder, &fetch).map(drop)
}

/// All of the person, or of the computer, and with no git that says otherwise.
pub fn is_too_wide(folder: &Path) -> bool {
    !folder.join(".git").exists() && is_wide(folder, std::env::home_dir().as_deref())
}

fn is_wide(folder: &Path, home: Option<&Path>) -> bool {
    const WIDE: [&str; 6] =
        ["desktop", "documents", "downloads", "escritorio", "documentos", "descargas"];
    let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    let Some(above) = folder.parent().filter(|p| !p.as_os_str().is_empty()) else { return true };
    // Windows may have them in there, all of them.
    let is_cloud = |p: &Path| p.parent() == home && name(p).starts_with("onedrive");
    home.is_some_and(|home| home.starts_with(folder))
        || is_cloud(folder)
        || ((Some(above) == home || is_cloud(above)) && WIDE.contains(&name(folder).as_str()))
}

#[cfg(test)]
mod tests;
