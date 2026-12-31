//! The tasks that work in a copy of the folder of their project, and what comes to it from one.

use super::{Db, from_json};
use crate::{
    common::Res,
    git::{Before, Loose},
};
use rusqlite::{Row, params};
use serde_json::json;

/// The copy where a task works. It has one from when its agent begins until its work arrives.
#[derive(Clone, Debug, Default)]
pub struct TaskCopy {
    pub task: String,
    /// The git that knows its folder, which is the one of the person.
    pub git: String,
    /// The files of the folder that it comes from, by the name that git gives to all of them.
    pub base: String,
    /// The first turn that worked in it.
    pub turn: String,
    /// Its work before somebody else's was put in it, with marks, and what it came from.
    pub own: String,
    pub own_base: String,
    /// The files where its work and that of others met.
    pub clash: Vec<String>,
    /// What git does not keep, as it was when it was brought.
    pub loose: Vec<Loose>,
}

/// The work of a turn on its way to the folder.
#[derive(Clone, Debug, Default)]
pub struct Arrival {
    pub turn: String,
    pub task: String,
    pub folder: String,
    pub before: String,
    pub after: String,
    /// How its copy was. The same as `after`: nobody else had done anything meanwhile.
    pub copy: String,
}

const COPIES: &str = "select task, git, base, turn, own, own_base, clash, loose from copies";

const ARRIVALS: &str = "select turn, task, folder, before, after, copy from arrivals";

fn read_copy(r: &Row) -> rusqlite::Result<TaskCopy> {
    Ok(TaskCopy {
        task: r.get("task")?,
        git: r.get("git")?,
        base: r.get("base")?,
        turn: r.get("turn")?,
        own: r.get("own")?,
        own_base: r.get("own_base")?,
        clash: from_json(r, "clash")?,
        loose: from_json(r, "loose")?,
    })
}

fn read_arrival(r: &Row) -> rusqlite::Result<Arrival> {
    Ok(Arrival {
        turn: r.get("turn")?,
        task: r.get("task")?,
        folder: r.get("folder")?,
        before: r.get("before")?,
        after: r.get("after")?,
        copy: r.get("copy")?,
    })
}

impl Db {
    pub fn copies(&self) -> Res<Vec<TaskCopy>> {
        self.all(COPIES, [], read_copy)
    }

    pub fn copy_of(&self, task: &str) -> Res<Option<TaskCopy>> {
        self.one(&format!("{COPIES} where task = ?1"), [task], read_copy)
    }

    pub fn keep_copy(&self, c: &TaskCopy) -> Res<()> {
        self.change(
            "insert or replace into copies (task, git, base, turn, own, own_base, clash, loose)
             values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                c.task,
                c.git,
                c.base,
                c.turn,
                c.own,
                c.own_base,
                json!(c.clash).to_string(),
                json!(c.loose).to_string()
            ],
        )
    }

    pub fn forget_copy(&self, task: &str) -> Res<()> {
        self.change("delete from copies where task = ?1", [task])
    }

    /// Where the agent of a turn worked, if it was not in the folder of its project.
    pub fn copy_of_turn(&self, turn: &str) -> Res<Option<String>> {
        let copy =
            self.one("select copy from turns where id = ?1", [turn], |r| r.get::<_, String>(0))?;
        Ok(copy.filter(|copy| !copy.is_empty()))
    }

    pub fn set_copy(&self, turn: &str, copy: &str) -> Res<()> {
        self.change("update turns set copy = ?2 where id = ?1", [turn, copy])
    }

    pub fn set_own(&self, turn: &str, own: &[Before]) -> Res<()> {
        self.change(
            "update turns set own = ?2 where id = ?1",
            params![turn, json!(own).to_string()],
        )
    }

    /// Only its files: the commit where it began is the same.
    pub fn move_point(&self, turn: &str, point: &str) -> Res<()> {
        self.change("update turns set point = ?2 where id = ?1", [turn, point])
    }

    /// Noted before any file moves.
    pub fn begin_arrival(&self, a: &Arrival) -> Res<()> {
        self.change(
            "insert or replace into arrivals (turn, task, folder, before, after, copy) values (?1, ?2, ?3, ?4, ?5, ?6)",
            [&a.turn, &a.task, &a.folder, &a.before, &a.after, &a.copy],
        )
    }

    pub fn end_arrival(&self, turn: &str) -> Res<()> {
        self.change("update arrivals set is_done = 1 where turn = ?1", [turn])
    }

    pub fn forget_arrival(&self, turn: &str) -> Res<()> {
        self.change("delete from arrivals where turn = ?1", [turn])
    }

    /// Those that Lacrax did not get to end: the files may be halfway.
    pub fn halfway_arrivals(&self) -> Res<Vec<Arrival>> {
        self.all(&format!("{ARRIVALS} where is_done = 0"), [], read_arrival)
    }

    pub fn arrival(&self, turn: &str) -> Res<Option<Arrival>> {
        self.one(&format!("{ARRIVALS} where turn = ?1 and is_done = 1"), [turn], read_arrival)
    }
}
