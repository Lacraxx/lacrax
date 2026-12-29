//! Going back to before a message, and taking up again what was put aside with it.

use super::{
    Engine, Said,
    compact::runs_of,
    copies::has_copy,
    watch::{outcome, ran_out},
};
use crate::{
    common::{Problem, Reason, Res, now},
    db::{Rewind, Status, Task, Turn},
    git::{self, Now},
};
use serde::Serialize;
use std::{
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

/// What going back would do to the files of the copy, as they are now.
#[derive(Serialize, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RewindCheck {
    /// They were not there then.
    pub gone: Vec<String>,
    pub back: Vec<String>,
    /// Those of them that somebody touched after its agent ended.
    pub own: Vec<String>,
}

/// What the conversation is about to be: what leaves it, what comes back and where it goes on.
struct Turning<'a> {
    /// The turn after which something is put aside.
    place: &'a str,
    aside: &'a [Turn],
    back: Option<&'a Rewind>,
    point: &'a str,
    session: String,
    session_started: bool,
    forks_at: String,
}

/// Where a message is in its conversation, if everything can be again as it was before it.
fn way_back(t: &Task, turns: &[Turn], turn: &str) -> Res<usize> {
    if t.discarded {
        return Err(Reason::WorkDiscarded.into());
    }
    let at = turns.iter().position(|x| x.id == turn).ok_or(Reason::RequestGone)?;
    if turns[at].point.is_empty() {
        return Err(Reason::PointMissing.into());
    }
    is_same_base(t, &turns[at].base).map(|()| at)
}

/// Its agent brought what others did: with the files of before, merging its branch would undo it.
fn is_same_base(t: &Task, then: &str) -> Res<()> {
    if t.base == then { Ok(()) } else { Err(Reason::BranchMovedOn.into()) }
}

impl Engine {
    /// Every file of the copy as it is now. Without it the task goes on, and nobody can go back.
    pub(super) fn point_now(&self, t: &Task) -> String {
        if t.is_chat() {
            return String::new();
        }
        let tree = self
            .repo_of(t)
            .and_then(|repo| Now::of(&repo, Path::new(&t.folder), &t.branch).map(|n| n.tree));
        tree.unwrap_or_else(|e| self.without_point(t, &e))
    }

    pub(super) fn without_point(&self, t: &Task, e: &Problem) -> String {
        self.log.write(&format!("point of {}: {:?}, {}", t.id, e.reason, e.detail));
        String::new()
    }

    /// The turn that is about to begin, with how everything was right before it.
    pub(super) fn at_point(&self, t: &Task, turn: Turn, point: String) -> Turn {
        let keep = |point: &String| {
            self.repo_of(t).and_then(|repo| git::keep(&repo, [&t.id, &turn.id], point))
        };
        let kept = if point.is_empty() { Ok(()) } else { keep(&point) };
        let point = kept.map_or_else(|e| self.without_point(t, &e), |()| point);
        Turn { point, base: t.base.clone(), ..turn }
    }

    /// A task with its conversation. What the person merged of it is still its own work.
    fn read_whole(&self, id: &str) -> Res<(Task, Vec<Turn>, Vec<Rewind>)> {
        let t = self.db().task(id)?;
        if t.status.is_closed() && !t.discarded {
            self.settle_base(&t)?;
        }
        let db = self.db();
        Ok((db.task(id)?, db.turns(id)?, db.rewinds(id)?))
    }

    pub fn check_rewind(&self, id: &str, turn: &str) -> Res<RewindCheck> {
        let _copies = self.lock_copies();
        let (t, turns, _) = self.read_whole(id)?;
        let at = way_back(&t, &turns, turn)?;
        let (repo, copy) = (self.repo_of(&t)?, Path::new(&t.folder));
        if !has_copy(&t) {
            let way = git::way(&repo, &git::tree_of(&repo, &t.branch)?, &turns[at].point)?;
            return Ok(RewindCheck { gone: way.gone, back: way.back, own: Vec::new() });
        }
        let look = || Now::of(&repo, copy, &t.branch);
        // Its agent may be halfway through writing one of them.
        let now = look().or_else(|e| if t.status.is_open() { look() } else { Err(e) })?;
        let git::Way { gone, back } = git::way(copy, &now.tree, &turns[at].point)?;
        let since = self.at_rest_since(&t, turns.last())?;
        let is_own = |path: &&String| {
            let touched = copy.join(path).metadata().and_then(|m| m.modified()).ok();
            since.zip(touched).is_some_and(|(since, touched)| touched > since)
        };
        let own = gone.iter().chain(&back).filter(is_own).cloned().collect();
        Ok(RewindCheck { gone, back, own })
    }

