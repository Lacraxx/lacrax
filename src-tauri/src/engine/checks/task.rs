//! Which checks the work of a task calls for, and how each one came out for these very files.

use super::{read_in, runner::steps_of, scripts};
use crate::{
    common::{Reason, Res, plain_text},
    db::{Check, CheckRun, Status, Step, StepState, Task, When},
    engine::{Engine, copies::has_copy},
    git::{self, Now, Work},
};
use serde::Serialize;
use std::{fs, path::Path};

/// What is shown of one that failed, before asking for the rest. In lines.
const GLIMPSE: usize = 5;
/// In bytes, of the end of what it said.
const MOST_SHOWN: usize = 200 * 1024;

/// How the work of a task is checked, and what came out of it.
#[derive(Serialize, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct TaskChecks {
    /// Somebody has said how its project is checked.
    pub is_set: bool,
    pub rows: Vec<CheckRow>,
    /// Files that the checks changed while they ran: what they said is not of these any more.
    pub moved: Vec<String>,
}

#[derive(Serialize, Debug)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CheckRow {
    pub check: Check,
    /// The work of this task calls for it.
    pub is_due: bool,
    /// Nothing: nobody has run it with the files as they are now.
    pub state: Option<StepState>,
    pub started_at: i64,
    pub seconds: u32,
    /// It was its agent who ran it, while it worked.
    pub by_agent: bool,
    /// The end of what it said, if it did not pass.
    pub said: String,
    /// The script that it needs and is not there any more.
    pub gone: String,
    /// The file that this task changed, and with it what this runs.
    pub touched: String,
}

pub(super) fn is_due(c: &Check, changed: &[String]) -> bool {
    match c.when {
        When::Once | When::Asked => false,
        When::Always => !changed.is_empty(),
        When::Paths => changed.iter().any(|file| c.paths.iter().any(|p| is_in(file, p))),
    }
}

fn is_in(file: &str, place: &str) -> bool {
    let folder = place.trim_end_matches('/');
    file == place || file.strip_prefix(folder).is_some_and(|rest| rest.starts_with('/'))
}

/// What there is to say of one that failed. What npm adds about itself says nothing of the work.
fn glimpse(text: &str) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let is_noise = |l: &str| {
        let l = l.trim_start();
        ["npm error", "npm ERR!", "ELIFECYCLE", "error Command failed"]
            .iter()
            .any(|n| l.starts_with(n))
    };
    let own: Vec<&str> = lines.iter().copied().filter(|l| !is_noise(l)).collect();
    let all = if own.is_empty() { lines } else { own };
    all[all.len().saturating_sub(GLIMPSE)..].join("\n")
}

/// The end of what a check said, which is where it tells how it went.
fn output(path: &Path) -> String {
    let said = fs::read(path).unwrap_or_default();
    plain_text(&String::from_utf8_lossy(&said[said.len().saturating_sub(MOST_SHOWN)..]))
}

impl Engine {
    /// Every file of the copy as it is now, in one name.
    pub(super) fn tree_now(&self, t: &Task) -> Res<String> {
        Ok(Now::of(&self.repo_of(t)?, Path::new(&t.folder), &t.branch)?.tree)
    }

    /// The files that its agent changed.
    pub(super) fn changed_in(&self, t: &Task) -> Res<Vec<String>> {
        let changes = Work::Copy(Path::new(&t.folder)).changes(&t.base)?;
        Ok(changes.into_iter().map(|c| c.path).collect())
    }

    fn steps_now(&self, r: &CheckRun) -> Vec<Step> {
        let live = if r.closed { None } else { steps_of(&self.run(&r.id)) };
        live.unwrap_or_else(|| r.steps.clone())
    }

