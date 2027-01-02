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
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;
use std::{
    fmt::{self, Display, Formatter},
    path::{Path, PathBuf},
    process::Child,
};

#[derive(Serialize, Deserialize, Clone, Copy, Default, Debug, PartialEq, Eq)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum AiKind {
    #[default]
    Claude,
    Codex,
}

/// Who works: an AI with one of its accounts. With another one it has another plan and memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(type = "AiKind | `${AiKind}-${number}`"))]
pub struct Ai {
    pub kind: AiKind,
    /// The first one is the one that its program opens by itself.
    pub account: u16,
}

impl Default for Ai {
    fn default() -> Self {
        Self::CLAUDE
    }
}

/// "claude", and "claude-2" with the second account.
impl Display for Ai {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        let kind = match self.kind {
            AiKind::Claude => "claude",
            AiKind::Codex => "codex",
        };
        if self.account == 1 { f.write_str(kind) } else { write!(f, "{kind}-{}", self.account) }
    }
}

impl Serialize for Ai {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.collect_str(self)
    }
}

/// The settings of a newer Lacrax may name another one: that must not lose the rest of them.
impl<'de> Deserialize<'de> for Ai {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        Ok(Self::from_text(&String::deserialize(from)?).unwrap_or_default())
    }
}

/// The program of an AI, and with which account it is opened.
#[derive(Clone, Debug)]
pub struct Profile {
    pub path: PathBuf,
    /// Where it keeps that account. Nothing: where it keeps the first one, as the person has it.
    pub home: Option<PathBuf>,
}

impl Ai {
    pub const CLAUDE: Self = Self { kind: AiKind::Claude, account: 1 };
    pub const CODEX: Self = Self { kind: AiKind::Codex, account: 1 };
    /// With the account that each program opens by itself.
    pub const ALL: [Self; 2] = [Self::CLAUDE, Self::CODEX];

