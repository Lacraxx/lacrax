//! What the person does in the changes of a task: which files they have seen, and what they say.

use super::Engine;
use crate::{
    ai::Comment,
    common::{Reason, Res},
    db::{SeenFile, Task, Turn},
    git::{self, Work},
};
use serde::Serialize;
use std::{collections::HashMap, fmt::Write as _, path::Path};
use uuid::Uuid;

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Delivery {
    Unsent,
    /// Its agent gets it when it ends what it is doing.
    Waiting,
    Sent,
}

/// A comment, and what became of its line.
#[derive(Serialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct PlacedComment {
    pub comment: Comment,
    pub delivery: Delivery,
    /// With 0, nobody kept when.
    pub sent_at: i64,
    /// Which line it is now. Nothing: it is not there any more.
    pub now: Option<u32>,
    /// It says something else since then.
    pub is_changed: bool,
}

#[derive(Serialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct TaskReview {
    pub seen: Vec<SeenFile>,
    /// Those to send, and those of the last message that had any.
    pub comments: Vec<PlacedComment>,
}

/// Where each one is now, and whether its line says something else.
fn follow(work: &Work, all: &[Comment]) -> Res<Vec<(Option<u32>, bool)>> {
    let mut known = HashMap::new();
    let mut place = |c: &Comment| {
        let key = (c.path.clone(), c.version.clone());
        if !known.contains_key(&key) {
            known.insert(key.clone(), work.moves(&c.path, &c.version)?);
        }
        Ok(known[&key].as_ref().map_or((None, true), |moves| moves.follow(c.line)))
    };
    all.iter().map(&mut place).collect()
}

/// As its agent reads them. The words of the person go as they wrote them.
fn told(all: &[Comment], places: &[(Option<u32>, bool)]) -> String {
    if all.is_empty() {
        return String::new();
    }
    let mut text = String::from("Comments on the changes, each one about a line as it is now:");
    for (c, (now, is_changed)) in all.iter().zip(places) {
        let place = match now {
            Some(line) if *is_changed => format!("line {line}, which said"),
            Some(line) => format!("line {line}"),
            None => "a line that is not there any more".into(),
        };
        let words = c.words.lines().collect::<Vec<_>>().join("\n  ");
        let _ = write!(text, "\n\n- {}, {place}: `{}`\n  {words}", c.path, c.code.trim());
    }
    text
}

/// All that the person said in a turn, with its comments where they were then.
pub(super) fn asked_in(turn: &Turn) -> String {
    let places: Vec<_> = turn.comments.iter().map(|c| (Some(c.line), false)).collect();
    let about = told(&turn.comments, &places);
    format!("{}\n\n{about}", turn.instruction).trim().to_owned()
}

impl Engine {
    pub fn review(&self, id: &str) -> Res<TaskReview> {
        let (seen, unsent, turns) = {
            let db = self.db();
            (db.seen_files(id)?, db.comments(id)?, db.turns(id)?)
        };
        let waiting = turns.last().map(|turn| self.waiting_comments(turn)).unwrap_or_default();
        let sent = turns.into_iter().rev().find(|turn| !turn.comments.is_empty());
        let (sent, sent_at, delivery) = match sent {
            _ if !waiting.is_empty() => (waiting, 0, Delivery::Waiting),
            Some(turn) => (turn.comments, turn.asked_at, Delivery::Sent),
            None => (Vec::new(), 0, Delivery::Sent),
        };
        let own = unsent.len();
        let all: Vec<_> = unsent.into_iter().chain(sent).collect();
        if all.is_empty() {
            return Ok(TaskReview { seen, comments: Vec::new() });
        }
        let places = self.work(id, |work, _| follow(work, &all))?;
        let comments = all.into_iter().zip(places).enumerate().map(|(i, (comment, place))| {
            let (now, is_changed) = place;
            let (delivery, sent_at) =
                if i < own { (Delivery::Unsent, 0) } else { (delivery, sent_at) };
            PlacedComment { comment, delivery, sent_at, now, is_changed }
        });
        Ok(TaskReview { seen, comments: comments.collect() })
    }

