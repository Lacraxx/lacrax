//! How each project is checked, and each time that the work of a task was.

use super::{CheckRun, Checks, Db, Step, from_json};
use crate::common::Res;
use rusqlite::{Row, params};
use serde_json::json;

const CHECKS: &str = "select project, list, alone_since, proposal, problem, asking from checks";

const RUNS: &str = "select id, task, turn, tree, by_agent, pid, started_at, closed, steps, moved, created_at from check_runs";

/// How far back the last result of each check is looked for.
const RECENT: u32 = 100;

fn read_checks(r: &Row) -> rusqlite::Result<Checks> {
    Ok(Checks {
        project: r.get("project")?,
        list: from_json(r, "list")?,
        alone_since: r.get("alone_since")?,
        proposal: from_json(r, "proposal")?,
        problem: from_json(r, "problem")?,
        asking: from_json(r, "asking")?,
    })
}

fn read_run(r: &Row) -> rusqlite::Result<CheckRun> {
    Ok(CheckRun {
        id: r.get("id")?,
        task: r.get("task")?,
        turn: r.get("turn")?,
        tree: r.get("tree")?,
        by_agent: r.get("by_agent")?,
        pid: r.get("pid")?,
        started_at: r.get::<_, i64>("started_at")? as u64,
        closed: r.get("closed")?,
        steps: from_json(r, "steps")?,
        moved: from_json(r, "moved")?,
        created_at: r.get("created_at")?,
    })
}

impl Db {
    /// Of one that nobody has said how to check, there is nothing in it.
    pub fn checks(&self, project: &str) -> Res<Checks> {
        let known = self.one(&format!("{CHECKS} where project = ?1"), [project], read_checks)?;
        Ok(known.unwrap_or_else(|| Checks { project: project.into(), ..Default::default() }))
    }

