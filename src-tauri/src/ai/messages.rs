//! What is said in a conversation, whichever AI says it.

use super::{Ai, Chore, Todo, known, permissions::Denier};
use crate::common::{end_of, truncate_text};
use serde::{Deserialize, Serialize};

/// In characters: a conversation goes whole to the window, again and again.
const MOST_OF_A_RESULT: usize = 4000;

#[derive(Serialize, Clone, Copy, Default, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum MessageKind {
    User,
    #[default]
    Text,
    Action,
    /// What the person wrote while it worked.
    Said,
    /// What was put aside when the person went back.
    Aside,
    /// The list that its AI made of its work in this turn.
    Todos,
    /// Its AI summed up all that came before, to go on with more room.
    Compacted,
    /// Somebody else changed the same in these files, one in each line: it puts both together.
    Clash,
    /// Another AI answers from here on, and it read what was said before.
    Switched,
}

/// What an action does. The window says it in the present or in the past.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum Verb {
    Read,
    Edit,
    Write,
    Delete,
    Run,
    Search,
    Open,
    Delegate,
    Use,
    Propose,
}

#[derive(Serialize, Clone, Default, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Message {
    pub kind: MessageKind,
    pub text: String,
    /// Only for an action.
    pub verb: Option<Verb>,
    /// What a command is for, as its AI says it, in its own language.
    pub about: String,
    /// The same, when it is one that the window has words for.
    pub chore: Option<Chore>,
    /// A command that only looks: after it all is as it was.
    pub looks: bool,
    /// How it ended. Of a long one, only its end.
    pub result: String,
    /// How many lines of it came before those.
    pub left_out: u32,
    /// There is only its start or, of what another AI read on coming, only its end.
    pub is_cut: bool,
    /// Who answers it or, when that changes, from here on.
    pub by: Option<Ai>,
    /// How long a command took, in milliseconds, if its AI says it.
    pub took: Option<u32>,
    /// Of a file that it changed, if its AI says it.
    pub lines: Option<Lines>,
    /// How many images the person attached.
    pub images: u32,
    /// The turn that keeps those images.
    pub kept_in: Option<String>,
    /// The files and the folders that went with them.
    pub attached: Vec<Attached>,
    /// What the person said of some lines of the changes.
    pub comments: Vec<Comment>,
    /// Who did not allow it. What the person asked for is in `result`.
    pub denied: Option<Denier>,
    /// The person was asked for it, and let it through.
    pub allowed: bool,
    /// Its agent has not read it yet: with this, the person can take it back.
    pub waiting: Option<String>,
    /// It reads that one when its turn ends, and not between two steps.
    pub goes_next: bool,
    pub error: bool,
    pub live: bool,
    /// Its turn ended before it did.
    pub unfinished: bool,
    /// When the person asked for it, or when it happened. With 0, nobody kept it.
    pub asked_at: i64,
    /// The turn that it began, if the person can go back to before it.
    pub turn: Option<String>,
    pub aside: Option<Aside>,
    pub todos: Vec<Todo>,
    /// Which one of them it is for.
    pub todo: Option<String>,
    /// It is no step of a turn: it came once the one before was over.
    pub between_turns: bool,
    /// Its AI had already answered, and goes on by itself: what it left running has ended.
    pub again: bool,
    #[serde(skip)]
    pub id: String,
    /// How much the turn had said before it.
    #[serde(skip)]
    pub at: u64,
}

/// How many lines a change brought in, and how many it took away.
#[derive(Serialize, Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Lines {
    pub added: u32,
    pub removed: u32,
}

impl Lines {
    /// Of a diff: each line starts with its sign.
    pub(crate) fn of<'a>(diff: impl Iterator<Item = &'a str>) -> Self {
        diff.fold(Self::default(), |all, line| Self {
            added: all.added + u32::from(line.starts_with('+')),
            removed: all.removed + u32::from(line.starts_with('-')),
        })
    }
}

/// All that came after the message that the person went back to, for them to bring it back.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Aside {
    pub id: String,
    pub at: i64,
    /// Those that going back changed.
    pub files: u32,
    pub messages: Vec<Message>,
}

/// What the person says of a line of a file, for whoever changed it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default)]
pub struct Comment {
    pub id: String,
    pub path: String,
    /// Which line it was when the person wrote this, and what it said.
    pub line: u32,
    pub code: String,
    /// Its whole file then, by the name that git gives to it.
    pub version: String,
    pub words: String,
}

/// A file or a folder that the person gave with a message.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Attached {
    pub name: String,
    /// Where it was. What is read of a file is the copy that went with its message.
    pub path: String,
    pub is_folder: bool,
}

impl Message {
    /// An action that begins: how it goes is said later, by its id.
    pub(crate) fn begins(id: &str, verb: Verb, text: String) -> Self {
        let line = if verb == Verb::Run { text.as_str() } else { "" };
        let (chore, looks) = (known::chore(line), known::only_looks(line));
        let (kind, verb) = (MessageKind::Action, Some(verb));
        Self { kind, text, verb, chore, looks, id: id.into(), live: true, ..Default::default() }
    }

    /// What came back of it. How a command went is said at its end.
    pub(crate) fn brings(&mut self, result: &str) {
        (self.result, self.left_out) = end_of(result, MOST_OF_A_RESULT);
        self.is_cut = false;
    }

    /// The same, when all there is of it is its start.
    pub(crate) fn brings_the_start(&mut self, result: &str) {
        (self.result, self.left_out) = (truncate_text(result, MOST_OF_A_RESULT), 0);
        self.is_cut = true;
    }
}

/// What an agent is on, in one line.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Doing {
    pub verb: Verb,
    pub text: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Question {
    pub question: String,
    #[serde(default)]
    pub options: Vec<String>,
}

