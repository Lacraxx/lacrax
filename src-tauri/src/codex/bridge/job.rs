//! What Lacrax leaves on disk for the program that stays with a turn.

use crate::{
    ai::{Launch, Run},
    common::write_whole,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    io,
    path::{Path, PathBuf},
};

/// What a turn needs, left on disk for the program that stays with it.
#[derive(Serialize, Deserialize)]
pub(crate) struct Job {
    pub(super) codex: PathBuf,
    pub(super) folder: PathBuf,
    /// Empty when the conversation starts here.
    pub(super) session: String,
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
    pub(crate) fn of(codex: &Path, l: &Launch) -> Self {
        Self {
            codex: codex.into(),
            folder: l.folder.into(),
            session: if l.is_new { String::new() } else { l.session.into() },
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
        self.plugin.as_ref().map(|plugin| plugin.join("skills")).filter(|skills| skills.exists())
    }

    pub(crate) fn leave(&self, run: &Run) -> io::Result<()> {
        write_whole(&run.job(), json!(self).to_string().as_bytes())
            .map_err(|e| io::Error::other(e.detail))
    }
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
