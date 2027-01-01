//! The turns of a task: what the person asked for each time, and the process that answers it.

use super::{Choice, Db, Turn, ai, from_json};
use crate::{ai::Ai, common::Res, git::Before};
use rusqlite::{Row, params};
use serde_json::json;

const TURNS: &str = "select id, instruction, images, attached, comments, pid, started_at, closed, asked_at, point, base, own, aside, copy, clash, ai, model, effort, rests, woke \
from turns where task = ?1";

/// What the person put aside is out of the conversation until they bring it back.
const LIVE: &str = "and aside = ''";

/// With `max`, the rest of each row is that of its last turn.
const BEFORE: &str = "select turns.task, turns.ai, turns.model, turns.effort, max(turns.n) \
from turns join tasks on tasks.id = turns.task \
where turns.aside = '' and turns.ai <> tasks.ai group by turns.task, turns.ai";

const RESTING: &str = "select task, id from turns where rests > 0";

const LAST: &str = "and aside = '' order by n desc limit 1";

fn read_turn(r: &Row) -> rusqlite::Result<Turn> {
    Ok(Turn {
        id: r.get("id")?,
        instruction: r.get("instruction")?,
        images: r.get("images")?,
        attached: from_json(r, "attached")?,
        comments: from_json(r, "comments")?,
        pid: r.get("pid")?,
        started_at: r.get::<_, i64>("started_at")? as u64,
        closed: r.get("closed")?,
        asked_at: r.get("asked_at")?,
        point: r.get("point")?,
        base: r.get("base")?,
        own: from_json(r, "own")?,
        aside: r.get("aside")?,
        copy: r.get("copy")?,
        clash: from_json(r, "clash")?,
        ai: ai(r)?,
        model: r.get("model")?,
        effort: r.get("effort")?,
        rests: r.get("rests")?,
        woke: r.get("woke")?,
    })
}

impl Db {
    pub fn turns(&self, task: &str) -> Res<Vec<Turn>> {
        self.all(&format!("{TURNS} {LIVE} order by n"), [task], read_turn)
    }

    /// Also those that were put aside.
    pub fn every_turn(&self, task: &str) -> Res<Vec<Turn>> {
        self.all(&format!("{TURNS} order by n"), [task], read_turn)
    }

    /// Only that one: the watcher asks for it on each round, however long the conversation is.
    pub fn last_turn(&self, task: &str) -> Res<Option<Turn>> {
        self.one(&format!("{TURNS} {LAST}"), [task], read_turn)
    }

    pub fn create_turn(&self, task: &str, t: &Turn) -> Res<()> {
        self.change(
            "insert into turns (id, task, instruction, images, attached, asked_at, point, base, comments, copy, clash, ai, model, effort)
             values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                t.id,
                task,
                t.instruction,
                t.images,
                json!(t.attached).to_string(),
                t.asked_at,
                t.point,
                t.base,
                json!(t.comments).to_string(),
                t.copy,
                json!(t.clash).to_string(),
                t.ai.as_str(),
                t.model,
                t.effort
            ],
        )
    }

    /// Or nothing at all. With no other turn, it goes in `session`: there is nothing to go back to.
    pub fn replace_turn(&self, task: &str, before: &str, t: &Turn, session: &str) -> Res<()> {
        self.together(|| {
            self.change("delete from turns where id = ?1", [before])?;
            self.create_turn(task, t)?;
            // What was put aside after it stays after it.
            for table in ["rewinds", "compactions"] {
                let sql = format!("update {table} set place = ?2 where place = ?1");
                self.change(&sql, [before, &t.id])?;
            }
            self.change(
                "update tasks set session_started = 0, session = ?2
                 where id = ?1 and 1 = (select count(*) from turns where task = ?1 and aside = '')",
                [task, session],
            )
        })
    }

    /// Who wrote that run: a turn, or what was opened only to sum up.
    pub fn ai_of(&self, run: &str) -> Res<Option<Ai>> {
        let ask =
            "select ai from turns where id = ?1 union all select ai from compactions where id = ?1";
        self.one(ask, [run], ai)
    }

    /// How each AI was the last time that it answered in a task that another one has now.
    pub fn before(&self) -> Res<Vec<(String, Choice)>> {
        self.all(BEFORE, [], |r| {
            let (model, effort) = (r.get("model")?, r.get("effort")?);
            Ok((r.get("task")?, Choice { ai: ai(r)?, model, effort }))
        })
    }

    /// The turns that ended here while their AI stays for what it left running, with their task.
    pub fn resting(&self) -> Res<Vec<(String, String)>> {
        self.all(RESTING, [], |r| Ok((r.get(0)?, r.get(1)?)))
    }

    /// With 0, nobody stays any more.
    pub fn set_rests(&self, turn: &str, answers: u32) -> Res<()> {
        self.change("update turns set rests = ?2 where id = ?1", params![turn, answers])
    }

    /// Its AI goes on by itself: what it left running ended, and it has something to say.
    pub fn reopen_turn(&self, turn: &str) -> Res<()> {
        self.change("update turns set closed = 0, rests = 0, woke = 1 where id = ?1", [turn])
    }

    pub fn set_process(&self, turn: &str, pid: u32, started_at: u64) -> Res<()> {
        self.change(
            "update turns set pid = ?2, started_at = ?3 where id = ?1",
            params![turn, pid, started_at as i64],
        )
    }

    /// How everything was right before it. Empty: it is looked at when its agent begins.
    pub fn set_point(&self, turn: &str, point: &str, base: &str) -> Res<()> {
        self.change("update turns set point = ?2, base = ?3 where id = ?1", [turn, point, base])
    }

    /// `own`: the files that its agent changed.
    pub fn close_turn(&self, turn: &str, tokens: u64, own: &[Before]) -> Res<()> {
        self.change(
            "update turns set closed = 1, tokens = ?2, own = ?3 where id = ?1",
            params![turn, tokens as i64, json!(own).to_string()],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Task;
    use std::path::Path;

    #[test]
    fn the_last_turn_is_found_without_going_through_the_others() {
        let db = Db::open(Path::new(":memory:")).unwrap();
        for task in ["t", "other"] {
            db.create_task(&Task { id: task.into(), ..Default::default() }).unwrap();
        }
        assert!(db.last_turn("t").unwrap().is_none());
        for (task, id) in [("t", "a"), ("t", "b"), ("other", "c")] {
            db.create_turn(task, &Turn { id: id.into(), ..Default::default() }).unwrap();
        }
        assert_eq!(db.last_turn("t").unwrap().unwrap().id, "b");
        let ask = format!("explain query plan {TURNS} {LAST}");
        let plan = db.all(&ask, ["t"], |r| r.get::<_, String>("detail")).unwrap();
        assert_eq!(plan, ["SEARCH turns USING INDEX turns_of_a_task (task=?)"]);
        // And the watcher asks for these on each round.
        let plan =
            db.all(&format!("explain query plan {RESTING}"), [], |r| r.get::<_, String>("detail"));
        assert!(plan.unwrap()[0].contains("USING INDEX turns_at_rest"));
        db.0.execute("update turns set aside = 'r' where id = 'b'", []).unwrap();
        assert_eq!(db.last_turn("t").unwrap().unwrap().id, "a", "b was put aside");
        let ids = |all: Vec<Turn>| all.into_iter().map(|t| t.id).collect::<Vec<_>>();
        assert_eq!(ids(db.turns("t").unwrap()), ["a"]);
        assert_eq!(ids(db.every_turn("t").unwrap()), ["a", "b"]);
    }
}
