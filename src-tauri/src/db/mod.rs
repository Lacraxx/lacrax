//! The history in SQLite: a file for each table, and what all of them use.

use crate::{
    ai::Ai,
    common::{Problem, Reason, Res},
};
use rusqlite::{Connection, OptionalExtension, Params, Row, ToSql, params, types::Assign};
use serde::de::DeserializeOwned;

mod agents;
mod checks;
mod comments;
mod compactions;
mod copies;
mod decision;
mod history;
mod key;
mod projects;
mod records;
mod rewinds;
mod running;
mod saved;
mod seen;
mod tasks;
mod turns;

pub use copies::{Arrival, TaskCopy};
pub use decision::{Decision, Review, SpentLimit};
pub use key::Key;
pub use records::*;

pub struct Db(Connection);

fn db_error(x: rusqlite::Error) -> Problem {
    Reason::HistoryError.with(x)
}

/// What a column keeps as JSON. What this Lacrax does not understand is as if nothing was there.
fn from_json<T: DeserializeOwned + Default>(r: &Row, column: &str) -> rusqlite::Result<T> {
    Ok(serde_json::from_str(&r.get::<_, String>(column)?).unwrap_or_default())
}

/// The column that says which AI it is of, in all the tables that have one.
fn ai(r: &Row) -> rusqlite::Result<Ai> {
    Ok(Ai::from_text(&r.get::<_, String>("ai")?).unwrap_or_default())
}

impl ToSql for Ai {
    fn to_sql(&self, to: Assign) -> rusqlite::Result<()> {
        self.to_string().into_sql(to)
    }
}

impl Db {
    fn all<T>(
        &self,
        sql: &str,
        values: impl Params,
        read: impl FnMut(&Row) -> rusqlite::Result<T>,
    ) -> Res<Vec<T>> {
        let mut q = self.0.prepare_cached(sql).map_err(db_error)?;
        q.query_map(values, read).map_err(db_error)?.collect::<Result<_, _>>().map_err(db_error)
    }

    /// The first one, if there is any.
    fn one<T>(
        &self,
        sql: &str,
        values: impl Params,
        read: impl FnOnce(&Row) -> rusqlite::Result<T>,
    ) -> Res<Option<T>> {
        let mut q = self.0.prepare_cached(sql).map_err(db_error)?;
        q.query_row(values, read).optional().map_err(db_error)
    }

    fn exists(&self, sql: &str, values: impl Params) -> Res<bool> {
        Ok(self.one(sql, values, |_| Ok(()))?.is_some())
    }

    fn change(&self, sql: &str, values: impl Params) -> Res<()> {
        self.did_change(sql, values).map(drop)
    }

    /// False when it was already like that, or there is nothing to change.
    fn did_change(&self, sql: &str, values: impl Params) -> Res<bool> {
        self.0.execute(sql, values).map_err(db_error).map(|n| n > 0)
    }

    /// Several changes or none, also if Lacrax closes in between. Inside another, it is part of it.
    pub(crate) fn together(&self, changes: impl FnOnce() -> Res<()>) -> Res<()> {
        if !self.0.is_autocommit() {
            return changes();
        }
        let all = self.0.unchecked_transaction().map_err(db_error)?;
        changes()?;
        all.commit().map_err(db_error)
    }

    pub fn pin(&self, what: Pinnable, id: &str, is_pinned: bool) -> Res<()> {
        let table = match what {
            Pinnable::Agent => "agents",
            Pinnable::Project => "projects",
            Pinnable::Task => "tasks",
        };
        let sql = format!("update {table} set is_pinned = ?2 where id = ?1");
        self.change(&sql, params![id, is_pinned])
    }
}