/// Splits off a closing question. If its JSON is not valid, everything stays as plain text.
pub fn split_question(text: &str) -> (String, Option<Question>) {
    match find_question(text) {
        Some((before, question)) => (before, Some(question)),
        None => (text.to_owned(), None),
    }
}

/// Models dress it up now and then: in bold, inside a code block or over several lines.
fn find_question(text: &str) -> Option<(String, Question)> {
    let is_dressing =
        |s: &str| s.replace("json", "").chars().all(|c| c.is_whitespace() || "*`".contains(c));
    let (before, after) = text.rsplit_once("QUESTION:")?;
    let (open, close) = (after.find('{')?, after.rfind('}')?);
    let line = before.rfind('\n').map_or(0, |i| i + 1);
    if !is_dressing(&before[line..]) || !is_dressing(&after[..open]) {
        return None;
    }
    let question: Question = serde_json::from_str(after.get(open..=close)?).ok()?;
    if question.question.trim().is_empty() || !is_dressing(&after[close + 1..]) {
        return None;
    }
    let mut before = before[..line].trim_end();
    if after[close + 1..].contains("```") && !after[..open].contains("```") {
        before = before.rsplit_once("```").map_or(before, |(text, _)| text.trim_end());
    }
    Some((before.to_owned(), question))
}

/// Where an agent says what is different now, on the last line of its answer.
const CHANGED: &str = "CHANGED:";

/// Without its mark it is one more sentence of the answer, the last one.
pub fn unmarked(text: &str) -> String {
    let text = text.trim_end();
    let (before, last) = text.rsplit_once('\n').unwrap_or(("", text));
    let bare = |s: &str| s.trim_matches(|c: char| c.is_whitespace() || "*`".contains(c)).to_owned();
    match bare(last).strip_prefix(CHANGED) {
        Some(said) if !bare(said).is_empty() => {
            format!("{}\n\n{}", before.trim_end(), bare(said)).trim_start().to_owned()
        }
        _ => text.to_owned(),
    }
}

/// What it has written so far, without what is for Lacrax. It may be only half there.
pub(crate) fn without_marks(partial: &str) -> String {
    let dressing = ['*', '`', ' '];
    let partial = partial.split("QUESTION:").next().unwrap_or_default();
    let (before, line) = partial.split_at(partial.rfind('\n').map_or(0, |i| i + 1));
    let last = line.trim_start_matches(dressing);
    let last = match last.strip_prefix(CHANGED) {
        Some(said) => said.trim_start_matches(dressing),
        None if CHANGED.starts_with(last) => "",
        None => line,
    };
    format!("{before}{last}").trim_end_matches(['*', '`']).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_changed_loses_its_mark_on_the_last_line_and_nowhere_else() {
        for text in [
            "Done.\n\nCHANGED: The dates stay.",
            "Done.\n**CHANGED:** The dates stay.\n",
            "Done.\n`CHANGED: The dates stay.`",
        ] {
            assert_eq!(unmarked(text), "Done.\n\nThe dates stay.", "{text:?}");
        }
        assert_eq!(unmarked("CHANGED: Only this."), "Only this.");
        for text in ["Done.", "CHANGED: it\nBut I went on.", "Done.\nCHANGED:", "It CHANGED: a lot"]
        {
            assert_eq!(unmarked(text), text);
        }
    }

    #[test]
    fn while_it_writes_nobody_reads_what_is_for_lacrax() {
        for (half, seen) in [
            ("C", ""),
            ("CHANGED", ""),
            ("`CHAN", ""),
            ("CHANGED:", ""),
            ("CHANGED: The da", "The da"),
            ("**CHANGED:** The", "The"),
        ] {
            assert_eq!(without_marks(&format!("Done.\n\n{half}")), format!("Done.\n\n{seen}"));
        }
        for text in ["Done.\nCan it?", "CHANGELOG is", "Half wa"] {
            assert_eq!(without_marks(text), text);
        }
        assert_eq!(without_marks("Well.\nQUESTION: {\"q"), "Well.\n");
    }

    #[test]
    fn a_question_is_found_however_the_model_dresses_it() {
        let json = r#"{"question": "Which?", "options": ["A", "B"]}"#;
        let pretty = "{\n  \"question\": \"Which?\",\n  \"options\": [\"A\", \"B\"]\n}";
        for text in [
            format!("Hi.\nQUESTION: {json}"),
            format!("Hi.\n\n`QUESTION: {json}`\n"),
            format!("Hi.\n\n**QUESTION:** {json}"),
            format!("Hi.\n\n**QUESTION:**\n```json\n{pretty}\n```"),
            format!("Hi.\n\n```\nQUESTION: {json}\n```"),
        ] {
            let (before, question) = split_question(&text);
            let question = question.unwrap_or_else(|| panic!("not found in {text:?}"));
            assert_eq!((before.as_str(), question.options.len()), ("Hi.", 2), "{text:?}");
        }
    }

    #[test]
    fn a_question_in_the_middle_is_only_text() {
        let quoted = r#"I would write QUESTION: {"question": "Which?"} at the end."#;
        assert_eq!(split_question(quoted), (quoted.to_owned(), None));
        let followed = "QUESTION: {\"question\": \"Which?\"}\nBut I went on.";
        assert_eq!(split_question(followed).1, None);
    }

    #[test]
    fn malformed_questions_stay_as_text() {
        assert_eq!(split_question("Hi\nQUESTION: {bad}"), ("Hi\nQUESTION: {bad}".into(), None));
        assert_eq!(split_question("QUESTION: {\"question\": \"\"}").1, None);
        assert_eq!(
            split_question("Hi\n`QUESTION: {\"question\": \"Yes?\"}`").1.unwrap().question,
            "Yes?"
        );
    }
}
