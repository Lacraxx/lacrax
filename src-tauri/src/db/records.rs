//! What the history keeps, as the rest of Lacrax and the window see it.

use super::Decision;
use crate::{
    ai::{Ai, Attached, Chore, Comment, Doing, permissions::AUTO},
    common::{Problem, unless_blank},
    git::{Before, Loose},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Serialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Project {
    pub id: String,
    /// The one of its folder, until the person gives it another.
    pub name: String,
    pub path: String,
    pub is_pinned: bool,
}

/// What the person can keep at the top of its part of the sidebar.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Pinnable {
    Agent,
    Project,
    Task,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Queued,
    Running,
    Permission,
    Question,
    Stopped,
    /// Its AI ran out of plan halfway.
    Limit,
    /// It answered: it goes on when the person writes, and waits for nobody.
    Idle,
}

impl Status {
    /// An agent has it, or is about to.
    pub fn is_open(self) -> bool {
        matches!(self, Self::Queued | Self::Running | Self::Permission)
    }
}

#[derive(Serialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Task {
    pub id: String,
    /// Empty: it is a chat, with no project.
    pub project: String,
    pub title: String,
    /// Its AI or the person gave it its title. Until then, it is what was asked for.
    pub is_named: bool,
    pub status: Status,
    /// What the person is asked for, depending on the status.
    #[cfg_attr(test, ts(type = "Decision | null"))]
    pub decision: Option<Decision>,
    /// Where it works: the folder of its project, or a copy while another agent is at work there.
    pub folder: String,
    /// Its files as they were before it changed them, in the name that git gives to all of them.
    #[serde(skip)]
    pub base: String,
    pub session: String,
    pub session_started: bool,
    /// The last thing that its AI keeps of that session, when the person went back in it.
    #[serde(skip)]
    pub forks_at: String,
    /// Who does it from its last message on. Each turn says whose it was.
    pub ai: Ai,
    /// The agent of the person that does it, if it is not the AI as it comes.
    pub agent: String,
    pub model: String,
    pub actual_model: String,
    pub effort: String,
    pub permissions: String,
    pub tokens: u64,
    /// Those that changed. One that is not text counts no lines.
    pub files: u32,
    pub added: u32,
    pub removed: u32,
    pub created_at: i64,
    /// When it entered this status.
    pub since: i64,
    /// The person had it in front since then.
    pub is_seen: bool,
    pub is_pinned: bool,
    /// In the queue, it does not start before this moment: its AI has no plan left until then.
    pub starts_at: i64,
    /// Near this many tokens its AI sums it up by itself. With 0, as the settings say.
    pub compact_at: u64,
    /// The person wants it summed up as soon as its agent ends.
    pub compacts_next: bool,
    /// Its AI is summing it up right now, out of any turn. What is sent meanwhile waits for it.
    pub is_compacting: bool,
    /// The last thing its agent did, while it works. It is not in the history.
    pub doing: Option<Doing>,
    /// What the command that waits for the person is for, when the window has words for it.
    pub wants: Option<Chore>,
    /// The task that has its folder, when it has to wait for that one to end. Nor is this one.
    pub behind: String,
    /// It ended, and what it did is still in its copy: somebody else changed the same.
    pub is_apart: bool,
    /// How each of the others was the last time that it answered here: it comes back like that.
    pub before: Vec<Choice>,
    /// What its agent left running, also after it answered. It is in a table of its own.
    pub running: Vec<Running>,
}

impl Task {
    pub fn is_chat(&self) -> bool {
        self.project.is_empty()
    }
}

/// Who answers, and how.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Choice {
    pub ai: Ai,
    pub model: String,
    pub effort: String,
}

/// Somebody that the person put together: a plugin of Claude Code, with a name and a face.
#[derive(Serialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Agent {
    pub id: String,
    pub name: String,
    /// In a word or two, what it is for.
    pub job: String,
    pub about: String,
    /// The person chose its name and its job: no AI changes them.
    #[serde(skip)]
    pub is_named: bool,
    /// What its face is drawn from.
    pub face: String,
    /// The one that does its tasks.
    pub ai: Ai,
    pub model: String,
    pub effort: String,
    pub permissions: String,
    /// Nobody has created it yet: it takes no tasks.
    pub is_draft: bool,
    /// It was deleted. Its name and its face stay in the tasks it did.
    pub is_gone: bool,
    /// It has something for the person to look at.
    pub is_waiting: bool,
    pub is_pinned: bool,
    /// The AI that is putting it together, or changing it, right now.
    pub builder: Option<Ai>,
    /// What acts by itself in it, as the person approved it.
    #[serde(skip)]
    pub approved: String,
    #[serde(skip)]
    pub hooks_off: Vec<String>,
    #[serde(skip)]
    pub proposal: Option<Proposal>,
    #[serde(skip)]
    pub problem: Option<Problem>,
}

