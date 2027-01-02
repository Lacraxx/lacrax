//! What went wrong, by its name: the window says it in the person's language.

use serde::{Deserialize, Serialize};
use std::fmt::Display;

/// Each one has its text in `src/utils/problems.ts`: without it, the window does not compile.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Unexpected,
    HomeUnavailable,
    HistoryError,
    HistoryUnreadable,
    HistoryDamaged,
    HistoryNewer,
    HistoryBackup,
    HistoryMigration,
    ProjectMissing,
    ProjectNotSaved,
    /// An agent is at work in it.
    ProjectInUse,
    /// That account of an AI is not in Lacrax any more.
    AccountGone,
    /// An agent is at work with it.
    AccountInUse,
    AccountNotAdded,
    AccountNotRemoved,
    TaskMissing,
    TaskEmpty,
    TaskBusy,
    TaskOpen,
    TaskNotPrepared,
    TaskNotDeleted,
    PromptEmpty,
    PromptNotSaved,
    ImageType,
    ImageDamaged,
    AttachedTooBig,
    AttachedNotText,
    AttachedTooLong,
    PermissionMode,
    RequestGone,
    LineGone,
    KeysNotKept,
    FileNotSaved,
    FileUnreadable,
    FileOutside,
    FileTooBig,
    FileBinary,
    GitMissing,
    GitFailed,
    /// The folder of a project, or the one that was chosen.
    FolderGone,
    /// Everything of the person, or of the computer: not one project.
    FolderTooWide,
    /// Another agent is at work in the same folder.
    FolderBusy,
    /// How the files were before that message was not kept.
    PointMissing,
    /// Since then what others did came to the same files: going back would undo that too.
    BranchMovedOn,
    /// Another program has it open.
    FileInUse,
    NotGoneBack,
    /// What it did in a copy and what others did in the folder are not together yet.
    ClashLeft,
    GithubMissing,
    GithubSignedOut,
    GithubSilent,
    GithubFailed,
    ClaudeMissing,
    ClaudeMoved,
    ClaudeNotOpened,
    ClaudeSilent,
    ClaudeError,
    ClaudeSignedOut,
    ClaudeNotUpdated,
    CodexMissing,
    CodexMoved,
    CodexNotOpened,
    CodexSilent,
    CodexError,
    CodexSignedOut,
    /// It would not ask for every permission: nothing was started.
    CodexUnguarded,
    /// winget, which comes with Windows, is not on this PC.
    InstallerMissing,
    /// It could not bring the program of an AI, nor a newer one.
    NotInstalled,
    AgentMissing,
    AgentBusy,
    /// It is only a proposal: nobody has created it yet.
    AgentDraft,
    /// What it wrote is not something to build an agent with.
    AgentUnclear,
    /// A file that is not one of those of an agent, or not how it should be.
    AgentInvalid,
    /// It would act without asking.
    AgentUnsafe,
    /// What acts by itself is not what the person approved.
    AgentChanged,
    /// What an AI proposed to check a project with is not a list that can be read.
    ChecksUnclear,
    /// What an AI wrote for the person to use cannot be read.
    WordsUnclear,
    /// A command with something in it that is not seen when it is read.
    CheckNotPlain,
    ProcessClosed,
    StoppedByPerson,
    EditorMissing,
    LinkInvalid,
    LinkFailed,
    NoticeFailed,
    /// The engine or the model that hear the person could not come.
    VoiceNotBrought,
    VoiceNoRoom,
    /// It fell while it was hearing, also with only the processor.
    VoiceFailed,
    UpdateUnknown,
    UpdateGone,
    UpdateOffline,
    UpdateUnsigned,
    UpdateFailed,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Problem {
    pub reason: Reason,
    /// What the system or an AI answered, as it came.
    pub detail: String,
}

impl Reason {
    pub fn with(self, detail: impl Display) -> Problem {
        Problem { reason: self, detail: detail.to_string() }
    }
}

impl From<Reason> for Problem {
    fn from(reason: Reason) -> Self {
        reason.with("")
    }
}