    /// The person has seen that version of the file, or takes it back.
    pub fn see_file(&self, id: &str, path: &str, version: &str, on: bool) -> Res<()> {
        let db = self.db();
        if on { db.see_file(id, path, version) } else { db.forget_seen(id, path) }
    }

    /// Kept until it is sent, with its file as it is now: the line it is about may move, or go.
    pub fn comment(&self, id: &str, path: &str, line: u32, code: &str, words: &str) -> Res<()> {
        let words = words.trim();
        if words.is_empty() {
            return Err(Reason::PromptEmpty.into());
        }
        let t = self.db().task(id)?;
        let repo = self.repo_of(&t)?;
        if git::are_keys(&repo, path) {
            return Err(Reason::KeysNotKept.with(path));
        }
        let (line, version) = self.work(id, |work, _| {
            let version = work.version(path)?;
            let lines = work.lines_of(&version)?;
            // Its agent may have written above it since the person saw it.
            let same = lines.iter().zip(1..).filter(|(text, _)| *text == code).map(|(_, n)| n);
            let line = same.min_by_key(|n: &u32| n.abs_diff(line)).ok_or(Reason::LineGone)?;
            Ok((line, version))
        })?;
        // By its version: several about the same one share it, and it goes away with the task.
        git::keep(&repo, [id, &version], &version)?;
        let (path, code, words) = (path.into(), code.into(), words.into());
        let one = Comment { id: Uuid::new_v4().to_string(), path, line, code, version, words };
        self.db().keep_comments(id, &[one])
    }

    pub fn rewrite_comment(&self, id: &str, comment: &str, words: &str) -> Res<()> {
        let words = words.trim();
        if words.is_empty() {
            return Err(Reason::PromptEmpty.into());
        }
        let is_there = self.db().rewrite_comment(id, comment, words)?;
        if is_there { Ok(()) } else { Err(Reason::RequestGone.into()) }
    }

    pub fn forget_comments(&self, id: &str, comments: &[String]) -> Res<()> {
        self.db().forget_comments(id, comments)
    }

    /// Of those that wait to be sent. One that is not there any more does not go.
    pub(super) fn chosen_comments(&self, id: &str, chosen: &[String]) -> Res<Vec<Comment>> {
        if chosen.is_empty() {
            return Ok(Vec::new());
        }
        let mut all = self.db().comments(id)?;
        all.retain(|c| chosen.contains(&c.id));
        Ok(all)
    }
}

/// Its copy is there: it is about to work in it.
pub(super) fn tell(t: &Task, all: &[Comment]) -> Res<String> {
    Ok(told(all, &follow(&Work::Copy(Path::new(&t.folder)), all)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_an_agent_is_told_says_where_each_line_is_now() {
        let about = |path: &str, line, code: &str, words: &str| Comment {
            path: path.into(),
            line,
            code: code.into(),
            words: words.into(),
            ..Default::default()
        };
        let comments = vec![
            about("a.ts", 1, "import kv", "No new packages.\nlocalStorage is enough."),
            about("a.ts", 3, "  get()", "Rename it"),
            about("b.ts", 9, "save()", "Only with dates"),
        ];
        let said = told(&comments, &[(None, true), (Some(5), false), (Some(7), true)]);
        let expected = "Comments on the changes, each one about a line as it is now:

- a.ts, a line that is not there any more: `import kv`
  No new packages.
  localStorage is enough.

- a.ts, line 5: `get()`
  Rename it

- b.ts, line 7, which said: `save()`
  Only with dates";
        assert_eq!(said, expected);
        let turn = Turn { comments: comments[1..2].to_vec(), ..Default::default() };
        assert!(asked_in(&turn).ends_with("- a.ts, line 3: `get()`\n  Rename it"));
        let turn = Turn { instruction: "In blue".into(), ..turn };
        assert!(asked_in(&turn).starts_with("In blue\n\nComments on"));
        assert_eq!(asked_in(&Turn { comments: Vec::new(), ..turn }), "In blue");
    }
}