impl Agent {
    /// Its name, its job and what is said of it, once this is applied.
    pub fn after<'a>(&'a self, p: &'a Proposal) -> [&'a str; 3] {
        // What the person left blank is still up to its AI.
        let own = |new: &'a str, old: &'a str| {
            if self.is_named { unless_blank(old, new) } else { unless_blank(new, old) }
        };
        [own(&p.name, &self.name), own(&p.job, &self.job), unless_blank(&p.about, &self.about)]
    }
}

/// What an AI would change in an agent. Nothing of it is there until the person applies it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Proposal {
    pub id: String,
    pub name: String,
    pub job: String,
    pub about: String,
    /// Each file whole, or nothing if it goes away.
    pub files: BTreeMap<String, Option<String>>,
}

/// Something that the person asked of an agent, and what the AI that builds it answered.
#[derive(Clone, Debug)]
pub struct AgentTurn {
    pub id: String,
    pub agent: String,
    pub ai: Ai,
    pub instruction: String,
    pub answer: String,
    pub pid: u32,
    pub started_at: u64,
    pub closed: bool,
    pub asked_at: i64,
    pub images: u32,
    /// As they were kept for its AI: a file, by its copy.
    pub attached: Vec<Attached>,
    /// What it wrote, as the window reads it.
    pub made: Value,
}

/// An instruction that the person keeps to ask for it again.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SavedTask {
    pub id: String,
    pub name: String,
    pub instruction: String,
    pub project: String,
    pub ai: Ai,
    /// Empty: that AI, as it comes.
    pub agent: String,
}

/// A command that an agent left running by itself: a server, or something long.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Running {
    /// The name that its AI gives to it.
    pub id: String,
    pub command: String,
    /// Where it can be seen, if it has said it: "localhost:5173".
    pub address: String,
    pub since: i64,
    #[serde(skip)]
    pub task: String,
    #[serde(skip)]
    pub turn: String,
    /// The file where its AI leaves what it says.
    #[serde(skip)]
    pub output: String,
    #[serde(skip)]
    pub pid: u32,
    #[serde(skip)]
    pub started_at: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Turn {
    pub id: String,
    /// Who answers it, and how.
    pub ai: Ai,
    pub model: String,
    pub effort: String,
    pub instruction: String,
    pub images: u32,
    pub attached: Vec<Attached>,
    pub comments: Vec<Comment>,
    pub pid: u32,
    pub started_at: u64,
    pub closed: bool,
    pub asked_at: i64,
    /// The files of its folder right before it, as git keeps them. Empty: nobody kept them.
    pub point: String,
    /// The commit that the folder was on then.
    pub base: String,
    /// Those that its agent changed, each one as it was before. Known once it is closed.
    pub own: Vec<Before>,
    /// The time that the person went back to before it. Empty: it is part of the conversation.
    pub aside: String,
    /// Where its agent worked, if it was not in the folder of the project.
    pub copy: String,
    /// The files where two changes met: nobody asked for this turn, which puts them together.
    pub clash: Vec<String>,
    /// The answers it had given when it ended, if its AI stays for what it left running. Or 0.
    pub rests: u32,
    /// It ended once, and its AI went on by itself: what came in between is not all of the agent.
    pub woke: bool,
}

/// An AI that was opened only to sum up a conversation.
#[derive(Clone, Debug, Default)]
pub struct Compaction {
    pub id: String,
    pub task: String,
    /// The turn it comes after.
    pub place: String,
    pub ai: Ai,
    pub pid: u32,
    pub started_at: u64,
    pub closed: bool,
    pub asked_at: i64,
}

/// A time that the person went back, with what was put aside and how everything was then.
#[derive(Clone, Debug, Default)]
pub struct Rewind {
    pub id: String,
    pub task: String,
    /// The turn it comes after. Empty: it went back to the very start.
    pub place: String,
    pub point: String,
    /// The files that it went to. If Lacrax closes halfway, any other ones are of the person.
    pub goes_to: String,
    /// The commit that the folder was on.
    pub base: String,
    pub session: String,
    pub session_started: bool,
    pub forks_at: String,
    /// Those that it changed in the folder.
    pub files: u32,
    pub created_at: i64,
    /// What its agent had in a copy, that never got to the folder.
    pub apart: Option<Apart>,
}

/// The files of a copy, what they came from and the first turn that worked in it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Apart {
    pub tree: String,
    pub base: String,
    pub turn: String,
    /// What git does not keep, which waits in the folder of that turn: how it was, and how it is.
    #[serde(default)]
    pub loose: Vec<Loose>,
}

/// A file that the person has seen in the changes of a task, and which version of it.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SeenFile {
    pub path: String,
    /// Empty: it was gone.
    pub version: String,
}

/// When a check is for a task.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum When {
    #[default]
    Always,
    /// Only if a file in one of its places changed.
    Paths,
    Asked,
}

/// One way to know whether the work in a project is good, as the person approved it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default)]
pub struct Check {
    pub name: String,
    /// It is run just as it is written here, at the top of the project.
    pub command: String,
    pub when: When,
    /// Folders, which end in "/", or whole files.
    pub paths: Vec<String>,
    pub why: String,
}

