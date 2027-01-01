//! What the window reads of a task: what was said in it, and what its agent is on.

use super::{Engine, said::Waiting};
use crate::{
    ai::{
        self, Aside, Doing, EventReader, Message, MessageKind, Run, Todo, permissions::Denier, said,
    },
    common::{Res, lock},
    db::{Compaction, Rewind, Task, Turn},
};
use std::{collections::HashMap, sync::MutexGuard};

/// What each agent has said so far, by task and by turn.
#[derive(Default)]
pub(super) struct Readers {
    /// The task on the window. The others are forgotten when they end.
    pub(super) shown: String,
    pub(super) tasks: HashMap<String, HashMap<String, EventReader>>,
    /// Where Claude sums up a conversation if the person chose nothing here, by its model.
    pub(super) limits: HashMap<String, u64>,
    /// Those that are building an agent, by turn.
    pub(super) builders: HashMap<String, super::agents::Builder>,
}

/// All that there is of a conversation, also what was put aside.
struct Whole {
    turns: Vec<Turn>,
    rewinds: Vec<Rewind>,
    compactions: Vec<Compaction>,
}

fn asked_in(t: &Task, turn: &Turn) -> Message {
    if !turn.clash.is_empty() {
        let (text, asked_at) = (turn.clash.join("\n"), turn.asked_at);
        return Message { kind: MessageKind::Clash, text, asked_at, ..Default::default() };
    }
    // A chat has no files to go back to. Of what began in a copy, only its first message does.
    let is_moment = turn.copy.is_empty() || !turn.point.is_empty();
    let has_way_back = !t.is_chat() && turn.aside.is_empty() && is_moment;
    Message {
        kind: MessageKind::User,
        by: Some(turn.ai),
        text: turn.instruction.clone(),
        asked_at: turn.asked_at,
        turn: has_way_back.then(|| turn.id.clone()),
        images: turn.images,
        kept_in: (turn.images > 0).then(|| turn.id.clone()),
        attached: turn.attached.clone(),
        comments: turn.comments.clone(),
        ..Default::default()
    }
}

/// As the window has it. What it asks goes in its card and not here: nothing may be left.
fn for_window(mut m: Message, is_chat: bool, is_over: bool) -> Option<Message> {
    if m.denied == Some(Denier::Place) {
        // Nobody was asked, and it did it again where it had to.
        return None;
    }
    if m.kind == MessageKind::Text {
        m.text = ai::split_question(&m.text).0;
        if !is_chat {
            m.text = ai::unmarked(&m.text);
        }
        if m.text.is_empty() {
            return None;
        }
    }
    // Stopped, or never allowed: nobody can say that it was done.
    m.unfinished = m.live && is_over;
    m.live &= !is_over;
    Some(m)
}

/// What it managed to write stays, even if it is stopped halfway.
fn half_written(partial: &str, is_chat: bool, is_over: bool) -> Option<Message> {
    if partial.is_empty() {
        return None;
    }
    let text = if is_chat { partial.to_owned() } else { ai::without_marks(partial) };
    Some(Message { text, live: !is_over, at: u64::MAX, ..Default::default() })
}

/// What the person wrote to it since then, and it has not read.
fn still_unread(run: &Run, turn: &str) -> impl Iterator<Item = Message> {
    said::waiting(run).into_iter().filter_map(|(id, one)| {
        let goes_next = said::goes_next(&one);
        let one: Waiting = serde_json::from_value(one).ok()?;
        Some(Message {
            kind: MessageKind::Said,
            text: one.text,
            images: one.images,
            kept_in: (one.images > 0).then(|| turn.to_owned()),
            attached: one.attached,
            comments: one.comments,
            waiting: Some(id),
            goes_next,
            ..Default::default()
        })
    })
}

impl Engine {
    pub(super) fn doing(&self, task: &str) -> Option<Doing> {
        let turn = self.last_turn(task).ok()?;
        self.readers().tasks.get(task)?.get(&turn.id)?.doing()
    }

    pub fn conversation(&self, id: &str) -> Res<Vec<Message>> {
        let (t, whole) = {
            let db = self.db();
            let whole = Whole {
                turns: db.every_turn(id)?,
                rewinds: db.rewinds(id)?,
                compactions: db.compactions(id)?,
            };
            (db.task(id)?, whole)
        };
        self.show(id);
        Ok(self.told(&t, &whole, ""))
    }

    /// The conversation, or what was put aside one of the times that the person went back.
    fn told(&self, t: &Task, whole: &Whole, of: &str) -> Vec<Message> {
        // Each one, where it happened: at the very start, or after the turn that was left last.
        let between = |place: &str| {
            let here = whole.rewinds.iter().filter(|r| r.place == place && r.id != of);
            let put = |r: &Rewind| {
                let messages = self.told(t, whole, &r.id);
                let (id, at) = (r.id.clone(), r.created_at);
                let aside = Some(Aside { id, at, files: r.files, messages });
                (at, Message { kind: MessageKind::Aside, aside, ..Default::default() })
            };
            let summed = whole.compactions.iter().filter(|c| c.place == place);
            let summed = summed.map(|c| (c.asked_at, self.told_compaction(t, c)));
            let mut all: Vec<_> = summed.chain(here.map(put)).collect();
            all.sort_by_key(|(at, _)| *at);
            all.into_iter().map(|(_, m)| m)
        };
        let mut all: Vec<_> = if of.is_empty() { between("").collect() } else { Vec::new() };
        let mut mine = whole.turns.iter().filter(|x| x.aside == of).peekable();
        let mut known = Vec::new();
        // Who was answering until then, also before what was put aside.
        let place = whole.rewinds.iter().find(|r| r.id == of).map(|r| r.place.as_str());
        let place = place.and_then(|id| whole.turns.iter().find(|x| x.id == id));
        let mut before = place.map(|x| x.ai);
        while let Some(turn) = mine.next() {
            all.push(asked_in(t, turn));
            let is_another = before.replace(turn.ai).is_some_and(|ai| ai != turn.ai);
            if is_another && turn.pid != 0 {
                all.push(Message {
                    kind: MessageKind::Switched,
                    by: Some(turn.ai),
                    is_cut: self.run(&turn.id).cut().exists(),
                    asked_at: turn.asked_at,
                    ..Default::default()
                });
            }
            all.extend(self.said_in(t, turn, &mut known));
            if mine.peek().is_none() {
                all.extend(still_unread(&self.run(&turn.id), &turn.id));
            }
            all.extend(between(&turn.id));
        }
        all
    }

