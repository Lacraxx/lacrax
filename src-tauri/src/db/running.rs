//! What agents left running by itself, until it ends or somebody stops it.

use super::{Db, Running};
use crate::common::Res;
use rusqlite::{Row, params};

const RUNNING: &str =
    "select id, task, turn, command, output, address, pid, started_at, since from running";

fn read_running(r: &Row) -> rusqlite::Result<Running> {
    Ok(Running {
        id: r.get("id")?,
        task: r.get("task")?,
        turn: r.get("turn")?,
        command: r.get("command")?,
        output: r.get("output")?,
        address: r.get("address")?,
        pid: r.get("pid")?,
        started_at: r.get::<_, i64>("started_at")? as u64,
        since: r.get("since")?,
    })
}

impl Db {
    /// All of it, the oldest first.
    pub fn running(&self) -> Res<Vec<Running>> {
        self.all(&format!("{RUNNING} order by since, rowid"), [], read_running)
    }

    pub fn running_of(&self, task: &str) -> Res<Vec<Running>> {
        let sql = format!("{RUNNING} where task = ?1 order by since, rowid");
        self.all(&sql, [task], read_running)
    }

    pub fn add_running(&self, r: &Running) -> Res<()> {
        self.change(
            "insert or replace into running (id, task, turn, command, output, address, pid, started_at, since)
             values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![r.id, r.task, r.turn, r.command, r.output, r.address, r.pid, r.started_at as i64, r.since],
        )
    }

    pub fn set_address(&self, id: &str, address: &str) -> Res<()> {
        self.change("update running set address = ?2 where id = ?1", [id, address])
    }

    pub fn forget_running(&self, id: &str) -> Res<()> {
        self.change("delete from running where id = ?1", [id])
    }
}
