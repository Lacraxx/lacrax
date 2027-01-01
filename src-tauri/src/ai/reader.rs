//! Reads what the agent of a turn writes, in parts: only what is new since last time.

use super::{Ai, Doing, Limit, Message, MessageKind, Run, Todos, Verb, permissions, took};
use crate::{
    common::{Reason, as_list, truncate_text},
    db::Running,
};
use serde_json::Value;
use std::{
    collections::HashMap,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Finish {
    pub error: bool,
    pub text: String,
    /// It ended because this window of the plan ran out.
    pub limit: Option<Limit>,
    /// What went wrong, when it was not the AI who said it.
    pub reason: Option<Reason>,
}

/// Something that goes on while its AI does something else, or nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Left {
    pub(crate) id: String,
    /// Another AI that helps it is at work, and is not this.
    pub(crate) is_command: bool,
    /// The action that began it.
    pub(crate) action: String,
    pub(crate) name: String,
    pub(crate) since: i64,
    /// Where what it says is left.
    pub(crate) output: String,
}

/// What a turn has said so far. Each AI fills it in from its own events.
#[derive(Default)]
pub struct EventReader {
    ai: Ai,
    position: u64,
    rest: Vec<u8>,
    pub folder: String,
    /// Where the files of its agent are, when it reads them with commands.
    pub agent: String,
    pub messages: Vec<Message>,
    /// The new names of the files that it moved. What it did is told by the ones of before.
    pub(crate) moved_to: Vec<String>,
    pub(crate) todos: Todos,
    pub partial: String,
    pub model: String,
    /// The conversation, when it is the AI who names it.
    pub session: String,
    /// What it did and said, by the names that its AI gave them: it can go back to any of them.
    pub kept: Vec<String>,
    pub initialized: bool,
    /// It said or did something of its own. Until then, nobody can say that it read the message.
    pub(crate) answered: bool,
    /// Its account has no session.
    pub(crate) signed_out: bool,
    pub tokens: u64,
    /// What the conversation takes, with 0 when nobody knows. Nothing: it has not said it.
    pub(crate) used: Option<u64>,
    /// The most that its model takes. With 0, it has not said it.
    pub(crate) most: u64,
    pub(crate) limits: Vec<Limit>,
    /// The window of the plan that let nothing else through.
    pub(crate) spent: Option<Limit>,
    pub finish: Option<Finish>,
    /// The commands that go on by themselves, as it last said them.
    pub(crate) left: Vec<Left>,
    /// There is something new to know of them.
    pub(crate) has_new_left: bool,
    /// How many times it has answered: once for each message, and for each of those that end.
    answers: u32,
    /// Nothing of its own has come since then.
    has_answered: bool,
    /// What it says next is the first thing after an answer.
    pub(crate) is_again: bool,
    /// How many actions the window was told about.
    told: usize,
    /// Its turn is over, and what its events do not say was added for good.
    is_filled_in: bool,
}

/// What an action answered, which can be in parts.
pub(crate) fn said_in(content: &Value) -> String {
    let parts = as_list(content).map(|c| c["text"].as_str().unwrap_or("[image]"));
    parts.collect::<Vec<_>>().join("\n")
}

impl EventReader {
    pub fn new(ai: Ai, folder: &str) -> Self {
        Self { ai, folder: folder.to_owned(), ..Default::default() }
    }

    pub fn ai(&self) -> Ai {
        self.ai
    }

    /// It has said its last word, for now.
    pub(crate) fn answers_now(&mut self) {
        self.answers += 1;
        self.has_answered = true;
    }

    /// It says or does something else.
    pub(crate) fn goes_on(&mut self) {
        self.is_again |= self.has_answered;
        self.has_answered = false;
    }

    /// One more than that while it is at it again: its answer is not there yet.
    pub fn answers(&self) -> u32 {
        self.answers + u32::from(!self.has_answered)
    }

    /// How many times it has answered, if all it stays for are commands that go on by themselves.
    pub fn at_rest(&self) -> Option<u32> {
        let is_waiting = self.has_answered && !self.left.is_empty();
        (is_waiting && self.left.iter().all(|x| x.is_command)).then_some(self.answers)
    }

    /// Those commands, once for each time that there is something new of them.
    pub fn new_left(&mut self) -> Option<Vec<Running>> {
        let commands = self.left.iter().filter(|x| x.is_command).map(|x| {
            let begun = self.messages.iter().find(|m| m.id == x.action && !x.action.is_empty());
            let command = begun.map_or_else(|| x.name.clone(), |m| m.text.clone());
            let (id, output, since) = (x.id.clone(), x.output.clone(), x.since);
            Running { id, command, output, since, ..Default::default() }
        });
        let commands = commands.collect();
        std::mem::take(&mut self.has_new_left).then_some(commands)
    }