    /// The newest time that each check ran with these files, whoever ran it.
    pub fn task_checks(&self, id: &str) -> Res<TaskChecks> {
        let t = self.db().task(id)?;
        let (list, runs) = {
            let db = self.db();
            (db.checks(&t.project)?.list, db.check_runs(id)?)
        };
        let is_set = !list.is_empty();
        if !is_set || t.is_chat() || t.status != Status::Review || !has_copy(&t) {
            return Ok(TaskChecks { is_set, ..Default::default() });
        }
        let copy = Path::new(&t.folder);
        let changed = self.changed_in(&t)?;
        let tree = match runs.first() {
            None => String::new(),
            // It says its own while it runs: nobody has to look at every file each time.
            Some(r) if !r.closed => r.tree.clone(),
            Some(_) => self.tree_now(&t)?,
        };
        let now: Vec<_> = runs.iter().filter(|r| r.tree == tree).collect();
        let moved = now.first().map(|r| r.moved.clone()).unwrap_or_default();
        let told: Vec<_> = now
            .iter()
            .filter(|r| r.moved.is_empty())
            .flat_map(|r| self.steps_now(r).into_iter().enumerate().map(move |(i, s)| (r, i, s)))
            // One that never got to begin says nothing, unless it is about to.
            .filter(|(r, _, s)| !r.closed || s.state != StepState::Waiting)
            .collect();
        let before = Work::Branch(copy, t.base.clone());
        let row = |check: Check| {
            let last = told.iter().find(|(_, _, s)| s.command == check.command);
            let has_failed =
                |s: &Step| matches!(s.state, StepState::Failed | StepState::Unfinished);
            let gone = scripts::gone(&check.command, read_in(copy));
            let was = |path: &str| before.read(path).ok();
            let touched = scripts::touched(&check.command, was, read_in(copy), &changed);
            CheckRow {
                is_due: is_due(&check, &changed),
                state: last.map(|(_, _, s)| s.state),
                started_at: last.map_or(0, |(_, _, s)| s.started_at),
                seconds: last.map_or(0, |(_, _, s)| s.seconds),
                by_agent: last.is_some_and(|(r, _, _)| r.by_agent),
                said: last
                    .filter(|(_, _, s)| has_failed(s))
                    .map(|(r, i, _)| glimpse(&output(&self.run(&r.id).output(*i))))
                    .unwrap_or_default(),
                gone: gone.map(|s| s.name).unwrap_or_default(),
                touched: touched.unwrap_or_default(),
                check,
            }
        };
        Ok(TaskChecks { is_set, rows: list.into_iter().map(row).collect(), moved })
    }

    /// How each check of its project came out for those files, whoever ran it. Nothing: nobody did.
    pub(in crate::engine) fn checked(
        &self,
        t: &Task,
        tree: &str,
    ) -> Res<Vec<(String, Option<StepState>)>> {
        let db = self.db();
        let (list, runs) = (db.checks(&t.project)?.list, db.check_runs(&t.id)?);
        let is_of_them = |r: &&CheckRun| r.closed && r.tree == tree && r.moved.is_empty();
        let steps: Vec<_> = runs.iter().filter(is_of_them).flat_map(|r| &r.steps).collect();
        let state = |c: &Check| {
            let is_it = |s: &&&Step| s.command == c.command && s.state != StepState::Waiting;
            steps.iter().find(is_it).map(|s| s.state)
        };
        let asked = list.into_iter().filter(|c| c.when != When::Once);
        Ok(asked.map(|c| (c.name.clone(), state(&c))).collect())
    }

    /// All that a check said the last time, for the person or for the agent that has to fix it.
    pub fn check_output(&self, id: &str, command: &str) -> Res<String> {
        let runs = self.db().check_runs(id)?;
        let is_it = |s: &Step| s.command == command && s.state != StepState::Waiting;
        let last = runs.iter().filter(|r| !r.by_agent).find_map(|r| {
            let at = self.steps_now(r).iter().position(is_it)?;
            Some(self.run(&r.id).output(at))
        });
        Ok(output(&last.ok_or(Reason::RequestGone)?))
    }

    /// The files that were there when the checks began and are not the same now.
    pub(super) fn moved_since(&self, t: &Task, tree: &str) -> Res<(String, Vec<String>)> {
        let now = self.tree_now(t)?;
        let moved =
            if now == tree { Vec::new() } else { git::moved(Path::new(&t.folder), tree, &now)? };
        Ok((now, moved))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_check_is_for_the_tasks_that_change_its_places() {
        let of = |when, paths: &[&str], changed: &[&str]| {
            let own = |all: &[&str]| all.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
            is_due(&Check { when, paths: own(paths), ..Default::default() }, &own(changed))
        };
        assert!(of(When::Always, &[], &["README.md"]));
        assert!(!of(When::Always, &[], &[]), "there is no work to check");
        assert!(of(When::Paths, &["src/"], &["README.md", "src/cart.ts"]));
        assert!(of(When::Paths, &["src/pay", "package.json"], &["src/pay/card.ts"]));
        assert!(of(When::Paths, &["package.json"], &["package.json"]));
        for other in ["src.ts", "srcs/a.ts", "web/src/a.ts", "README.md"] {
            assert!(!of(When::Paths, &["src/"], &[other]), "{other}");
        }
        for when in [When::Asked, When::Once] {
            assert!(!of(when, &[], &["src/a.ts"]), "{when:?}");
        }
    }

    #[test]
    fn what_a_failure_shows_first_is_of_the_work() {
        let said = " FAIL  a.test.ts\n\n Tests  1 failed | 47 passed (48)\n\nnpm error Lifecycle script `test` failed\nnpm error code 1\n";
        assert_eq!(glimpse(said), " FAIL  a.test.ts\n Tests  1 failed | 47 passed (48)");
        let only = "npm error code ENOTFOUND\nnpm error network\n";
        assert_eq!(glimpse(only), only.trim_end());
        assert_eq!(glimpse("1\n2\n3\n4\n5\n6\n"), "2\n3\n4\n5\n6");
        assert_eq!(glimpse(""), "");
    }
}
