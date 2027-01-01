//! What every AI has in common, and which ones there are: `claude/` and `codex/`.

mod account;
mod context;
mod diff;
mod known;
pub mod leaving;
mod messages;
pub mod permissions;
pub(crate) mod pipe;
mod process;
mod reader;
pub(crate) mod reads;
mod rules;
mod run;
pub mod said;
mod todos;
pub(crate) mod took;

pub use account::*;
pub use context::*;
pub(crate) use diff::diff_lines;
pub use known::Chore;
pub use messages::*;
pub use process::*;
pub use reader::*;
pub use rules::*;
pub use run::Run;
pub(crate) use todos::Todos;
pub use todos::{Todo, TodoState};

use crate::{
    claude, codex,
    common::{Problem, Reason, Res, truncate_text, winget},
};
use permissions::PermissionRequest;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    process::Child,
};

#[derive(Serialize, Clone, Copy, Default, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Ai {
    #[default]
    Claude,
    Codex,
}

/// The settings of a newer Lacrax may name another one: that must not lose the rest of them.
impl<'de> Deserialize<'de> for Ai {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        Ok(Self::from_text(&String::deserialize(from)?).unwrap_or_default())
    }
}

impl Ai {
    pub const ALL: [Self; 2] = [Self::Claude, Self::Codex];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
        }
    }

    /// As whoever reads it knows it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::Codex => "Codex",
        }
    }

    pub fn from_text(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|ai| ai.as_str() == text)
    }

    /// The path chosen in settings or, without one, the first found on this machine.
    pub fn locate(self, chosen: &str) -> Res<PathBuf> {
        match self {
            Self::Claude => claude::locate(chosen),
            Self::Codex => codex::locate(chosen),
        }
    }

    pub fn version(self, program: &Path) -> Res<String> {
        match self {
            Self::Claude => claude::version(program),
            Self::Codex => codex::version(program),
        }
    }

    /// A few words for a conversation, by what the person wrote. Nothing: it has no subject yet.
    pub fn title(self, program: &Path, folder: &Path, said: &str) -> Res<Option<String>> {
        match self {
            Self::Claude => claude::title(program, folder, said),
            Self::Codex => codex::title(program, folder, said),
        }
    }

    /// How many days ago it brought its version, when that is up to it.
    pub fn age(self, program: &Path) -> Option<u32> {
        // Its app brings it.
        if self == Self::Codex && !winget::brought(program) {
            return None;
        }
        let brought = program.metadata().and_then(|m| m.modified()).ok()?;
        Some((brought.elapsed().ok()?.as_secs() / 86400) as u32)
    }

    /// How winget calls its program.
    pub(crate) fn package(self) -> &'static str {
        match self {
            Self::Claude => claude::PACKAGE,
            Self::Codex => codex::PACKAGE,
        }
    }

    pub fn update(self, program: &Path, folder: &Path) -> Res<()> {
        match self {
            Self::Claude => claude::update(program, folder),
            Self::Codex => Ok(()),
        }
    }

    /// Whose account it is, its models and what is left of the plan, without spending any.
    pub fn account(self, program: &Path, folder: &Path) -> Res<(Account, Vec<Limit>)> {
        match self {
            Self::Claude => claude::account(program, folder),
            Self::Codex => codex::account(program, folder),
        }
    }

    /// Its program signs in, in a window of its own: Lacrax neither sees it nor takes part.
    pub fn sign_in(self, program: &Path) -> Res<Option<Child>> {
        match self {
            Self::Claude => claude::sign_in(program),
            Self::Codex => codex::sign_in(program),
        }
    }

    /// Launches a turn that outlives Lacrax. `helper` is the copy of this program that serves it.
    pub fn launch(self, program: &Path, helper: &Path, l: &Launch) -> Res<(u32, u64)> {
        match self {
            Self::Claude => claude::launch(program, helper, l),
            Self::Codex => codex::launch(program, helper, l),
        }
    }

    /// The last thing that it keeps of a turn, by the name it gave it. Nothing: it kept none.
    pub fn last_kept(
        self,
        program: &Path,
        folder: &Path,
        session: &str,
        turn: &[String],
        ended_well: bool,
    ) -> Res<Option<String>> {
        match self {
            // Stopped at once, it may not have written down the last things it said.
            Self::Claude if !ended_well => claude::last_kept(program, folder, session, turn),
            _ => Ok(turn.last().cloned()),
        }
    }

    /// How full a conversation is, without spending any plan. Nothing: it only says it as it works.
    pub fn context(self, program: &Path, of: &Kept) -> Res<Option<Context>> {
        match self {
            Self::Claude => claude::context(program, of).map(Some),
            Self::Codex => Ok(None),
        }
    }

    /// How an agent is told which skills it has. `own` are their folders, inside `place`.
    pub fn about_skills(self, plugin: &str, own: &[&str], place: &str) -> String {
        match self {
            Self::Claude => claude::plugin::about_skills(plugin, own, place),
            Self::Codex => codex::about_skills(plugin, own, place),
        }
    }

    pub(crate) fn on_event(self, reader: &mut EventReader, e: &Value) {
        match self {
            Self::Claude => claude::on_event(reader, e),
            Self::Codex => codex::on_event(reader, e),
        }
    }

    /// Whether this action is the one that a permission was asked for.
    pub(crate) fn is_about(self, asked: &Value, folder: &str, action: &Message) -> bool {
        match self {
            Self::Claude => claude::is_about(asked, folder, action),
            Self::Codex => codex::is_about(asked, action),
        }
    }

    /// The permission that waits in a turn, if there is one.
    pub fn pending(self, run: &Run, folder: &Path) -> Option<PermissionRequest> {
        let (id, asked) = permissions::pending(run)?;
        Some(match self {
            Self::Claude => claude::permissions::describe(id, &asked, folder),
            Self::Codex => codex::describe(id, &asked, folder),
        })
    }

    /// Its account has no session, and nothing it is asked for gets through.
    pub fn signed_out(self) -> Reason {
        match self {
            Self::Claude => Reason::ClaudeSignedOut,
            Self::Codex => Reason::CodexSignedOut,
        }
    }

    /// What it said when it failed, as it came.
    pub fn said(self, text: &str) -> Problem {
        let reason = match self {
            Self::Claude => Reason::ClaudeError,
            Self::Codex => Reason::CodexError,
        };
        reason.with(truncate_text(text.trim(), 400))
    }
}
