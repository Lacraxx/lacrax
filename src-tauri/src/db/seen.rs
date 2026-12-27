//! The files that the person has looked at in the changes of a task, each one as it was then.

use super::{Db, SeenFile};
use crate::common::Res;

impl Db {
    pub fn seen_files(&self, task: &str) -> Res<Vec<SeenFile>> {
        let sql = "select path, version from seen_files where task = ?1 order by path";
        self.all(sql, [task], |r| Ok(SeenFile { path: r.get("path")?, version: r.get("version")? }))
    }

    pub fn see_file(&self, task: &str, path: &str, version: &str) -> Res<()> {
        let sql = "insert or replace into seen_files (task, path, version) values (?1, ?2, ?3)";
        self.change(sql, [task, path, version])
    }

    pub fn forget_seen(&self, task: &str, path: &str) -> Res<()> {
        self.change("delete from seen_files where task = ?1 and path = ?2", [task, path])
    }
}
