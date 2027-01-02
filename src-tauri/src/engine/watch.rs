//! The watcher: looks at the agents, rebuilds every status from disk and starts what waits.

use super::{Engine, Event, Notice, STOPPED, copies::names_folder};
use crate::{
    ai::{self, Ai, Finish, Launch, Limit, Run, permissions},
    common::{Reason, Res, now, truncate_text},
    db::{Decision, Review, SpentLimit, Status, Task, Turn},
    git,
};
use std::{collections::HashSet, fs, path::Path, sync::TryLockError};

/// How far what an AI was opened for has come.
pub(super) struct Progress {
    pub(super) initialized: bool,
    pub(super) finish: Option<Finish>,
}

/// What the AI of a turn said to end it or, if it did not get there, why.
pub(super) fn ending(ai: Ai, run: &Run, finish: Option<&Finish>, initialized: bool) -> Res<String> {
    let Some(f) = finish else {
        let err = fs::read_to_string(run.errors()).unwrap_or_default();
        // Once it began, what is written there is not why it ended.
        let is_why = !initialized && !err.trim().is_empty();
        return Err(if is_why { ai.said(&err) } else { Reason::ProcessClosed.into() });
    };
    match (f.error, f.reason) {
        (false, _) => Ok(f.text.clone()),
        (true, Some(reason)) => Err(reason.with(&f.text)),
        (true, None) => Err(ai.said(&f.text)),
    }
}

/// The window of the plan that let it go no further.
pub(super) fn ran_out(f: &Finish) -> Option<Limit> {
    f.limit.clone().filter(|_| f.error)
}

fn review(text: &str) -> Decision {
    Decision::Review(Review { summary: truncate_text(text, 600) })
}

/// What a turn that is over leaves its task waiting for. `spent` is what it ran out of.
pub(super) fn outcome(
    t: &Task,
    run: &Run,
    finish: Option<&Finish>,
    initialized: bool,
    spent: Option<Limit>,
) -> (Status, Decision) {
    if let Some(limit) = spent {
        return (Status::Limit, Decision::Limit(SpentLimit { limit }));
    }
    let was_stopped = || fs::read_to_string(run.done()).is_ok_and(|said| said == STOPPED);
    if finish.is_none() && was_stopped() {
        return (Status::Stopped, Decision::Problem(Reason::StoppedByPerson.into()));
    }
    match ending(t.ai, run, finish, initialized) {
        Err(problem) => (Status::Stopped, Decision::Problem(problem)),
        Ok(text) if t.is_chat() => (Status::Idle, review(&text)),
        Ok(text) => match ai::split_question(&text) {
            (_, Some(question)) => (Status::Question, Decision::Question(question)),
            (text, None) => (Status::Idle, review(&ai::unmarked(&text))),
        },
    }
}

impl Engine {
    /// One round of the watcher: rebuilds every status from disk, also after reopening.
    pub fn tick(&self) {
        let _step = self.lock_step();
        if self.is_leaving() {
            return;
        }
        self.guard("watching", || {
            let tasks = self.db().open_tasks()?;
            for t in tasks.iter().filter(|t| t.status != Status::Queued) {
                self.guard(&format!("task {}", t.id), || self.check(t));
            }
            Ok(())
        });
        self.guard("watching who sums up", || self.check_compactions());
        self.guard("watching what they left running", || self.check_running());
        self.guard("watching the agents", || self.check_builders());
        self.dispatch_unless_moving();
    }

    pub(super) fn dispatch(&self) {
        let _step = self.lock_step();
        self.dispatch_unless_moving();
    }

    /// With the files of a folder on their way somewhere else, whoever waits begins a round later.
    fn dispatch_unless_moving(&self) {
        let folders = match self.folders.try_lock() {
            Ok(folders) => Some(folders),
            Err(TryLockError::Poisoned(e)) => Some(e.into_inner()),
            Err(TryLockError::WouldBlock) => None,
        };
        self.dispatch_now(folders.is_some());
    }

    /// What its AI wrote since the last round, in a turn or to sum it up.
    pub(super) fn progress(&self, t: &Task, run: &str) -> Res<Progress> {
        let events = self.run(run).events();
        let (is_new, moved_on, (ai, limits), (model, session), progress) =
            self.with_reader(t, run, |l| {
                let is_new = l.read(&events);
                let progress = Progress { initialized: l.initialized, finish: l.finish.clone() };
                let names = (l.model.clone(), l.session.clone());
                (is_new, is_new && l.moved_on(), (l.ai(), l.new_limits()), names, progress)
            });
        if is_new {
            self.conversation_changed(&t.id);
        }
        if moved_on {
            self.tasks_changed();
        }
        // The one that sums it up may not be who goes on with it.
        let is_its_own = progress.initialized && ai == t.ai;
        if is_its_own && self.db().mark_session_started(t, &model, &session)? {
            self.tasks_changed();
        }
        // Not only when new: the window could have read them first, and each one comes once.
        self.learn_limits(ai, limits)?;
        Ok(progress)
    }

