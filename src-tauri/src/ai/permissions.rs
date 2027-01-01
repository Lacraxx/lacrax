//! A permission waits on disk and outlives the window. Any failure or silence is a no.

use super::{Chore, Run, known, leaving::leaves};
use crate::common::{Reason, Res, truncate_text, write_whole};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    ops::Not,
    path::Path,
    thread::sleep,
    time::{Duration, Instant},
};
use uuid::Uuid;

/// How much it does before asking, by the name that Claude Code gives to each.
pub const ASK: &str = "default";
/// Alone: a reviewer of its AI looks at each step, and what leaves this computer is asked for.
pub const AUTO: &str = "auto";
/// Everything, with nobody to ask. Only a person chooses it.
pub const FREE: &str = "bypassPermissions";
pub const PLAN: &str = "plan";

/// What it wants to do. The window has a title for each.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum RequestKind {
    Command,
    Edit,
    Write,
    Delete,
    /// Several files at once.
    Changes,
    Read,
    WebPage,
    WebSearch,
    Plan,
    Tool,
}

/// Who left an action undone.
#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum Denier {
    Person,
    Time,
    /// Lacrax: it was of the folder of the person, and its agent works in a copy.
    Place,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct PermissionRequest {
    pub id: String,
    pub kind: RequestKind,
    /// What is being approved, whole: a command, a change or an address.
    pub code: String,
    pub detail: String,
    /// The same in a few words, for a notice.
    pub subject: String,
    /// An edit that changes every match in the file, and not only the one it shows.
    pub everywhere: bool,
    /// The folder where a command would run, when it is not the one of the task.
    pub outside: String,
    /// Only for commands: this exact one, which the person may have let through for good.
    pub command: Option<String>,
    /// It takes work out of this computer. Not written when it does not: as before it was told.
    #[serde(default, skip_serializing_if = "Not::not")]
    pub leaves: bool,
    /// It is decided each time: the person cannot say that from now on it goes on alone.
    #[serde(default, skip_serializing_if = "Not::not")]
    pub once: bool,
}

impl PermissionRequest {
    pub fn new(id: String, kind: RequestKind, code: String, detail: String) -> Self {
        // The lines of an edit say nothing in a notice: there, its file.
        let is_file = matches!(
            kind,
            RequestKind::Edit | RequestKind::Write | RequestKind::Delete | RequestKind::Changes
        );
        let subject = truncate_text(if is_file { &detail } else { &code }, 180);
        let command = (kind == RequestKind::Command).then(|| code.clone());
        let leaves = command.as_deref().is_some_and(leaves);
        let (everywhere, once, outside) = (false, false, String::new());
        Self { id, kind, code, detail, subject, everywhere, outside, command, leaves, once }
    }

    /// What its command is for. It is not kept: after an update, it would look like another one.
    pub(crate) fn chore(&self) -> Option<Chore> {
        (self.kind == RequestKind::Command).then(|| known::chore(&self.code))?
    }

    /// `mode` is the one it was working in when it asked for this.
    pub fn asked_in(self, mode: &str) -> Self {
        // One that plans has to stop at its plan, and in the other modes there is nothing to say.
        Self { once: mode != ASK || self.kind == RequestKind::Plan || self.leaves, ..self }
    }
}

// The agent reads them, and with Claude they come back as the result of the action.
pub const DENIED: &str = "The person denied this permission.";
const ASKS: &str = " They ask you to do this instead: ";
pub const EXPIRED: &str = "Nobody answered in time, so the permission was denied.";
const ELSEWHERE: &str =
    "That is in the folder where another agent is at work now, and you work in a copy of it.";

/// Who denied an action, and what the person asked for instead.
pub fn denial(result: &str) -> Option<(Denier, &str)> {
    if result.starts_with(EXPIRED) {
        return Some((Denier::Time, ""));
    }
    if result.starts_with(ELSEWHERE) {
        return Some((Denier::Place, ""));
    }
    let rest = result.strip_prefix(DENIED)?;
    Some((Denier::Person, rest.strip_prefix(ASKS).unwrap_or_default()))
}

pub enum Answer {
    /// `always`: and from now on it goes on alone.
    Allowed { always: bool },
    /// With what the agent is told.
    Denied(String),
}

fn read_answer(response: &Path) -> Result<Answer, String> {
    let bytes = fs::read(response).map_err(|e| e.to_string())?;
    let r: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    Ok(if r["allow"] == true {
        Answer::Allowed { always: r["always"] == true }
    } else {
        Answer::Denied(r["message"].as_str().unwrap_or(DENIED).to_owned())
    })
}