    /// All that was said in a turn after what was asked. `known`: the parts named so far.
    pub(super) fn said_in(&self, t: &Task, turn: &Turn, known: &mut Vec<Todo>) -> Vec<Message> {
        let run = self.run(&turn.id);
        let (mut all, todos) = self.with_reader(t, &turn.id, |l| {
            l.read(&run.events());
            l.fill_in(&run, turn.closed);
            let whole =
                l.messages.iter().cloned().filter_map(|m| for_window(m, t.is_chat(), turn.closed));
            let half = half_written(&l.partial, t.is_chat(), turn.closed);
            let half = half.map(|m| Message { again: l.is_again, ..m });
            let mut whole: Vec<_> = whole.chain(half).collect();
            if let Some(left) = l.todos.left(known) {
                let first = whole.iter_mut().filter(|m| m.todo.is_none());
                first.for_each(|m| m.todo = Some(left.clone()));
            }
            (whole, l.todos.told(known))
        });
        for (at, text) in said::heard(&run) {
            let i = all.iter().position(|m| m.at >= at).unwrap_or(all.len());
            all.insert(i, Message { kind: MessageKind::Said, text, at, ..Default::default() });
        }
        if !todos.is_empty() {
            all.insert(0, Message { kind: MessageKind::Todos, todos, ..Default::default() });
        }
        all
    }

    pub(super) fn readers(&self) -> MutexGuard<'_, Readers> {
        lock(&self.readers)
    }

    pub(super) fn with_reader<T>(
        &self,
        t: &Task,
        turn: &str,
        f: impl FnOnce(&mut EventReader) -> T,
    ) -> T {
        let is_known = |r: &Readers| r.tasks.get(&t.id).is_some_and(|x| x.contains_key(turn));
        // Asked for before taking the readers: whoever has the history may wait for them.
        let whose = || self.db().ai_of(turn).ok().flatten().unwrap_or(t.ai);
        let (place, ai) = if is_known(&self.readers()) {
            (None, t.ai)
        } else {
            (Some(self.place_of(t, turn)), whose())
        };
        let mut r = self.readers();
        let turns = r.tasks.entry(t.id.clone()).or_default();
        let new = || EventReader::new(ai, place.as_deref().unwrap_or(&t.folder));
        f(turns.entry(turn.into()).or_insert_with(new))
    }

    /// What it said, unless it is on the window: whoever wants it later reads it again.
    pub(super) fn forget_reader(&self, task: &str) {
        let mut r = self.readers();
        if r.shown != task {
            r.tasks.remove(task);
        }
    }

    /// The window moves to another task: the one it leaves is forgotten if it had ended.
    fn show(&self, id: &str) {
        let before = std::mem::replace(&mut self.readers().shown, id.into());
        if before != id && !self.db().task(&before).is_ok_and(|t| t.status.is_open()) {
            self.readers().tasks.remove(&before);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        common::TestFolder,
        db::{Project, Status},
    };
    use std::fs;

    #[test]
    fn what_an_ended_task_said_is_kept_only_while_it_is_on_the_window() {
        let home = TestFolder::new();
        let engine = Engine::new(home.to_path_buf(), "no-program".into(), |_| {}).unwrap();
        let project =
            Project { id: "p".into(), name: "p".into(), path: "p".into(), is_pinned: false };
        engine.db().add_project(&project).unwrap();
        for id in ["a", "b", "c"] {
            let task = Task {
                id: id.into(),
                project: "p".into(),
                folder: home.join("nowhere").to_string_lossy().into_owned(),
                ..Default::default()
            };
            let turn = Turn { id: format!("turn-{id}"), ..Default::default() };
            fs::create_dir_all(engine.run(&turn.id).folder()).unwrap();
            let db = engine.db();
            db.create_task(&task).unwrap();
            db.create_turn(id, &turn).unwrap();
            db.set_status(id, Status::Running, None).unwrap();
        }
        let kept = || {
            let mut v: Vec<_> = engine.readers().tasks.keys().cloned().collect();
            v.sort();
            v
        };
        for id in ["a", "b", "c"] {
            engine.conversation(id).unwrap();
        }
        assert_eq!(kept(), ["a", "b", "c"], "their agents go on");
        engine.stop("a").unwrap();
        engine.stop("c").unwrap();
        assert_eq!(kept(), ["b", "c"], "a ended and nobody looks at it");
        engine.conversation("a").unwrap();
        assert_eq!(kept(), ["a", "b"], "c had ended, and the window left it");
    }
}