    /// Returns true when there was something new.
    pub fn read(&mut self, path: &Path) -> bool {
        let Ok(mut f) = File::open(path) else { return false };
        let mut fresh = Vec::new();
        if f.seek(SeekFrom::Start(self.position)).is_err()
            || f.read_to_end(&mut fresh).is_err()
            || fresh.is_empty()
        {
            return false;
        }
        self.position += fresh.len() as u64;
        self.rest.extend(fresh);
        // The last line may be half written: it waits for the next read.
        let Some(cut) = self.rest.iter().rposition(|b| *b == b'\n') else { return true };
        let mut at = self.position - self.rest.len() as u64;
        let lines: Vec<u8> = self.rest.drain(..=cut).collect();
        for l in lines.split_inclusive(|b| *b == b'\n') {
            let before = self.messages.len();
            if let Ok(v) = serde_json::from_slice::<Value>(l) {
                self.ai.on_event(self, &v);
            }
            self.messages.iter_mut().skip(before).for_each(|m| m.at = at);
            at += l.len() as u64;
        }
        true
    }

    /// Its words, whole: what was half written goes away.
    pub(crate) fn says(&mut self, words: &str) {
        self.partial.clear();
        let text = words.trim().to_owned();
        if !text.is_empty() {
            self.tell(Message { text, ..Default::default() });
        }
    }

    /// One more, for the part of its work that it is on.
    pub(crate) fn tell(&mut self, message: Message) {
        let (todo, again) = (self.todos.now(), std::mem::take(&mut self.is_again));
        self.messages.push(Message { todo, again, ..message });
    }

    /// It begins to sum up what was said, by itself or because the person asked for it.
    pub(crate) fn compacts(&mut self) {
        if !self.messages.iter().any(|m| m.live && m.kind == MessageKind::Compacted) {
            self.tell(Message { kind: MessageKind::Compacted, live: true, ..Default::default() });
        }
    }

    /// And it has done it or, with why, it could not.
    pub(crate) fn has_compacted(&mut self, at: i64, why_not: Option<&str>) {
        self.compacts();
        let Some(m) = self.messages.iter_mut().rfind(|m| m.kind == MessageKind::Compacted) else {
            return;
        };
        (m.live, m.asked_at, m.error) = (false, at, why_not.is_some());
        m.text = why_not.unwrap_or_default().into();
        if why_not.is_none() {
            // Its instructions and its tools go in again: how much is left is said later.
            self.used = Some(0);
        }
    }

    /// Adds what its events do not say. Of a turn that is over, it is read from disk only once.
    pub fn fill_in(&mut self, run: &Run, is_over: bool) {
        if !self.is_filled_in {
            self.mark(&permissions::allowed(run));
            self.time(&took::noted(run));
            self.is_filled_in = is_over;
        }
    }

    fn time(&mut self, noted: &HashMap<String, u32>) {
        for m in self.messages.iter_mut().filter(|m| m.verb == Some(Verb::Run)) {
            m.took = noted.get(&m.id).copied().or(m.took);
        }
    }

    fn mark(&mut self, asked: &[Value]) {
        self.messages.iter_mut().for_each(|m| m.allowed = false);
        for asked in asked {
            let is_it = |m: &&mut Message| {
                let is_free = m.kind == MessageKind::Action && !m.allowed && m.denied.is_none();
                is_free && self.ai.is_about(asked, &self.folder, m)
            };
            // One change of several files is asked for once.
            if let Some(id) = self.messages.iter_mut().find(is_it).map(|m| m.id.clone()) {
                self.messages.iter_mut().filter(|m| m.id == id).for_each(|m| m.allowed = true);
            }
        }
    }

    /// It failed before its AI read anything. Without plan it waits, which is another matter.
    pub fn went_unread(&self) -> bool {
        let failed = self.finish.as_ref().is_some_and(|f| f.error && f.limit.is_none());
        failed && !self.answered
    }

    /// All its words, also those of a message that is half written.
    pub fn said(&self) -> String {
        let said = self.messages.iter().filter(|m| m.kind == MessageKind::Text);
        let mut all: Vec<_> = said.map(|m| m.text.as_str()).collect();
        all.push(&self.partial);
        all.join("\n")
    }

    /// The last action: between two of them it is still the best answer.
    pub fn doing(&self) -> Option<Doing> {
        let m = self.messages.iter().rfind(|m| m.kind == MessageKind::Action)?;
        let line = m.text.lines().next().unwrap_or_default();
        Some(Doing { verb: m.verb?, text: truncate_text(line, 200) })
    }

    /// Each figure once: said again later, it would hide a newer one.
    pub fn new_limits(&mut self) -> Vec<Limit> {
        std::mem::take(&mut self.limits)
    }

    /// True once for each new action.
    pub fn moved_on(&mut self) -> bool {
        let n = self.messages.iter().filter(|m| m.kind == MessageKind::Action).count();
        std::mem::replace(&mut self.told, n) != n
    }
}