/// Leaves a request on disk and waits for the person, until its time ends or `is_gone`.
pub fn ask(
    run: &Run,
    deadline: Duration,
    request: &[u8],
    is_gone: impl Fn() -> bool,
) -> Result<Answer, String> {
    let (id, dir) = (Uuid::new_v4(), run.permissions());
    write_whole(&dir.join(format!("{id}.request.json")), request).map_err(|e| e.detail)?;
    let response = dir.join(format!("{id}.response.json"));
    let started_at = Instant::now();
    loop {
        if response.exists() {
            return read_answer(&response);
        }
        if run.done().exists() {
            return Err("the task already ended".into());
        }
        if started_at.elapsed() >= deadline || is_gone() {
            // It stops waiting on the window too. An answer that comes right now is the one.
            let denied = json!({"allow": false, "message": EXPIRED}).to_string();
            let left =
                fs::File::create_new(&response).and_then(|mut f| f.write_all(denied.as_bytes()));
            return match left {
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => read_answer(&response),
                _ => Ok(Answer::Denied(EXPIRED.into())),
            };
        }
        sleep(Duration::from_millis(200));
    }
}

/// What the person let through in a turn, as its AI asked for it, the oldest first.
pub fn allowed(run: &Run) -> Vec<Value> {
    let read = |path: &Path| serde_json::from_slice::<Value>(&fs::read(path).ok()?).ok();
    let dir = run.permissions();
    let mut all: Vec<_> = fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let id = e.file_name().to_str()?.strip_suffix(".request.json")?.to_owned();
            let answer = read(&dir.join(format!("{id}.response.json")))?;
            let when = e.metadata().and_then(|m| m.modified()).ok()?;
            (answer["allow"] == true).then_some((when, id, e.path()))
        })
        .collect();
    all.sort();
    all.iter().filter_map(|(_, _, path)| read(path)).collect()
}

/// The oldest request without an answer, as its AI sent it.
pub fn pending(run: &Run) -> Option<(String, Value)> {
    let dir = run.permissions();
    fs::read_dir(&dir)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let id = e.file_name().to_str()?.strip_suffix(".request.json")?.to_owned();
            let unanswered = !dir.join(format!("{id}.response.json")).exists();
            unanswered.then_some((e.metadata().and_then(|m| m.modified()).ok()?, id, e.path()))
        })
        .min()
        .and_then(|(_, id, path)| Some((id, serde_json::from_slice(&fs::read(path).ok()?).ok()?)))
}

/// `always` only counts with a yes.
pub fn answer(run: &Run, id: &str, allow: bool, message: Option<&str>, always: bool) -> Res<()> {
    let message = message.map(str::trim).filter(|m| !m.is_empty());
    let text = message.map(|m| format!("{DENIED}{ASKS}{m}"));
    give(run, id, &json!({"allow": allow, "message": text, "always": allow && always}))
}

/// A no that is of nobody: what it asked for is in its copy too, and there it can do it.
pub fn turn_back(run: &Run, id: &str, copy: &str) -> Res<()> {
    let text = format!("{ELSEWHERE} Do the same with its path in {copy}, which has all the files.");
    give(run, id, &json!({"allow": false, "message": text}))
}

fn give(run: &Run, id: &str, answer: &Value) -> Res<()> {
    let id = Uuid::parse_str(id).map_err(|_| Reason::RequestGone)?;
    let dir = run.permissions();
    let response = dir.join(format!("{id}.response.json"));
    // Also when it ran out of time: whoever asked already went on without it.
    if !dir.join(format!("{id}.request.json")).exists() || response.exists() {
        return Err(Reason::RequestGone.into());
    }
    write_whole(&response, answer.to_string().as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::TestFolder;

    #[test]
    fn a_denial_is_recognized_when_it_comes_back() {
        let asked = format!("{DENIED}{ASKS}No");
        assert_eq!(denial(&asked), Some((Denier::Person, "No")));
        assert_eq!(denial(DENIED), Some((Denier::Person, "")));
        assert_eq!(denial(EXPIRED), Some((Denier::Time, "")));
        assert_eq!(denial(&format!("{ELSEWHERE} More")), Some((Denier::Place, "")));
        assert_eq!(denial("Exit code 1"), None);
    }

    #[test]
    fn what_ran_out_of_time_is_denied_and_no_longer_waits() {
        let folder = TestFolder::new();
        let run = Run::new(&*folder);
        fs::create_dir_all(run.permissions()).unwrap();
        for (deadline, is_gone) in [(Duration::ZERO, false), (Duration::from_secs(60), true)] {
            let answer = ask(&run, deadline, b"{}", || is_gone).unwrap();
            assert!(matches!(answer, Answer::Denied(why) if why == EXPIRED));
            assert!(pending(&run).is_none(), "the next one would stay hidden behind it");
        }
    }

    #[test]
    fn an_answer_that_comes_late_is_refused() {
        let folder = TestFolder::new();
        let run = Run::new(&*folder);
        fs::create_dir_all(run.permissions()).unwrap();
        ask(&run, Duration::ZERO, b"{}", || false).unwrap();
        let file = fs::read_dir(run.permissions()).unwrap().flatten().next().unwrap().file_name();
        let id = file.to_str().unwrap().split('.').next().unwrap().to_owned();
        assert_eq!(answer(&run, &id, true, None, false).unwrap_err().reason, Reason::RequestGone);
    }
}