    /// What its agent wrote since the last round, and what becomes of the task with it.
    pub(super) fn check(&self, t: &Task) -> Res<()> {
        let turn = self.last_turn(&t.id)?;
        let run = self.run(&turn.id);
        // Checked before reading: otherwise an ending written in between is lost.
        let live = ai::is_alive(turn.pid, turn.started_at);
        let progress = self.progress(t, &turn.id)?;
        if live {
            self.note_running(t, &turn)?;
            match self.at_rest(t, &turn) {
                Some(answers) => self.rest(t, turn, &progress, answers),
                None => self.check_permission(t, &run),
            }
        } else if self.is_in_copy(t) {
            // First what it did has to get to the folder, which nobody waits for here.
            Ok(())
        } else {
            self.conclude(t, &turn, &progress)
        }
    }

    /// It is at work, unless it waits for a permission that the person did not give for good.
    pub(super) fn check_permission(&self, t: &Task, run: &Run) -> Res<()> {
        let Some(asked) = t.ai.pending(run, Path::new(&t.folder)) else {
            return self.change_status(t, Status::Running, None);
        };
        if self.is_in_copy(t) && names_folder(&asked, &self.own_folder(t)) {
            return permissions::turn_back(run, &asked.id, &t.folder);
        }
        // What cannot be read is not allowed: it is asked for.
        let is_allowed = |c: &String| self.db().is_allowed(&t.project, c).unwrap_or(false);
        if asked.command.as_ref().is_some_and(is_allowed) {
            return permissions::answer(run, &asked.id, true, None, false);
        }
        let decision = Some(Decision::Permission(asked));
        if t.decision != decision {
            self.count_changes(t)?;
        }
        self.change_status(t, Status::Permission, decision)
    }

    /// Its agent is gone: it goes on with what is left to read, or it ends for the person.
    pub(super) fn conclude(&self, t: &Task, turn: &Turn, progress: &Progress) -> Res<()> {
        let (status, decision) = self.how_it_ended(t, turn, progress)?;
        // Whatever it left unread is next. If that cannot go, it is told as ended all the same.
        let is_done = status == Status::Idle && !self.was_stopped(turn);
        let went_on = if is_done { self.go_on(t, turn) } else { Ok(false) };
        if matches!(went_on, Ok(true)) {
            return Ok(());
        }
        self.finish_turn(t, turn, status, decision)?;
        if t.compacts_next && (is_done || status == Status::Question) && !self.is_leaving() {
            // Its answer is there to be read meanwhile. If it cannot, nothing of it changes.
            self.guard("summing up", || {
                let t = self.db().task(&t.id)?;
                self.begin_compacting(&t)
            });
        }
        went_on.map(drop)
    }

    /// What it leaves its task waiting for, and what it said of its plan.
    pub(super) fn how_it_ended(
        &self,
        t: &Task,
        turn: &Turn,
        progress: &Progress,
    ) -> Res<(Status, Decision)> {
        let finish = progress.finish.as_ref();
        if let Some(f) = finish {
            self.learn_session(t.ai, f)?;
        }
        let spent = finish.and_then(ran_out).map(|l| self.spent(t.ai, l)).transpose()?;
        Ok(outcome(t, &self.run(&turn.id), finish, progress.initialized, spent))
    }

    /// Its figures and its changes, once its agent is gone.
    pub(super) fn end_turn(&self, t: &Task, turn: &Turn) -> Res<()> {
        let run = self.run(&turn.id);
        // One that stays may still ask for something.
        if turn.rests == 0 && !self.was_stopped(turn) {
            let _ = fs::write(run.done(), "");
        }
        let tokens = self.with_reader(t, &turn.id, |l| {
            l.read(&run.events());
            l.tokens
        });
        // It goes on being its work if git cannot say it: only the window does not have it.
        let own = self.own_in(t, turn).unwrap_or_else(|e| {
            self.log.write(&format!("work of {}: {:?}, {}", t.id, e.reason, e.detail));
            Vec::new()
        });
        self.db().close_turn(&turn.id, tokens, &own)?;
        self.count_changes(t)
    }

    pub(super) fn finish_turn(
        &self,
        t: &Task,
        turn: &Turn,
        status: Status,
        decision: Decision,
    ) -> Res<()> {
        self.end_turn(t, turn)?;
        self.change_status(t, status, Some(decision))?;
        self.forget_reader(&t.id);
        self.conversation_changed(&t.id);
        self.tasks_changed();
        Ok(())
    }

    pub(super) fn change_status(
        &self,
        t: &Task,
        status: Status,
        decision: Option<Decision>,
    ) -> Res<()> {
        if !self.db().set_status(&t.id, status, decision.as_ref())? {
            return Ok(());
        }
        self.tasks_changed();
        // Before the new one: with the window in front, that one does not come out.
        self.settled(&t.id);
        let a = self.db().settings();
        let wanted = match status {
            Status::Permission | Status::Question | Status::Limit => a.notify_decision,
            Status::Idle => a.notify_done,
            Status::Stopped => a.notify_error,
            _ => false,
        };
        if wanted && !self.is_leaving() {
            let (task, title) = (t.id.clone(), t.title.clone());
            let project = self.db().project(&t.project).map(|p| p.name).unwrap_or_default();
            (self.notify)(Event::Notice(Notice {
                task,
                title,
                project,
                ai: t.ai,
                status,
                decision,
            }));
        }
        Ok(())
    }

