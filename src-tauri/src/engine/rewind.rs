//! Going back to before a message, and taking up again what was put aside with it.

use super::{
    Engine, Said,
    compact::runs_of,
    watch::{outcome, ran_out},
};
use crate::{
    common::{Reason, Res, now},
    db::{Apart, Rewind, Status, Task, TaskCopy, Turn},
    git::{self, Before, Joined, Now},
};
use serde::Serialize;
use std::path::Path;
use uuid::Uuid;

/// What going back would do to the files of its agent, as they are now.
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
    /// The files that move, as they are about to be. The rest are of the person.
    files: Vec<Before>,
    /// What its agent had in a copy, and leaves with it.
    leaves: Option<Apart>,
    /// The task as it goes on: whose conversation it is again, and from where.
    then: Task,
}

/// Whoever answered last in it does it again. Its model is of it, and not of whoever came later.
fn in_hands_of(t: &Task, last: Option<&Turn>) -> Task {
    match last {
        Some(x) if x.ai != t.ai => Task {
            ai: x.ai,
            model: x.model.clone(),
            effort: x.effort.clone(),
            actual_model: String::new(),
            session: String::new(),
            ..t.clone()
        },
        _ => t.clone(),
    }
}

/// Where a message is in its conversation, if everything can be again as it was before it.
fn way_back(turns: &[Turn], turn: &str) -> Res<usize> {
    let at = turns.iter().position(|x| x.id == turn).ok_or(Reason::RequestGone)?;
    if turns[at].point.is_empty() { Err(Reason::PointMissing.into()) } else { Ok(at) }
}

/// The first message whose work is not in the folder yet, if some are only in a copy.
fn first_in(turns: &[Turn], c: Option<&TaskCopy>) -> usize {
    c.and_then(|c| turns.iter().position(|x| x.id == c.turn)).unwrap_or(turns.len())
}

/// The names in git of what a time that the person went back keeps, besides its own.
fn names_of(rewind: &str) -> [String; 3] {
    ["", "-copy", "-base"].map(|end| format!("{rewind}{end}"))
}

/// With the files of before, what others did since `head` would be undone with nobody knowing.
fn undoes_nothing(t: &Task, head: &str, came: Option<String>, files: &[Before]) -> Res<()> {
    let folder = Path::new(&t.folder);
    match came {
        Some(commit) if git::would_undo(folder, head, &commit, files)? => {
            Err(Reason::BranchMovedOn.into())
        }
        _ => Ok(()),
    }
}

impl Engine {
    /// A task with its conversation.
    fn read_whole(&self, id: &str) -> Res<(Task, Vec<Turn>, Vec<Rewind>)> {
        let db = self.db();
        Ok((db.task(id)?, db.turns(id)?, db.rewinds(id)?))
    }

    /// The files that its agent changed from one of its turns on, as they were before it.
    fn files_before(&self, t: &Task, turns: &[Turn]) -> Res<Vec<Before>> {
        let Some(first) = turns.first() else { return Ok(Vec::new()) };
        let files = self.own_since(t, turns)?;
        undoes_nothing(t, &first.base, self.brought_since(t, first), &files)?;
        Ok(files)
    }

    /// Where its agent has it, if it is in a copy, and from which message on.
    fn copy_in_use(&self, t: &Task, turns: &[Turn]) -> Res<(Option<TaskCopy>, usize)> {
        let c = if self.is_in_copy(t) { self.db().copy_of(&t.id)? } else { None };
        let first = first_in(turns, c.as_ref());
        Ok((c, first))
    }

    /// Before the files of the folder move for a task, which may be working out of it.
    fn is_alone_at_home(&self, t: &Task) -> Res<()> {
        let folder = self.own_folder(t).to_string_lossy().into_owned();
        self.is_alone(&Task { folder, ..t.clone() })
    }

    /// The same when they are about to move: whoever stays there for a server leaves first.
    fn clear_home(&self, t: &Task) -> Res<()> {
        let folder = self.own_folder(t).to_string_lossy().into_owned();
        let _step = self.lock_step();
        self.leave_all(|x| x.folder == folder)?;
        self.is_alone_at_home(t)
    }

