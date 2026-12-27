//! What git has ready in a copy, in its own index or in one apart that leaves that one alone.

use super::{ask, command, copies, said};
use crate::common::{Reason, Res};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(super) struct Index<'a> {
    copy: &'a Path,
    apart: Option<PathBuf>,
}

impl<'a> Index<'a> {
    pub(super) fn own(copy: &'a Path) -> Self {
        Self { copy, apart: None }
    }

    /// Starts as its own: what git already read of each file, it does not read again.
    pub(super) fn apart(copy: &'a Path) -> Res<Self> {
        let own = copy.join(ask(copy, &["rev-parse", "--git-path", "index"])?);
        let apart = own.with_file_name(format!("lacrax-{}", uuid::Uuid::new_v4()));
        if own.exists() {
            fs::copy(own, &apart).map_err(|e| Reason::FileNotSaved.with(e))?;
        }
        Ok(Self { copy, apart: Some(apart) })
    }

    pub(super) fn ask(&self, args: &[&str]) -> Res<String> {
        let mut c = command(self.copy);
        if let Some(apart) = &self.apart {
            c.env("GIT_INDEX_FILE", apart);
        }
        let s = c.args(args).output().map_err(|e| Reason::GitMissing.with(e))?;
        Ok(String::from_utf8_lossy(&said(s)?).trim_end_matches(['\r', '\n']).to_owned())
    }

    /// Every file of the copy that git does not ignore.
    pub(super) fn add_all(&self) -> Res<()> {
        // Git names another repository inside without keeping it, or refuses: it stays out.
        let inside: Vec<String> = copies::repos_inside(self.copy)?
            .iter()
            .map(|p| format!(":(top,exclude,literal){p}"))
            .collect();
        let mut add = vec!["-c", "core.safecrlf=false", "add", "--all", "--", "."];
        add.extend(inside.iter().map(String::as_str));
        let is_free = || self.apart.is_none() && copies::unlock(self.copy);
        self.ask(&add).or_else(|e| if is_free() { self.ask(&add) } else { Err(e) }).map(drop)
    }

    /// The agent may have changed what git ignores, but these are the keys of the person.
    pub(super) fn leave_keys_out(&self, repo: &Path, from: &str) -> Res<()> {
        let new =
            ["diff", "--cached", "--name-only", "--no-renames", "--diff-filter=A", "-z", from];
        let is_key = |p: &&str| copies::is_env(p) && copies::is_ignored(repo, p);
        for path in self.ask(&new)?.split('\0').filter(is_key) {
            self.ask(&["rm", "--cached", "--quiet", "--", path])?;
        }
        Ok(())
    }
}

impl Drop for Index<'_> {
    fn drop(&mut self) {
        if let Some(apart) = &self.apart {
            let _ = fs::remove_file(apart);
        }
    }
}