    /// As whoever reads it knows it.
    pub fn name(self) -> &'static str {
        match self.kind {
            AiKind::Claude => "Claude",
            AiKind::Codex => "Codex",
        }
    }

    pub fn from_text(text: &str) -> Option<Self> {
        let (kind, account) = match text.split_once('-') {
            Some((kind, account)) => (kind, account.parse().ok().filter(|n| *n > 1)?),
            None => (text, 1),
        };
        let first = Self::ALL.into_iter().find(|ai| ai.to_string() == kind)?;
        Some(Self { account, ..first })
    }

    /// The same AI with the account that its program opens by itself.
    pub fn first(self) -> Self {
        Self { account: 1, ..self }
    }

    /// The path chosen in settings or, without one, the first found on this machine.
    pub fn locate(self, chosen: &str) -> Res<PathBuf> {
        match self.kind {
            AiKind::Claude => claude::locate(chosen),
            AiKind::Codex => codex::locate(chosen),
        }
    }

    pub fn version(self, program: &Profile) -> Res<String> {
        match self.kind {
            AiKind::Claude => claude::version(program),
            AiKind::Codex => codex::version(program),
        }
    }

    /// A few words for a conversation, by what the person wrote. Nothing: it has no subject yet.
    pub fn title(self, program: &Profile, folder: &Path, said: &str) -> Res<Option<String>> {
        match self.kind {
            AiKind::Claude => claude::title(program, folder, said),
            AiKind::Codex => codex::title(program, folder, said),
        }
    }

    /// It gives one to a greeting too, which says nothing of what comes after.
    pub fn titles_greetings(self) -> bool {
        self.kind == AiKind::Claude
    }

    /// How many days ago it brought its version, when that is up to it.
    pub fn age(self, program: &Path) -> Option<u32> {
        // Its app brings it.
        if self.kind == AiKind::Codex && !winget::brought(program) {
            return None;
        }
        let brought = program.metadata().and_then(|m| m.modified()).ok()?;
        Some((brought.elapsed().ok()?.as_secs() / 86400) as u32)
    }

    /// How winget calls its program.
    pub(crate) fn package(self) -> &'static str {
        match self.kind {
            AiKind::Claude => claude::PACKAGE,
            AiKind::Codex => codex::PACKAGE,
        }
    }

    pub fn update(self, program: &Profile, folder: &Path) -> Res<()> {
        match self.kind {
            AiKind::Claude => claude::update(program, folder),
            AiKind::Codex => Ok(()),
        }
    }

    /// Whose account it is, its models and what is left of the plan, without spending any.
    pub fn account(self, program: &Profile, folder: &Path) -> Res<(Account, Vec<Limit>)> {
        match self.kind {
            AiKind::Claude => claude::account(program, folder),
            AiKind::Codex => codex::account(program, folder),
        }
    }

    /// Its program signs in, in a window of its own: Lacrax neither sees it nor takes part.
    pub fn sign_in(self, program: &Profile) -> Res<Option<Child>> {
        match self.kind {
            AiKind::Claude => claude::sign_in(program),
            AiKind::Codex => codex::sign_in(program),
        }
    }

    /// Its program forgets that account on this computer. Only those that Lacrax added.
    pub fn sign_out(self, program: &Profile) -> Res<()> {
        match self.kind {
            AiKind::Claude => claude::sign_out(program),
            AiKind::Codex => codex::sign_out(program),
        }
    }

    /// Launches a turn that outlives Lacrax. `helper` is the copy of this program that serves it.
    pub fn launch(self, program: &Profile, helper: &Path, l: &Launch) -> Res<(u32, u64)> {
        match self.kind {
            AiKind::Claude => claude::launch(program, helper, l),
            AiKind::Codex => codex::launch(program, helper, l),
        }
    }

    /// The last thing that it keeps of a turn, by the name it gave it. Nothing: it kept none.
    pub fn last_kept(
        self,
        program: &Profile,
        folder: &Path,
        session: &str,
        turn: &[String],
        ended_well: bool,
    ) -> Res<Option<String>> {
        match self.kind {
            // Stopped at once, it may not have written down the last things it said.
            AiKind::Claude if !ended_well => claude::last_kept(program, folder, session, turn),
            _ => Ok(turn.last().cloned()),
        }
    }

    /// How full a conversation is, without spending any plan. Nothing: it only says it as it works.
    pub fn context(self, program: &Profile, of: &Kept) -> Res<Option<Context>> {
        match self.kind {
            AiKind::Claude => claude::context(program, of).map(Some),
            AiKind::Codex => Ok(None),
        }
    }

    /// How an agent is told which skills it has. `own` are their folders, inside `place`.
    pub fn about_skills(self, plugin: &str, own: &[&str], place: &str) -> String {
        match self.kind {
            AiKind::Claude => claude::plugin::about_skills(plugin, own, place),
            AiKind::Codex => codex::about_skills(plugin, own, place),
        }
    }

    pub(crate) fn on_event(self, reader: &mut EventReader, e: &Value) {
        match self.kind {
            AiKind::Claude => claude::on_event(reader, e),
            AiKind::Codex => codex::on_event(reader, e),
        }
    }

    /// Whether this action is the one that a permission was asked for.
    pub(crate) fn is_about(self, asked: &Value, folder: &str, action: &Message) -> bool {
        match self.kind {
            AiKind::Claude => claude::is_about(asked, folder, action),
            AiKind::Codex => codex::is_about(asked, action),
        }
    }

    /// The permission that waits in a turn, if there is one.
    pub fn pending(self, run: &Run, folder: &Path) -> Option<PermissionRequest> {
        let (id, asked) = permissions::pending(run)?;
        Some(match self.kind {
            AiKind::Claude => claude::permissions::describe(id, &asked, folder),
            AiKind::Codex => codex::describe(id, &asked, folder),
        })
    }

    /// Its account has no session, and nothing it is asked for gets through.
    pub fn signed_out(self) -> Reason {
        match self.kind {
            AiKind::Claude => Reason::ClaudeSignedOut,
            AiKind::Codex => Reason::CodexSignedOut,
        }
    }

    /// What it said when it failed, as it came.
    pub fn said(self, text: &str) -> Problem {
        let reason = match self.kind {
            AiKind::Claude => Reason::ClaudeError,
            AiKind::Codex => Reason::CodexError,
        };
        reason.with(truncate_text(text.trim(), 400))
    }
}
