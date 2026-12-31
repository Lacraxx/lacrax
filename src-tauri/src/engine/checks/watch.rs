//! The checks of a task while they run: how they begin, are followed to the end and stop.

use super::{is_plain, read_in, runner, scripts, task::is_due};
use crate::{
    ai::{self, EventReader, Message, MessageKind, Verb},
    common::{Problem, Reason, Res, now},
    db::{Check, CheckRun, Status, Step, StepState, Task, Turn, When},
    engine::Engine,
    git,
};
use std::path::Path;
use uuid::Uuid;

/// Those that its agent ran itself, just as they are, and that no action after them could change.
fn passed_in<'a>(list: &'a [Check], said: &[Message]) -> Vec<&'a Check> {
    let actions: Vec<_> = said.iter().filter(|m| m.kind == MessageKind::Action).collect();
    let is_check = |m: &Message| list.iter().any(|c| c.command == m.text.trim());
    let is_harmless = |m: &&&Message| match m.verb {
        Some(Verb::Read | Verb::Search | Verb::Open | Verb::Propose) => true,
        Some(Verb::Run) => is_check(m),
        _ => false,
    };
    // Its terminal stays in the folder where it went, and there it is another command.
    let is_away = |m: &Message| {
        let words = m.text.split(|c: char| c.is_whitespace() || "&;|(".contains(c));
        m.verb == Some(Verb::Run)
            && words.into_iter().any(|w| matches!(w, "cd" | "pushd" | "Set-Location" | "chdir"))
    };
    if actions.iter().any(|m| is_away(m)) {
        return Vec::new();
    }
    let has_passed = |c: &&Check| {
        let Some(at) = actions.iter().rposition(|m| m.text.trim() == c.command) else {
            return false;
        };
        let m = actions[at];
        let is_good = m.verb == Some(Verb::Run) && !m.error && !m.live && m.denied.is_none();
        // Left behind, it had not ended when its agent went on.
        let has_ended =
            !m.result.contains("in background") && !m.result.contains("in the background");
        is_good && has_ended && actions[at + 1..].iter().all(|m| is_harmless(&m))
    };
    list.iter().filter(has_passed).collect()
}

impl Engine {
    /// What the agent of a task knows of how its work will be checked.
    pub(in crate::engine) fn told_of_checks(&self, project: &str) -> Res<String> {
        let list = self.db().checks(project)?.list;
        let line = |c: &Check| {
            let when = match c.when {
                When::Always => "always",
                When::Paths => &format!("if something in {} changed", c.paths.join(", ")),
                When::Asked => "only if the person asks for it",
            };
            format!("\n- `{}`: {when}", c.command)
        };
        let all: String = list.iter().filter(|c| is_plain(&c.command)).map(line).collect();
        if all.is_empty() {
            return Ok(all);
        }
        Ok(format!(
            "\n\nThe person has chosen how the work in this project is checked when you end, with these commands, at the \
             top of the project. You can run them yourself while you work, each one just as it is written:{all}"
        ))
    }

    /// Runs some of the checks that the person approved, and no other command, in their folder.
    pub fn check_task(&self, id: &str, commands: &[String]) -> Res<()> {
        let _folders = self.lock_folders();
        let t = self.db().task(id)?;
        if t.status != Status::Idle || t.is_chat() {
            return Err(Reason::RequestGone.into());
        }
        self.mend_task(id)?;
        let list = self.db().checks(&t.project)?.list;
        let folder = Path::new(&t.folder);
        let is_there = |c: &&Check| scripts::gone(&c.command, read_in(folder)).is_none();
        let is_asked = |c: &&Check| commands.contains(&c.command);
        let asked: Vec<_> = list.iter().filter(is_asked).filter(is_there).collect();
        if asked.is_empty() {
            return Err(Reason::RequestGone.into());
        }
        let step = |c: &Check| Step { command: c.command.clone(), ..Default::default() };
        let steps: Vec<_> = asked.into_iter().map(step).collect();
        // Before `step`: in a large project it takes a while, and the watcher goes on.
        let tree = self.tree_now(&t)?;
        {
            let _step = self.lock_step();
            self.is_alone(&t)?;
            let is_running = self.db().open_check_runs()?.iter().any(|r| r.task == id);
            if self.is_leaving() || is_running || self.db().task(id)?.status != Status::Idle {
                return Err(Reason::TaskBusy.into());
            }
            let turn = self.last_turn(id)?.id;
            let run = Uuid::new_v4().to_string();
            let (pid, started_at) = runner::open(&self.program, &self.run(&run), folder, &steps)?;
            let saved = self.db().create_check_run(&CheckRun {
                id: run,
                task: id.into(),
                turn,
                tree,
                pid,
                started_at,
                steps,
                created_at: now(),
                ..Default::default()
            });
            if saved.is_err() {
                // Nobody could follow it nor stop it later.
                ai::stop(pid, started_at);
            }
            saved?;
        }
        self.checks_changed(id);
        Ok(())
    }

