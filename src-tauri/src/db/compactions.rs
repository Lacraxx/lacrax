//! Each time that an AI was opened only to sum up a conversation, between two turns.

use super::{Compaction, Db, ai};
use crate::common::Res;
use rusqlite::{Row, params};

const COMPACTIONS: &str =
    "select id, task, place, ai, pid, started_at, closed, asked_at from compactions";

fn read_compaction(r: &Row) -> rusqlite::Result<Compaction> {
    Ok(Compaction {
        id: r.get("id")?,
        task: r.get("task")?,
        place: r.get("place")?,
        ai: ai(r)?,
        pid: r.get("pid")?,
        started_at: r.get::<_, i64>("started_at")? as u64,
        closed: r.get("closed")?,
        asked_at: r.get("asked_at")?,
    })
}

impl Db {
    pub fn compactions(&self, task: &str) -> Res<Vec<Compaction>> {
        let sql = format!("{COMPACTIONS} where task = ?1 order by asked_at, rowid");
        self.all(&sql, [task], read_compaction)
    }

    pub fn open_compactions(&self) -> Res<Vec<Compaction>> {
        self.all(&format!("{COMPACTIONS} where closed = 0"), [], read_compaction)
    }

    /// The person no longer waits for it: it is this one.
    pub fn create_compaction(&self, c: &Compaction) -> Res<()> {
        self.together(|| {
            self.change(
                "insert into compactions (id, task, place, asked_at, ai) values (?1, ?2, ?3, ?4, ?5)",
                params![c.id, c.task, c.place, c.asked_at, c.ai.as_str()],
            )?;
            self.set_compacts_next(&c.task, false).map(drop)
        })
    }

    pub fn set_compaction_process(&self, id: &str, pid: u32, started_at: u64) -> Res<()> {
        self.change(
            "update compactions set pid = ?2, started_at = ?3 where id = ?1",
            params![id, pid, started_at as i64],
        )
    }

    pub fn close_compaction(&self, id: &str) -> Res<()> {
        self.change("update compactions set closed = 1 where id = ?1", [id])
    }

    /// It could not even begin: there is nothing to tell of it.
    pub fn forget_compaction(&self, id: &str) -> Res<()> {
        self.change("delete from compactions where id = ?1", [id])
    }

    /// Whether it is summed up once its agent ends. False when it was already like that.
    pub fn set_compacts_next(&self, task: &str, wanted: bool) -> Res<bool> {
        self.did_change(
            "update tasks set compacts_next = ?2 where id = ?1 and compacts_next <> ?2",
            params![task, wanted],
        )
    }

    /// Near how many tokens this conversation is summed up by itself. With 0, as the settings say.
    pub fn set_compact_at(&self, task: &str, tokens: u64) -> Res<()> {
        self.change("update tasks set compact_at = ?2 where id = ?1", params![task, tokens as i64])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{Task, Turn};
    use std::path::Path;

    #[test]
    fn it_follows_its_turn_and_goes_away_with_its_task() {
        let db = Db::open(Path::new(":memory:")).unwrap();
        db.create_task(&Task { id: "t".into(), ..Default::default() }).unwrap();
        let turn = |id: &str| Turn { id: id.into(), ..Default::default() };
        db.create_turn("t", &turn("a")).unwrap();
        assert!(db.set_compacts_next("t", true).unwrap() && !db.task("t").unwrap().is_compacting);
        let one = Compaction {
            id: "c".into(),
            task: "t".into(),
            place: "a".into(),
            asked_at: 5,
            ..Default::default()
        };
        db.create_compaction(&one).unwrap();
        let t = db.task("t").unwrap();
        assert!(t.is_compacting && !t.compacts_next, "what was waiting is this one");
        // The message before it goes again, with another name.
        db.replace_turn("t", "a", &turn("again"), "").unwrap();
        assert_eq!(db.compactions("t").unwrap()[0].place, "again");
        db.close_compaction("c").unwrap();
        assert!(!db.task("t").unwrap().is_compacting && db.open_compactions().unwrap().is_empty());
        db.delete_task("t").unwrap();
        assert!(db.compactions("t").unwrap().is_empty());
    }
}
