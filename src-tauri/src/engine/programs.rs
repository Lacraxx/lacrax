//! The programs that winget brings when the person presses it, and stopping one halfway.

use super::Engine;
use crate::{
    ai,
    common::{Reason, Res, lock, winget},
    git,
};
use std::{cell::Cell, path::Path};

impl Engine {
    /// `has_come` is told what winget said, and says what there is: that is what counts.
    pub(super) fn bring<T>(
        &self,
        winget: &Path,
        package: &'static str,
        more: &[&str],
        has_come: impl FnOnce(Res<()>) -> Res<T>,
    ) -> Res<T> {
        let has_opened = Cell::new(false);
        let opened = |pid| {
            lock(&self.installing).push((package, pid, ai::since(pid)));
            has_opened.set(true);
        };
        let come = has_come(winget::run(winget, "install", package, more, opened));
        let mut installing = lock(&self.installing);
        // Whoever stops it takes it out of here, up to the last moment.
        let was_stopped = has_opened.get() && !installing.iter().any(|(own, ..)| *own == package);
        installing.retain(|(own, ..)| *own != package);
        if was_stopped { Err(Reason::StoppedByPerson.into()) } else { come }
    }

    pub(super) fn stop_bringing(&self, package: &str) {
        let mut installing = lock(&self.installing);
        let own: Vec<_> = installing.extract_if(.., |(own, ..)| *own == package).collect();
        drop(installing);
        for (_, pid, since) in own {
            ai::stop(pid, since);
        }
    }

    /// Only for this person: that way Windows asks for no permission.
    pub fn install_git(&self) -> Res<()> {
        self.install_git_with(&winget::locate().ok_or(Reason::InstallerMissing)?)
    }

    pub fn install_git_with(&self, winget: &Path) -> Res<()> {
        self.bring(winget, git::PACKAGE, &["--scope", "user"], |brought| {
            git::version().map(drop).map_err(|e| brought.err().unwrap_or(e))
        })
    }

    pub fn stop_installing_git(&self) {
        self.stop_bringing(git::PACKAGE);
    }
}