    /// The person does not want to wait. Those that had already ended still count.
    pub fn stop_checks(&self, id: &str) -> Res<()> {
        let open = self.db().open_check_runs()?;
        for r in open.iter().filter(|r| r.task == id) {
            ai::stop(r.pid, r.started_at);
            self.end_checks(r)?;
        }
        Ok(())
    }

    /// Before the files of its folder change: what they said would be of other ones.
    pub(in crate::engine) fn drop_checks(&self, id: &str) -> Res<()> {
        let open = self.db().open_check_runs()?;
        for r in open.iter().filter(|r| r.task == id) {
            ai::stop(r.pid, r.started_at);
            self.db().close_check_run(&r.id, "", &[])?;
        }
        Ok(())
    }

    /// The same with those of any task, before an agent begins to work there.
    pub(in crate::engine) fn drop_checks_in(&self, folder: &str) -> Res<()> {
        let open = self.db().open_check_runs()?;
        for r in open {
            if self.db().task(&r.task)?.folder == folder {
                self.drop_checks(&r.task)?;
                self.checks_changed(&r.task);
            }
        }
        Ok(())
    }

    /// Lacrax is closing for good.
    pub(in crate::engine) fn stop_all_checks(&self) -> Res<()> {
        let open = self.db().open_check_runs()?;
        for r in &open {
            // One that cannot be written down does not leave the others running.
            self.guard(&format!("checks of {}", r.task), || self.drop_checks(&r.task));
        }
        Ok(())
    }

    /// One round, apart from the one of the agents: looking at every file takes its time.
    pub fn watch_checks(&self) {
        if self.is_leaving() {
            return;
        }
        self.guard("watching the checks", || {
            let open = self.db().open_check_runs()?;
            for r in &open {
                self.guard(&format!("checks of {}", r.task), || self.follow(r));
            }
            Ok(())
        });
        self.guard("watching who proposes checks", || self.follow_proposing());
        self.guard("looking at what has ended", || {
            let ended = self.db().unchecked_tasks()?;
            for id in ended {
                self.guard(&format!("the end of {id}"), || self.look_at_ended(&id));
            }
            Ok(())
        });
    }

    fn follow(&self, r: &CheckRun) -> Res<()> {
        // Checked before reading: otherwise an ending written in between is lost.
        if !ai::is_alive(r.pid, r.started_at) {
            return self.end_checks(r);
        }
        let said = runner::steps_of(&self.run(&r.id));
        if let Some(steps) = said
            && self.db().set_steps(&r.id, &steps)?
        {
            self.checks_changed(&r.task);
        }
        Ok(())
    }

    /// Its program is gone: what it managed to say is what there is.
    fn end_checks(&self, r: &CheckRun) -> Res<()> {
        // While git looks at the folder, nobody puts other files in it.
        let _folders = self.lock_folders();
        if !self.db().open_check_runs()?.iter().any(|open| open.id == r.id) {
            return Ok(());
        }
        let mut steps = runner::steps_of(&self.run(&r.id)).unwrap_or_else(|| r.steps.clone());
        for s in steps.iter_mut().filter(|s| s.state == StepState::Running) {
            s.state = StepState::Unfinished;
        }
        let t = self.db().task(&r.task)?;
        let after = self.moved_since(&t, &r.tree);
        {
            let db = self.db();
            // If git cannot say how the files are, nobody knows what this was said of.
            let (tree, moved) = after.as_ref().cloned().unwrap_or_default();
            db.together(|| {
                db.set_steps(&r.id, &steps)?;
                db.close_check_run(&r.id, &tree, &moved)
            })?;
        }
        self.checks_changed(&r.task);
        after.map(drop)
    }

