//! Opens the program that stays with a turn, and leaves on disk what it needs to know.

use crate::{
    ai::{self, Launch, Run},
    claude::plugin,
    common::{Reason, Res, no_window, write_whole},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

/// What a turn needs, left on disk for the program that stays with it.
#[derive(Serialize, Deserialize)]
pub(super) struct Job {
    pub(super) codex: PathBuf,
    pub(super) folder: PathBuf,
    /// Empty when the conversation starts here.
    pub(super) session: String,
    /// The last turn of that conversation that this one keeps.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(super) forks_at: String,
    pub(super) model: String,
    pub(super) effort: String,
    pub(super) permissions: String,
    pub(super) seconds: u64,
    pub(super) rules: String,
    /// The files of its agent. It takes its skills and its servers: its hooks do not run here.
    pub(super) plugin: Option<PathBuf>,
    /// What the person gave with their messages.
    pub(super) reads: Vec<PathBuf>,
    pub(super) only_answers: bool,
}

impl Job {
    fn of(codex: &Path, l: &Launch) -> Self {
        Self {
            codex: codex.into(),
            folder: l.folder.into(),
            session: if l.is_new { String::new() } else { l.session.into() },
            forks_at: l.forks_at.into(),
            model: l.model.into(),
            effort: l.effort.into(),
            permissions: l.permissions.into(),
            seconds: l.seconds,
            rules: l.rules.into(),
            plugin: l.plugin.map(Path::to_owned),
            reads: l.reads.into(),
            only_answers: l.only_answers,
        }
    }

    pub(super) fn skills(&self) -> Option<PathBuf> {
        self.plugin.as_deref().and_then(plugin::skills)
    }

    fn leave(&self, run: &Run) -> Res<()> {
        let left = write_whole(&run.job(), json!(self).to_string().as_bytes());
        left.map_err(|e| Reason::TaskNotPrepared.with(e.detail))
    }

    pub(super) fn left_in(run: &Run) -> Res<Self> {
        let left = fs::read(run.job()).map_err(|e| Reason::TaskNotPrepared.with(e))?;
        serde_json::from_slice(&left).map_err(|e| Reason::TaskNotPrepared.with(e))
    }
}

/// Codex leaves as soon as nobody listens to it: `helper`, a copy of Lacrax, stays with it.
pub fn launch(codex: &Path, helper: &Path, l: &Launch) -> Res<(u32, u64)> {
    let failed = |e: std::io::Error| Reason::TaskNotPrepared.with(e);
    fs::create_dir_all(l.run.permissions()).map_err(failed)?;
    Job::of(codex, l).leave(l.run)?;
    let mut c = Command::new(helper);
    no_window(&mut c).arg("codex").arg(l.run.folder()).current_dir(l.folder);
    ai::write_to_files(&mut c, l.run).map_err(failed)?;
    ai::open(&mut c).map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_left_by_another_version_is_read_the_same() {
        let run = Run::new("run");
        let reads = [PathBuf::from("given")];
        let launch = Launch {
            run: &run,
            folder: Path::new("copy"),
            session: "a-session",
            is_new: false,
            forks_at: "",
            model: "gpt",
            effort: "low",
            permissions: "plan",
            seconds: 60,
            rules: "Rules",
            plugin: Some(Path::new("crew")),
            reads: &reads,
            only_answers: false,
        };
        let left = json!({"codex": "codex.exe", "folder": "copy", "session": "a-session",
            "model": "gpt", "effort": "low", "permissions": "plan", "seconds": 60, "rules": "Rules",
            "plugin": "crew", "reads": ["given"], "only_answers": false});
        assert_eq!(json!(Job::of(Path::new("codex.exe"), &launch)), left);
        // One that begins has no conversation to go back to, whatever name it was given.
        let begins = Launch { is_new: true, ..launch };
        assert_eq!(json!(Job::of(Path::new("codex.exe"), &begins))["session"], "");
    }
}