    /// `are_still`: whoever calls has the lock of the folders, so nobody else moves their files.
    pub(super) fn dispatch_now(&self, are_still: bool) {
        if self.is_leaving() {
            return;
        }
        self.guard("starting tasks", || {
            let tasks = self.db().open_tasks()?;
            let (queued, begun): (Vec<_>, Vec<_>) =
                tasks.iter().partition(|t| t.status == Status::Queued);
            let mut busy: HashSet<&str> = begun.iter().map(|t| t.folder.as_str()).collect();
            for t in queued {
                let is_time = are_still && t.starts_at <= now() && !t.is_compacting;
                if !is_time || !busy.insert(&t.folder) {
                    // By then its folder will be another way.
                    let turn = self.last_turn(&t.id)?;
                    self.db().set_point(&turn.id, "", "")?;
                } else if let Err(e) = self.start(t) {
                    self.change_status(t, Status::Stopped, Some(Decision::Problem(e)))?;
                }
            }
            Ok(())
        });
    }

    pub(super) fn start(&self, t: &Task) -> Res<()> {
        let mut turn = self.last_turn(&t.id)?;
        if self.is_in_copy(t) {
            self.db().set_copy(&turn.id, &t.folder)?;
        } else if turn.point.is_empty() && !t.is_chat() {
            turn = self.at_point(t, turn);
            self.db().set_point(&turn.id, &turn.point, &turn.base)?;
        }
        // Whoever looked at it while it waited read it as of another folder.
        if let Some(known) = self.readers().tasks.get_mut(&t.id) {
            known.remove(&turn.id);
        }
        self.tell_place(t, &turn)?;
        // Nobody else acts in that folder from now on, nor in that conversation.
        self.leave_all(|x| x.folder == t.folder)?;
        self.drop_checks_in(&t.folder)?;
        self.db().set_status(&t.id, Status::Running, None)?;
        let (pid, started_at) = self.launch(t, &self.run(&turn.id), false)?;
        let saved = self.db().set_process(&turn.id, pid, started_at);
        if saved.is_err() {
            // Nobody could watch it nor stop it later.
            ai::stop(pid, started_at);
        }
        saved?;
        self.tasks_changed();
        Ok(())
    }

    /// Opens its AI for a turn, or only to sum up the conversation.
    pub(super) fn launch(&self, t: &Task, run: &Run, compacts: bool) -> Res<(u32, u64)> {
        let (rules, plugin) = self.crew_of(t)?;
        let mut reads = self.given_to(&t.id)?;
        if self.is_in_copy(t) {
            // It may remember it from before, and somebody else is at work there.
            reads.push(self.own_folder(t));
        }
        let folder = Path::new(&t.folder);
        let keys = if t.is_chat() { Vec::new() } else { git::keys_in(folder)? };
        let settings = self.db().settings();
        let seconds = settings.permission_hours.clamp(1, 168) * 3600;
        t.ai.launch(
            &self.profile(t.ai)?,
            &self.program,
            &Launch {
                run,
                folder,
                session: &t.session,
                is_new: !t.session_started,
                forks_at: &t.forks_at,
                model: &t.model,
                effort: &t.effort,
                permissions: &t.permissions,
                seconds,
                rules: &rules,
                plugin: plugin.as_deref(),
                reads: &reads,
                keys: &keys,
                only_answers: false,
                compact_at: if t.compact_at > 0 { t.compact_at } else { settings.compact_at },
                compacts,
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::TestFolder;

    #[test]
    fn why_a_turn_ended_is_told_by_whoever_knows_it() {
        let folder = TestFolder::new();
        let run = Run::new(&*folder);
        let finish =
            |error, reason| Finish { error, text: "Its words".into(), limit: None, reason };
        let end = |f: Option<Finish>, initialized| {
            ending(Ai::CODEX, &run, f.as_ref(), initialized).map_err(|p| (p.reason, p.detail))
        };
        assert_eq!(end(Some(finish(false, None)), true), Ok("Its words".into()));
        let own = |reason, detail: &str| Err((reason, detail.to_owned()));
        let failed = end(Some(finish(true, None)), true);
        assert_eq!(failed, own(Reason::CodexError, "Its words"));
        let known = end(Some(finish(true, Some(Reason::CodexSignedOut))), true);
        assert_eq!(known, own(Reason::CodexSignedOut, "Its words"));
        // It said nothing at the end: only one that never began left there why.
        let closed = own(Reason::ProcessClosed, "");
        assert_eq!(end(None, false), closed);
        fs::write(run.errors(), " \n").unwrap();
        assert_eq!(end(None, false), closed);
        fs::write(run.errors(), "Invalid API key\n").unwrap();
        assert_eq!(end(None, false), own(Reason::CodexError, "Invalid API key"));
        assert_eq!(end(None, true), closed);
    }
}