    /// Once for each turn that ends: what its agent had already checked, and what runs by itself.
    fn look_at_ended(&self, id: &str) -> Res<()> {
        let folders = self.lock_folders();
        // Read with the lock taken: the person may have gone on with it.
        if !self.db().unchecked_tasks()?.iter().any(|x| x == id) {
            return Ok(());
        }
        let t = self.db().task(id)?;
        let last = self.last_turn(id)?;
        let checks = self.db().checks(&t.project)?;
        let own = self.checked_by_agent(&t, &last, &checks.list);
        // Written down whatever happens: it is not looked at again and again.
        let (tree, steps) = own.as_ref().cloned().unwrap_or_default();
        self.db().create_check_run(&CheckRun {
            id: Uuid::new_v4().to_string(),
            task: id.into(),
            turn: last.id.clone(),
            tree,
            by_agent: true,
            closed: true,
            steps,
            created_at: now(),
            ..Default::default()
        })?;
        self.checks_changed(id);
        if checks.alone_since > 0 && t.since >= checks.alone_since {
            let changed = self.changed_in(&t)?;
            let due = checks.list.iter().filter(|c| is_due(c, &changed));
            let due: Vec<_> = due.map(|c| c.command.clone()).collect();
            drop(folders);
            // The exam is of Lacrax, also when its agent says that it passed.
            let begun = if due.is_empty() { Ok(()) } else { self.check_task(id, &due) };
            // The person got there first: nothing went wrong.
            let is_late = |p: &Problem| {
                matches!(p.reason, Reason::RequestGone | Reason::TaskBusy | Reason::FolderBusy)
            };
            begun.or_else(|p| if is_late(&p) { Ok(()) } else { Err(p) })?;
        }
        own.map(drop)
    }

    fn checked_by_agent(&self, t: &Task, last: &Turn, list: &[Check]) -> Res<(String, Vec<Step>)> {
        // It checked its copy: with what others had done meanwhile, these are other files.
        let arrival = self.db().arrival(&last.id)?;
        if !last.copy.is_empty() && !arrival.is_some_and(|a| a.after == a.copy) {
            return Ok(Default::default());
        }
        let mut reader = EventReader::new(t.ai, &t.folder);
        reader.read(&self.run(&last.id).events());
        let passed = passed_in(list, &reader.messages);
        if passed.is_empty() {
            return Ok(Default::default());
        }
        let folder = Path::new(&t.folder);
        let since = self.at_rest_since(t, Some(last))?;
        let is_later = |path: &str| {
            let touched = folder.join(path).metadata().and_then(|m| m.modified()).ok();
            since.zip(touched).is_some_and(|(since, touched)| touched > since)
        };
        let tree = self.tree_now(t)?;
        let is_own = |path: &str| last.own.iter().any(|b| b.path == path);
        // Somebody else changed a file while it worked, or went on after it: also back to before.
        let is_of_others = last.point.is_empty()
            || git::own_between(folder, &last.point, &tree, None)?.iter().any(|b| !is_own(&b.path));
        if is_of_others || last.own.iter().any(|b| is_later(&b.path)) {
            return Ok(Default::default());
        }
        let step = |c: &&Check| Step {
            command: c.command.clone(),
            state: StepState::Passed,
            ..Default::default()
        };
        Ok((tree, passed.iter().map(step).collect()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn action(verb: Verb, text: &str) -> Message {
        Message { live: false, ..Message::begins("a", verb, text.into()) }
    }

    #[test]
    fn what_its_agent_checked_counts_only_if_nothing_came_after_it() {
        let list =
            ["npm run lint", "npm test"].map(|c| Check { command: c.into(), ..Default::default() });
        let passed = |said: &[Message]| -> Vec<String> {
            passed_in(&list, said).into_iter().map(|c| c.command.clone()).collect()
        };
        let (lint, test) = (action(Verb::Run, "npm run lint"), action(Verb::Run, "npm test"));
        let edit = action(Verb::Edit, "src/a.ts");
        let all = [edit.clone(), lint.clone(), test.clone(), action(Verb::Read, "a.ts")];
        assert_eq!(passed(&all), ["npm run lint", "npm test"]);
        assert_eq!(passed(&[lint.clone(), edit, test.clone()]), ["npm test"]);
        let after = |verb, text: &str| passed(&[test.clone(), action(verb, text)]);
        assert!(after(Verb::Run, "sed -i s/a/b/ src/a.ts").is_empty());
        assert!(after(Verb::Delegate, "Fix it").is_empty());
        assert!(after(Verb::Use, "a server").is_empty());
        let but = |change: fn(&mut Message)| {
            let mut m = test.clone();
            change(&mut m);
            passed(&[m])
        };
        assert!(but(|m| m.error = true).is_empty());
        assert!(but(|m| m.live = true).is_empty(), "it was cut");
        assert!(but(|m| m.text = "npm test -- one".into()).is_empty());
        assert!(but(|m| m.result = "Command running in background with ID: b1".into()).is_empty());
        for away in ["cd web && ls", "pushd web", "(cd web; ls)"] {
            assert!(passed(&[action(Verb::Run, away), test.clone()]).is_empty(), "{away}");
        }
    }
}
