//! What the person says of the lines of a task and has not sent yet. Once sent, it is in its turn.

use super::Db;
use crate::{ai::Comment, common::Res};
use rusqlite::params;

impl Db {
    /// In the order of the files.
    pub fn comments(&self, task: &str) -> Res<Vec<Comment>> {
        let sql = "select id, path, line, code, version, words from comments where task = ?1 order by path, line, rowid";
        self.all(sql, [task], |r| {
            Ok(Comment {
                id: r.get("id")?,
                path: r.get("path")?,
                line: r.get("line")?,
                code: r.get("code")?,
                version: r.get("version")?,
                words: r.get("words")?,
            })
        })
    }

    pub fn keep_comments(&self, task: &str, all: &[Comment]) -> Res<()> {
        self.together(|| {
            all.iter().try_for_each(|c| {
                self.change(
                    "insert or replace into comments (id, task, path, line, code, version, words)
                     values (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![c.id, task, c.path, c.line, c.code, c.version, c.words],
                )
            })
        })
    }

    /// False when it is not there any more: it was sent, or taken away.
    pub fn rewrite_comment(&self, task: &str, id: &str, words: &str) -> Res<bool> {
        let sql = "update comments set words = ?3 where task = ?1 and id = ?2";
        self.did_change(sql, [task, id, words])
    }

    pub fn forget_comments<'a>(
        &self,
        task: &str,
        ids: impl IntoIterator<Item = &'a String>,
    ) -> Res<()> {
        self.together(|| {
            let forget = |id| self.change("delete from comments where task = ?1 and id = ?2", id);
            ids.into_iter().try_for_each(|id| forget([task, id]))
        })
    }
}