    /// When Lacrax or an agent last wrote in the copy. Nothing: there is an agent at work in it.
    pub(super) fn at_rest_since(&self, t: &Task, last: Option<&Turn>) -> Res<Option<SystemTime>> {
        if t.status.is_open() {
            return Ok(None);
        }
        let ended = last.and_then(|x| self.run(&x.id).done().metadata().ok()?.modified().ok());
        let moved = self
            .db()
            .rewinds(&t.id)?
            .last()
            .map(|r| UNIX_EPOCH + Duration::from_millis(r.created_at.max(0).unsigned_abs()));
        Ok(ended.max(moved))
    }

    /// Everything as it was before a message, which the person gets back to write it again.
    pub fn rewind(&self, id: &str, turn: &str) -> Res<Said> {
        let _copies = self.lock_copies();
        let (t, turns, _) = self.read_whole(id)?;
        self.db().project(&t.project)?;
        way_back(&t, &turns, turn)?;
        self.stop(id)?;
        self.restore_copy(&t)?;
        // Again: what its agent did until it stopped counts too.
        let (t, turns, _) = self.read_whole(id)?;
        let at = way_back(&t, &turns, turn)?;
        let (before, aside) = turns.split_at(at);
        let (session, forks_at) = self.last_known(&t, before)?.unwrap_or_default();
        let session_started = !session.is_empty();
        let session = if session_started { session } else { Uuid::new_v4().to_string() };
        self.turn_to(
            &t,
            &Turning {
                place: before.last().map_or("", |x| &x.id),
                aside,
                back: None,
                point: &aside[0].point,
                session,
                session_started,
                forks_at,
            },
        )?;
        let asked = &aside[0];
        Ok(Said {
            text: asked.instruction.clone(),
            images: self.images_of(asked),
            attached: self.attached_of(asked),
            comments: Vec::new(),
            how: None,
        })
    }

    /// Everything as it was when the person went back. What is in its place now is put aside.
    pub fn recover(&self, id: &str, rewind: &str) -> Res<()> {
        let _copies = self.lock_copies();
        let (t, turns, rewinds) = self.read_whole(id)?;
        self.db().project(&t.project)?;
        if t.status.is_open() {
            return Err(Reason::TaskBusy.into());
        }
        self.stop(id)?;
        if t.discarded {
            return Err(Reason::WorkDiscarded.into());
        }
        let r = rewinds.iter().find(|r| r.id == rewind).ok_or(Reason::RequestGone)?;
        // It may have been put aside itself: that one goes first.
        let at = match turns.iter().position(|x| x.id == r.place) {
            Some(i) => i + 1,
            None if r.place.is_empty() => 0,
            None => return Err(Reason::RequestGone.into()),
        };
        is_same_base(&t, &r.base)?;
        self.restore_copy(&t)?;
        self.turn_to(
            &t,
            &Turning {
                place: &r.place,
                aside: &turns[at..],
                back: Some(r),
                point: &r.point,
                session: r.session.clone(),
                session_started: r.session_started,
                forks_at: r.forks_at.clone(),
            },
        )
    }