/// The checks that an AI proposes. None of them runs until the person applies them.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default)]
pub struct CheckProposal {
    pub checks: Vec<Check>,
    /// What it says when there is little to check with.
    pub note: String,
    pub has_tests: bool,
    /// What the person asked to change, and how the checks were then.
    pub asked: String,
    pub before: Vec<Check>,
    /// The files that it was shown.
    pub read: Vec<String>,
    pub by: Ai,
}

/// An AI that is looking at a project right now, to propose how it is checked.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CheckAsking {
    pub turn: String,
    pub pid: u32,
    pub started_at: u64,
    pub asked_at: i64,
    pub by: Ai,
    pub asked: String,
    pub before: Vec<Check>,
    pub read: Vec<String>,
}

/// How a project is checked, and what an AI proposes for it.
#[derive(Clone, Debug, Default)]
pub struct Checks {
    pub project: String,
    pub list: Vec<Check>,
    /// Since when they run by themselves as a task ends. With 0, only when the person says so.
    pub alone_since: i64,
    pub proposal: Option<CheckProposal>,
    pub problem: Option<Problem>,
    pub asking: Option<CheckAsking>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum StepState {
    #[default]
    Waiting,
    Running,
    Passed,
    Failed,
    /// It was stopped, or it took too long: nobody knows how it would have ended.
    Unfinished,
}

/// One of the commands of a run, and how it went.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Step {
    pub command: String,
    pub state: StepState,
    pub started_at: i64,
    pub seconds: u32,
}

/// The checks of a task that ran together, by Lacrax or by its agent.
#[derive(Clone, Debug, Default)]
pub struct CheckRun {
    pub id: String,
    pub task: String,
    /// The turn whose work they looked at.
    pub turn: String,
    /// The files they looked at, by the name that git gives to all of them. Others are not checked.
    pub tree: String,
    pub by_agent: bool,
    pub pid: u32,
    pub started_at: u64,
    pub closed: bool,
    pub steps: Vec<Step>,
    /// Files that were there and changed while they ran: what they say is not of these.
    pub moved: Vec<String>,
    pub created_at: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default)]
pub struct Settings {
    pub theme: String,
    pub language: String,
    pub density: String,
    /// Who does the new tasks. The model and the effort are its own.
    pub ai: Ai,
    pub model: String,
    pub effort: String,
    /// Near how many tokens a conversation is summed up by itself. With 0, where its AI does it.
    pub compact_at: u64,
    pub permissions: String,
    pub permission_hours: u64,
    pub editor: String,
    pub claude: String,
    pub codex: String,
    /// GitHub CLI, when it is not where it is looked for.
    pub gh: String,
    /// The one that the person speaks to, as the window calls it. Empty: the one of the system.
    pub microphone: String,
    pub notify_decision: bool,
    pub notify_done: bool,
    pub notify_error: bool,
    pub check_updates: bool,
    /// Closing the window leaves Lacrax next to the clock.
    pub stay_open: bool,
    pub sidebar_width: u32,
    /// What opens on the right of a page.
    pub panel_width: u32,
    /// What changed in a task, next to its chat. Code asks for more room than the rest.
    pub review_width: u32,
    /// The parts of the window that are folded. Not an enum: a new one would reset every setting.
    pub folded: Vec<String>,
    /// What was explained already, or put away for good. Not an enum either.
    pub seen: Vec<String>,
    /// The changes of a task in two columns: before and now.
    pub two_columns: bool,
}

/// One of the accounts of the person with an AI, by the name that they or its email gave it.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct NamedAccount {
    pub ai: Ai,
    /// Empty until it is known whose it is.
    pub name: String,
    /// Of whom it was when it got that name: with somebody else signed in, it is not theirs.
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub is_gone: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            language: "system".into(),
            density: "comfortable".into(),
            ai: Ai::CLAUDE,
            model: "opus".into(),
            effort: String::new(),
            compact_at: 0,
            permissions: AUTO.into(),
            permission_hours: 24,
            editor: "code".into(),
            claude: String::new(),
            codex: String::new(),
            gh: String::new(),
            microphone: String::new(),
            notify_decision: true,
            notify_done: true,
            notify_error: true,
            check_updates: true,
            stay_open: true,
            sidebar_width: 236,
            panel_width: 324,
            review_width: 500,
            folded: Vec::new(),
            seen: Vec::new(),
            two_columns: false,
        }
    }
}

#[derive(Serialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct AllowedCommand {
    pub project: String,
    pub command: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_of_a_newer_lacrax_are_not_lost_for_one_ai() {
        let read = |text: &str| serde_json::from_str::<Settings>(text).unwrap();
        let newer = read(r#"{"theme": "light", "ai": "gemini"}"#);
        assert_eq!((newer.theme.as_str(), newer.ai), ("light", Ai::CLAUDE));
        assert_eq!(read(r#"{"ai": "codex"}"#).ai, Ai::CODEX);
        assert_eq!(read("{}").ai, Ai::CLAUDE, "those of before there were two");
    }
}