    pub fn set_checks(&self, c: &Checks) -> Res<()> {
        self.change(
            "insert or replace into checks (project, list, alone_since, proposal, problem, asking) values (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                c.project,
                json!(c.list).to_string(),
                c.alone_since,
                json!(c.proposal).to_string(),
                json!(c.problem).to_string(),
                json!(c.asking).to_string()
            ],
        )
    }

    /// Those that an AI is looking at.
    pub fn asking_checks(&self) -> Res<Vec<Checks>> {
        self.all(&format!("{CHECKS} where asking <> 'null'"), [], read_checks)
    }

    /// Of a task, the newest first.
    pub fn check_runs(&self, task: &str) -> Res<Vec<CheckRun>> {
        self.all(&format!("{RUNS} where task = ?1 order by n desc"), [task], read_run)
    }

    pub fn open_check_runs(&self) -> Res<Vec<CheckRun>> {
        self.all(&format!("{RUNS} where closed = 0 order by n"), [], read_run)
    }

    /// The last ones of a project, in any of its tasks, the newest first.
    pub fn last_checked(&self, project: &str) -> Res<Vec<CheckRun>> {
        let of_it = "where task in (select id from tasks where project = ?1) and closed = 1";
        let sql = format!("{RUNS} {of_it} order by n desc limit {RECENT}");
        self.all(&sql, [project], read_run)
    }

    pub fn create_check_run(&self, r: &CheckRun) -> Res<()> {
        self.change(
            "insert into check_runs (id, task, turn, tree, by_agent, pid, started_at, closed, steps, created_at)
             values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                r.id,
                r.task,
                r.turn,
                r.tree,
                r.by_agent,
                r.pid,
                r.started_at as i64,
                r.closed,
                json!(r.steps).to_string(),
                r.created_at
            ],
        )
    }

    /// False when it was already like that.
    pub fn set_steps(&self, run: &str, steps: &[Step]) -> Res<bool> {
        self.did_change(
            "update check_runs set steps = ?2 where id = ?1 and steps <> ?2 and closed = 0",
            params![run, json!(steps).to_string()],
        )
    }

    /// `tree` is what the files are now: a check may have left its own report among them.
    pub fn close_check_run(&self, run: &str, tree: &str, moved: &[String]) -> Res<()> {
        self.change(
            "update check_runs set closed = 1, tree = ?2, moved = ?3 where id = ?1",
            params![run, tree, json!(moved).to_string()],
        )
    }

    /// Finished tasks of a project that says how it is checked, whose last turn nobody looked at.
    pub fn unchecked_tasks(&self) -> Res<Vec<String>> {
        let ask = "select tasks.id as id from tasks join checks on checks.project = tasks.project and checks.list <> '[]'
             where tasks.status = 'review' and tasks.discarded = 0 and not exists (
               select 1 from check_runs where check_runs.task = tasks.id and check_runs.turn =
                 (select id from turns where task = tasks.id and aside = '' order by n desc limit 1))";
        self.all(ask, [], |r| r.get("id"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{Check, Project, Status, StepState, Task, Turn};
    use std::path::Path;

    fn with_a_task() -> Db {
        let db = Db::open(Path::new(":memory:")).unwrap();
        let (id, path) = ("p".to_owned(), "C:/shop".to_owned());
        db.add_project(&Project { id, name: "shop".into(), path, is_pinned: false }).unwrap();
        db.create_task(&Task { id: "t".into(), project: "p".into(), ..Default::default() })
            .unwrap();
        db.create_turn("t", &Turn { id: "a".into(), ..Default::default() }).unwrap();
        db
    }

    fn with_list(alone_since: i64) -> Checks {
        let list = vec![Check { command: "npm test".into(), ..Default::default() }];
        Checks { project: "p".into(), list, alone_since, ..Default::default() }
    }

    #[test]
    fn each_ended_turn_is_looked_at_once_and_only_where_there_is_something_to_run() {
        let db = with_a_task();
        let left = || db.unchecked_tasks().unwrap();
        db.set_status("t", Status::Review, None).unwrap();
        assert!(left().is_empty(), "nobody has said how the project is checked");
        db.set_checks(&with_list(0)).unwrap();
        assert_eq!(left(), ["t"]);
        for status in [Status::Running, Status::Question, Status::Done] {
            db.set_status("t", status, None).unwrap();
            assert!(left().is_empty(), "{status:?}");
        }
        db.set_status("t", Status::Review, None).unwrap();
        let run = |id: &str, turn: &str| CheckRun {
            id: id.into(),
            task: "t".into(),
            turn: turn.into(),
            closed: true,
            ..Default::default()
        };
        db.create_check_run(&run("r1", "a")).unwrap();
        assert!(left().is_empty());
        db.create_turn("t", &Turn { id: "b".into(), ..Default::default() }).unwrap();
        assert_eq!(left(), ["t"], "there is new work in it");
        db.delete_task("t").unwrap();
        assert!(db.check_runs("t").unwrap().is_empty());
    }

    #[test]
    fn a_run_that_ended_does_not_change_any_more() {
        let db = with_a_task();
        let run = CheckRun { id: "r".into(), task: "t".into(), ..Default::default() };
        db.create_check_run(&run).unwrap();
        let steps = [Step { state: StepState::Passed, ..Default::default() }];
        assert!(db.set_steps("r", &steps).unwrap());
        assert!(!db.set_steps("r", &steps).unwrap(), "it was already like that");
        db.close_check_run("r", "tree", &["a.ts".into()]).unwrap();
        assert!(!db.set_steps("r", &[]).unwrap());
        let [r] = &db.check_runs("t").unwrap()[..] else { panic!() };
        assert_eq!(
            (r.steps[0].state, r.tree.as_str(), r.moved.len()),
            (StepState::Passed, "tree", 1)
        );
        assert!(db.open_check_runs().unwrap().is_empty());
    }

    #[test]
    fn a_project_that_goes_comes_back_without_running_anything_by_itself() {
        let db = with_a_task();
        db.set_checks(&with_list(5)).unwrap();
        db.remove_project("p").unwrap();
        let back = db.checks("p").unwrap();
        assert_eq!((back.list.len(), back.alone_since), (1, 0));
    }
}