    /// The files first, and then the conversation: closing Lacrax in between leaves all as it was.
    fn turn_to(&self, t: &Task, to: &Turning) -> Res<()> {
        self.drop_checks(&t.id)?;
        let (repo, copy) = (self.repo_of(t)?, Path::new(&t.folder));
        let now_there = Now::of(&repo, copy, &t.branch)?.covering(to.point)?;
        let git::Way { gone, back } = git::way(copy, &now_there.tree, to.point)?;
        let left = Rewind {
            id: Uuid::new_v4().to_string(),
            task: t.id.clone(),
            place: to.place.into(),
            point: now_there.tree.clone(),
            goes_to: to.point.into(),
            base: t.base.clone(),
            session: t.session.clone(),
            session_started: t.session_started,
            forks_at: t.forks_at.clone(),
            files: (gone.len() + back.len()) as u32,
            created_at: now(),
        };
        git::keep(&repo, [&t.id, &left.id], &left.point)?;
        self.db().begin_rewind(&left)?;
        if let Err(e) = now_there.go_to(to.point) {
            self.forget_rewind(&repo, &left)?;
            return Err(e);
        }
        let is_empty = to.aside.is_empty() && left.files == 0;
        let _step = self.lock_step();
        let noted = {
            let db = self.db();
            db.together(|| {
                to.aside.iter().try_for_each(|x| db.put_aside(&x.id, &left.id))?;
                db.end_rewind(&left.id, now())?;
                if let Some(r) = to.back {
                    let is_of_it = |x: &&Turn| x.aside == r.id;
                    let all = db.every_turn(&t.id)?;
                    let unsent = db.comments(&t.id)?;
                    for x in all.iter().filter(is_of_it) {
                        db.put_aside(&x.id, "")?;
                        // It is sent again, unless the person has said something else since.
                        let same = x.comments.iter().filter(|c| unsent.contains(c)).map(|c| &c.id);
                        db.forget_comments(&t.id, same)?;
                    }
                    db.forget_rewind(&r.id)?;
                } else if let Some(asked) = to.aside.first() {
                    // With their message back in the box, they are to be sent again.
                    db.keep_comments(&t.id, &asked.comments)?;
                }
                if is_empty {
                    db.forget_rewind(&left.id)?;
                }
                let now = Task {
                    session: to.session.clone(),
                    session_started: to.session_started,
                    forks_at: to.forks_at.clone(),
                    ..t.clone()
                };
                db.set_session(&t.id, &now)?;
                db.set_start(&t.id, 0)?;
                db.set_merged(&t.id, "")
            })
        };
        if let Err(e) = noted {
            // If not even this can be done, it is done when Lacrax opens again.
            let _ = self.put_back(t, &left);
            return Err(e);
        }
        // Only to keep it alive: with its row gone, nobody would ever ask for it.
        for id in to.back.iter().map(|r| &r.id).chain(is_empty.then_some(&left.id)) {
            let _ = git::forget(&repo, [&t.id, id]);
        }
        self.stand(t)?;
        self.tasks_changed();
        self.settled(&t.id);
        self.conversation_changed(&t.id);
        Ok(())
    }

    /// What its last turn left it waiting for. With none, it waits for the person to write.
    fn stand(&self, t: &Task) -> Res<()> {
        let last = self.db().last_turn(&t.id)?;
        let (status, decision) = match &last {
            None => (Status::Idle, None),
            Some(turn) => {
                let run = self.run(&turn.id);
                let (finish, initialized) = self.with_reader(t, &turn.id, |l| {
                    l.read(&run.events());
                    (l.finish.clone(), l.initialized)
                });
                let spent = finish.as_ref().and_then(ran_out);
                let (status, decision) = outcome(t, &run, finish.as_ref(), initialized, spent);
                (status, Some(decision))
            }
        };
        self.db().set_status(&t.id, status, decision.as_ref())?;
        // It has just been in front of the person: it is no news.
        self.db().see(&t.id)?;
        self.count_changes(t)
    }

    /// The session that its AI goes on from, and the last thing of these turns that it keeps in it.
    fn last_known(&self, t: &Task, turns: &[Turn]) -> Res<Option<(String, String)>> {
        let compactions = self.db().compactions(&t.id)?;
        // Summed up after one of them, it goes on from there and not from all that was said.
        for run in turns.iter().flat_map(|x| runs_of(x, &compactions)).rev() {
            let (session, kept, ended_well) = self.with_reader(t, run, |l| {
                l.read(&self.run(run).events());
                let ended_well = l.finish.as_ref().is_some_and(|f| !f.error);
                (l.session.clone(), l.kept.clone(), ended_well)
            });
            let session = if session.is_empty() { &t.session } else { &session };
            let (program, folder) = (self.program(t.ai)?, Path::new(&t.folder));
            let last = t.ai.last_kept(&program, folder, session, &kept, ended_well)?;
            if let Some(last) = last {
                return Ok(Some((session.clone(), last)));
            }
        }
        Ok(None)
    }

