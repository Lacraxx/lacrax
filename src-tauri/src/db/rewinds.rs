//! Each time that the person went back in a task, and what they left aside.

use super::{Db, Rewind, Task};
use crate::common::Res;
use rusqlite::{Row, params};

const REWINDS: &str = "select id, task, place, point, goes_to, base, session, session_started, forks_at, files, created_at from rewinds";

fn read_rewind(r: &Row) -> rusqlite::Result<Rewind> {
    Ok(Rewind {
        id: r.get("id")?,
        task: r.get("task")?,
        place: r.get("place")?,
        point: r.get("point")?,
        goes_to: r.get("goes_to")?,
        base: r.get("base")?,
        session: r.get("session")?,
        session_started: r.get("session_started")?,
        forks_at: r.get("forks_at")?,
        files: r.get("files")?,
        created_at: r.get("created_at")?,
    })
}

impl Db {
    pub fn rewinds(&self, task: &str) -> Res<Vec<Rewind>> {
        let sql = format!("{REWINDS} where task = ?1 and is_done = 1 order by created_at, rowid");
        self.all(&sql, [task], read_rewind)
    }

    /// Those that Lacrax did not get to end: the files may be halfway.
    pub fn halfway(&self) -> Res<Vec<Rewind>> {
        self.all(&format!("{REWINDS} where is_done = 0"), [], read_rewind)
    }

    /// Noted before any file moves. Until it is done, nothing was put aside.
    pub fn begin_rewind(&self, r: &Rewind) -> Res<()> {
        self.change(
            "insert into rewinds (id, task, place, point, base, session, session_started, forks_at, files, created_at, goes_to)
             values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![r.id, r.task, r.place, r.point, r.base, r.session, r.session_started, r.forks_at, r.files, r.created_at, r.goes_to],
        )
    }

    pub fn end_rewind(&self, id: &str, now: i64) -> Res<()> {
        self.change(
            "update rewinds set is_done = 1, created_at = ?2 where id = ?1",
            params![id, now],
        )
    }

    pub fn forget_rewind(&self, id: &str) -> Res<()> {
        self.change("delete from rewinds where id = ?1", [id])
    }

    /// Out of the conversation, or back in it with an empty `aside`.
    pub fn put_aside(&self, turn: &str, aside: &str) -> Res<()> {
        self.change("update turns set aside = ?2 where id = ?1", [turn, aside])
    }

    /// What is compared with one commit is compared from now on with another.
    pub fn settle_base(&self, task: &str, before: &str, now: &str) -> Res<()> {
        self.together(|| {
            ["turns", "rewinds"].iter().try_for_each(|table| {
                let sql = format!("update {table} set base = ?3 where task = ?1 and base = ?2");
                self.change(&sql, [task, before, now])
            })?;
            self.set_base(task, now)
        })
    }

    /// Where its conversation goes on from, and what its work is compared with.
    pub fn set_session(&self, task: &str, now: &Task) -> Res<()> {
        self.change(
            "update tasks set session = ?2, session_started = ?3, forks_at = ?4, base = ?5 where id = ?1",
            params![task, now.session, now.session_started, now.forks_at, now.base],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Turn;
    use std::path::Path;

    #[test]
    fn what_was_put_aside_follows_the_message_that_goes_again() {
        let db = Db::open(Path::new(":memory:")).unwrap();
        db.create_task(&Task { id: "t".into(), ..Default::default() }).unwrap();
        let turn = |id: &str| Turn { id: id.into(), ..Default::default() };
        ["a", "b", "c"].iter().try_for_each(|id| db.create_turn("t", &turn(id))).unwrap();
        let rewind =
            Rewind { id: "r".into(), task: "t".into(), place: "b".into(), ..Default::default() };
        db.begin_rewind(&rewind).unwrap();
        assert!(db.rewinds("t").unwrap().is_empty(), "the files are still on their way");
        db.put_aside("c", "r").unwrap();
        db.end_rewind("r", 5).unwrap();
        // Nobody had read it: its place is of the one that has the same words.
        db.replace_turn("t", "b", &turn("again"), "").unwrap();
        let all = db.rewinds("t").unwrap();
        assert_eq!((all[0].place.as_str(), all[0].created_at), ("again", 5));
        db.delete_task("t").unwrap();
        assert!(db.rewinds("t").unwrap().is_empty() && db.halfway().unwrap().is_empty());
    }
}