    pub fn check_rewind(&self, id: &str, turn: &str) -> Res<RewindCheck> {
        let _folders = self.lock_folders();
        let (t, turns, _) = self.read_whole(id)?;
        let at = way_back(&turns, turn)?;
        if at < self.copy_in_use(&t, &turns)?.1 {
            self.is_alone_at_home(&t)?;
        }
        let folder = Path::new(&t.folder);
        let look = || -> Res<git::Way> {
            let files = self.files_before(&t, &turns[at..])?;
            let now = Now::of(folder)?;
            git::way(folder, &now.tree, &now.with(&files)?)
        };
        // Its agent may be halfway through writing one of them.
        let git::Way { gone, back } =
            look().or_else(|e| if t.status.is_open() { look() } else { Err(e) })?;
        let since = self.at_rest_since(&t, turns.last())?;
        let is_own = |path: &&String| {
            let touched = folder.join(path).metadata().and_then(|m| m.modified()).ok();
            since.zip(touched).is_some_and(|(since, touched)| touched > since)
        };
        let own = gone.iter().chain(&back).filter(is_own).cloned().collect();
        Ok(RewindCheck { gone, back, own })
    }

    /// Everything as it was before a message, which the person gets back to write it again.
    pub fn rewind(&self, id: &str, turn: &str) -> Res<Said> {
        let _folders = self.lock_folders();
        let (t, turns, _) = self.read_whole(id)?;
        self.db().project(&t.project)?;
        let at = way_back(&turns, turn)?;
        let (c, first) = self.copy_in_use(&t, &turns)?;
        // What is only in its copy moves nothing in the folder, whoever is at work there.
        if at < first {
            self.clear_home(&t)?;
        }
        let (t, leaves) = self.stop_at_home(t, c.as_ref())?;
        // Again: what its agent did until it stopped counts too.
        let (_, turns, _) = self.read_whole(id)?;
        let at = way_back(&turns, turn)?;
        let (before, aside) = turns.split_at(at);
        let first = first_in(&turns, c.as_ref());
        let files = self.files_before(&t, &turns[at..first.max(at)])?;
        let then = self.begin_after(&in_hands_of(&t, before.last()), before)?;
        self.turn_to(
            &t,
            &Turning {
                place: before.last().map_or("", |x| &x.id),
                aside,
                back: None,
                files,
                leaves,
                then,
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
        let _folders = self.lock_folders();
        let (t, turns, rewinds) = self.read_whole(id)?;
        self.db().project(&t.project)?;
        if t.status.is_open() {
            return Err(Reason::TaskBusy.into());
        }
        self.clear_home(&t)?;
        let r = rewinds.iter().find(|r| r.id == rewind).ok_or(Reason::RequestGone)?;
        if r.point.is_empty() {
            return Err(Reason::PointMissing.into());
        }
        // It may have been put aside itself: that one goes first.
        let at = match turns.iter().position(|x| x.id == r.place) {
            Some(i) => i + 1,
            None if r.place.is_empty() => 0,
            None => return Err(Reason::RequestGone.into()),
        };
        let (c, first) = self.copy_in_use(&t, &turns)?;
        let (t, leaves) = self.stop_at_home(t, c.as_ref())?;
        let folder = Path::new(&t.folder);
        // Those that it moved, as they were then. Of what was done since, how it was before that.
        let back = git::own_between(folder, &r.point, &r.goes_to, None)?;
        let since = self.own_since(&t, &turns[at..first.max(at)])?;
        let files = git::first_of(back.into_iter().chain(since));
        let came = git::brought(folder, &r.base, r.created_at / 1000);
        undoes_nothing(&t, &r.base, came, &files)?;
        let all = self.db().every_turn(id)?;
        let last = all.iter().rfind(|x| x.aside == r.id).or(turns[..at].last());
        let then = Task {
            session: r.session.clone(),
            session_started: r.session_started,
            forks_at: r.forks_at.clone(),
            ..in_hands_of(&t, last)
        };
        self.turn_to(
            &t,
            &Turning { place: &r.place, aside: &turns[at..], back: Some(r), files, leaves, then },
        )
    }

    /// With nobody at work in it, and in the folder of the person. What it had apart comes too.
    fn stop_at_home(&self, t: Task, c: Option<&TaskCopy>) -> Res<(Task, Option<Apart>)> {
        match c {
            Some(c) => {
                let leaves = self.leave_copy(&t, c)?;
                Ok((self.back_home(&t)?, Some(leaves)))
            }
            None => {
                {
                    // Not `stop`: with the folders taken, it could never take them again.
                    let _step = self.lock_step();
                    self.stop_now(&t.id)?;
                }
                Ok((self.in_its_folder(t)?, None))
            }
        }
    }

    /// The files first, and then the conversation: closing Lacrax in between leaves all as it was.
    fn turn_to(&self, t: &Task, to: &Turning) -> Res<()> {
        self.drop_checks(&t.id)?;
        let folder = Path::new(&t.folder);
        let now_there = Now::of(folder)?;
        let bare = now_there.with(&to.files)?;
        // What was only in a copy comes on top of what there is now, or stays where it is.
        let apart = to.back.and_then(|r| r.apart.as_ref());
        let then = match apart.map(|a| git::join(folder, &a.base, &bare, &a.tree)).transpose()? {
            Some(Joined::Clash { .. }) => return Err(Reason::BranchMovedOn.into()),
            Some(Joined::Whole(then)) => then,
            None => bare.clone(),
        };
        apart.map_or(Ok(()), |a| self.check_loose(a, folder))?;
        let came = git::own_between(folder, &bare, &then, None)?;
        let now_there = now_there.covering(&then)?;
        let git::Way { gone, back } = git::way(folder, &now_there.tree, &then)?;
        let of_the_copy = match &to.leaves {
            Some(a) => git::own_between(folder, &a.base, &a.tree, None)?.len(),
            None => 0,
        };
        let left = Rewind {
            id: Uuid::new_v4().to_string(),
            task: t.id.clone(),
            place: to.place.into(),
            point: now_there.tree.clone(),
            goes_to: then.clone(),
            base: git::head(folder).unwrap_or_default(),
            session: t.session.clone(),
            session_started: t.session_started,
            forks_at: t.forks_at.clone(),
            files: (gone.len() + back.len() + of_the_copy) as u32,
            created_at: now(),
            apart: to.leaves.clone(),
        };
        let [point, copy, base] = names_of(&left.id);
        git::keep(folder, [&t.id, &point], &left.point)?;
        if let Some(a) = &left.apart {
            git::keep(folder, [&t.id, &copy], &a.tree)?;
            git::keep(folder, [&t.id, &base], &a.base)?;
        }
        self.db().begin_rewind(&left)?;
        if let Err(e) = now_there.go_to(&then) {
            self.forget_rewind(folder, &left)?;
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
                    // In the folder at last, as if it had just ended there.
                    let of_the_copy = |x: &&Turn| is_of_it(x) && !x.copy.is_empty();
                    if let (Some(a), Some(last)) = (apart, all.iter().rfind(of_the_copy)) {
                        // How each file was in the copy is nothing of the folder.
                        let begun = all.iter().skip_while(|x| x.id != a.turn);
                        begun.filter(of_the_copy).try_for_each(|x| db.set_own(&x.id, &[]))?;
                        db.set_point(&a.turn, &bare, &left.base)?;
                        db.set_own(&last.id, &came)?;
                    }
                } else if let Some(asked) = to.aside.first() {
                    // With their message back in the box, they are to be sent again.
                    db.keep_comments(&t.id, &asked.comments)?;
                }
                if is_empty {
                    db.forget_rewind(&left.id)?;
                }
                db.set_session(&to.then)?;
                if to.leaves.is_some() {
                    db.set_folder(&t.id, &t.folder)?;
                    db.forget_copy(&t.id)?;
                }
                db.set_start(&t.id, 0)
            })
        };
        if let Err(e) = noted {
            // If not even this can be done, it is done when Lacrax opens again.
            let _ = self.put_back(t, &left);
            return Err(e);
        }
        // Only to keep it alive: with its row gone, nobody would ever ask for it.
        for id in to.back.iter().map(|r| &r.id).chain(is_empty.then_some(&left.id)) {
            names_of(id).iter().for_each(|name| drop(git::forget(folder, [&t.id, name])));
        }
        if let Some(a) = apart {
            // It is all in the conversation again: if one cannot be written, it is told.
            self.guard("bringing what git does not keep", || self.bring_loose(a, folder));
            let _ = git::keep(folder, [&t.id, &a.turn], &bare);
        }
        self.stand(&to.then)?;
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
    pub(super) fn last_known(&self, t: &Task, turns: &[Turn]) -> Res<Option<(String, String)>> {
        // What it kept went with its account: whoever goes on is told all of it.
        if self.profile(t.ai).is_err_and(|e| e.reason == Reason::AccountGone) {
            return Ok(None);
        }
        let compactions = self.db().compactions(&t.id)?;
        // Summed up after one of them, it goes on from there and not from all that was said.
        let all = turns.iter().flat_map(|x| runs_of(x, &compactions));
        for (run, _) in all.rev().filter(|(_, ai)| *ai == t.ai) {
            let (session, kept, ended_well) = self.with_reader(t, run, |l| {
                l.read(&self.run(run).events());
                let ended_well = l.finish.as_ref().is_some_and(|f| !f.error);
                (l.session.clone(), l.kept.clone(), ended_well)
            });
            let session = if session.is_empty() { &t.session } else { &session };
            let (program, folder) = (self.profile(t.ai)?, Path::new(&t.folder));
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
        let is_kept = |turn: &Turn| runs_of(turn, &compactions).any(|(run, _)| has_it(run));
        let first = turns.iter().rposition(is_kept).map_or(0, |i| i + 1);
        &turns[first..]
    }

    fn forget_rewind(&self, folder: &Path, r: &Rewind) -> Res<()> {
        self.db().forget_rewind(&r.id)?;
        names_of(&r.id).iter().for_each(|name| drop(git::forget(folder, [&r.task, name])));
        Ok(())
    }

    fn put_back(&self, t: &Task, r: &Rewind) -> Res<()> {
        let folder = &self.own_folder(t);
        if git::is_worktree(folder) {
            let files = git::own_between(folder, &r.point, &r.goes_to, None)?;
            let now_there = Now::of(folder)?;
            let then = now_there.with(&files)?;
            let now_there = now_there.covering(&then)?;
            let from = |tree: &str| -> Res<Vec<String>> {
                let way = git::way(folder, &now_there.tree, tree)?;
                Ok(way.gone.into_iter().chain(way.back).collect())
            };
            // Neither as before nor as they were going to be: somebody wrote them since then.
            let (before, after) = (from(&then)?, from(&r.goes_to)?);
            let written = before.iter().filter(|path| after.contains(path)).count() as u32;
            let own = (written > 0).then(|| self.keep_own(t, &now_there.tree, &then, written));
            let own = own.transpose()?;
            now_there.go_to(&then)?;
            if let Some(own) = own {
                self.db().end_rewind(&own, now())?;
            }
        }
        self.forget_rewind(folder, r)
    }

    /// What somebody wrote in those files meanwhile is put aside too, with no message.
    fn keep_own(&self, t: &Task, tree: &str, then: &str, files: u32) -> Res<String> {
        let folder = &self.own_folder(t);
        let last = self.db().last_turn(&t.id)?;
        let own = Rewind {
            id: Uuid::new_v4().to_string(),
            task: t.id.clone(),
            place: last.map(|x| x.id).unwrap_or_default(),
            point: tree.into(),
            goes_to: then.into(),
            base: git::head(folder).unwrap_or_default(),
            session: t.session.clone(),
            session_started: t.session_started,
            forks_at: t.forks_at.clone(),
            files,
            created_at: now(),
            apart: None,
        };
        git::keep(folder, [&t.id, &own.id], tree)?;
        self.db().begin_rewind(&own)?;
        Ok(own.id)
    }

    /// Lacrax closed while the files moved: they are again as before, and nothing was put aside.
    pub(super) fn mend(&self) -> Res<()> {
        let _folders = self.lock_folders();
        let halfway = self.db().halfway()?;
        for r in halfway {
            if let Err(e) = self.mend_task(&r.task) {
                self.log.write(&format!("files of {}: {:?}, {}", r.task, e.reason, e.detail));
            }
        }
        Ok(())
    }

    /// Before anything else is done in its folder: later, what came next would go away with it.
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