    /// What its AI does not keep of the conversation that the person sees: it is told again.
    pub(super) fn untold<'a>(&self, t: &Task, turns: &'a [Turn]) -> &'a [Turn] {
        if t.session_started && t.forks_at.is_empty() {
            return &[];
        }
        let compactions = self.db().compactions(&t.id).unwrap_or_default();
        let has_it = |run: &str| {
            self.with_reader(t, run, |l| {
                l.read(&self.run(run).events());
                !t.forks_at.is_empty() && l.kept.contains(&t.forks_at)
            })
        };
        let is_kept = |turn: &Turn| runs_of(turn, &compactions).any(has_it);
        let first = turns.iter().rposition(is_kept).map_or(0, |i| i + 1);
        &turns[first..]
    }

    fn forget_rewind(&self, repo: &Path, r: &Rewind) -> Res<()> {
        self.db().forget_rewind(&r.id)?;
        let _ = git::forget(repo, [&r.task, &r.id]);
        Ok(())
    }

    fn put_back(&self, t: &Task, r: &Rewind) -> Res<()> {
        let (repo, copy) = (self.repo_of(t)?, Path::new(&t.folder));
        if has_copy(t) {
            let now_there = Now::of(&repo, copy, &t.branch)?.covering(&r.point)?;
            let from = |tree: &str| -> Res<Vec<String>> {
                let way = git::way(copy, &now_there.tree, tree)?;
                Ok(way.gone.into_iter().chain(way.back).collect())
            };
            // Neither as before nor as they were going to be: somebody wrote them since then.
            let (before, after) = (from(&r.point)?, from(&r.goes_to)?);
            let files = before.iter().filter(|path| after.contains(path)).count() as u32;
            let own = (files > 0).then(|| self.keep_own(t, &repo, &now_there.tree, files));
            let own = own.transpose()?;
            now_there.go_to(&r.point)?;
            if let Some(own) = own {
                self.db().end_rewind(&own, now())?;
            }
        }
        self.forget_rewind(&repo, r)
    }

    /// What somebody wrote in the copy meanwhile is put aside too, with no message.
    fn keep_own(&self, t: &Task, repo: &Path, tree: &str, files: u32) -> Res<String> {
        let last = self.db().last_turn(&t.id)?;
        let own = Rewind {
            id: Uuid::new_v4().to_string(),
            task: t.id.clone(),
            place: last.map(|x| x.id).unwrap_or_default(),
            point: tree.into(),
            // Until the others are back, these are the ones that are there.
            goes_to: tree.into(),
            base: t.base.clone(),
            session: t.session.clone(),
            session_started: t.session_started,
            forks_at: t.forks_at.clone(),
            files,
            created_at: now(),
        };
        git::keep(repo, [&t.id, &own.id], tree)?;
        self.db().begin_rewind(&own)?;
        Ok(own.id)
    }

    /// Lacrax closed while the files moved: they are again as before, and nothing was put aside.
    pub(super) fn mend(&self) -> Res<()> {
        let _copies = self.lock_copies();
        let halfway = self.db().halfway()?;
        for r in halfway {
            if let Err(e) = self.mend_task(&r.task) {
                self.log.write(&format!("files of {}: {:?}, {}", r.task, e.reason, e.detail));
            }
        }
        Ok(())
    }

    /// Before anything else is done in its copy: later, what came next would go away with it.
    pub(super) fn mend_task(&self, id: &str) -> Res<()> {
        let mut halfway = self.db().halfway()?;
        halfway.retain(|r| r.task == id);
        // The newest first: each one was noted on top of what the one before had left.
        for r in halfway.iter().rev() {
            let t = self.db().task(id)?;
            self.put_back(&t, r)?;
        }
        Ok(())
    }
}
