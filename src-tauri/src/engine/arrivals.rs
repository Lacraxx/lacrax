//! What an agent did in a copy comes to the folder of the person when it ends, whoever is there.

use super::{Engine, STOPPED, Said, watch::Progress};
use crate::{
    ai,
    common::{Reason, Res, lock},
    db::{Apart, Arrival, Decision, Status, Task, TaskCopy, Turn},
    git::{self, Joined, Loose, Now},
};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// How many times its AI puts together what two changed. After that, it is up to the person.
const TRIES: usize = 2;

/// With a file open, or somebody writing in it, it is tried again for this long.
const PATIENCE: Duration = Duration::from_secs(10);
const PAUSE: Duration = Duration::from_secs(1);

/// What of the work of a turn is not in the folder yet.
enum Left {
    Nothing,
    /// These files, where somebody else changed the same.
    Clash(Vec<String>),
}

impl Engine {
    /// One round, apart from the others: looking at every file of two folders takes its time.
    pub fn bring_copies(&self) {
        if self.is_leaving() {
            return;
        }
        self.guard("looking at the copies", || {
            let open = self.db().open_tasks()?;
            for t in open.iter().filter(|t| self.is_in_copy(t)) {
                self.guard(&format!("the work of {}", t.id), || {
                    // Without the lock: most of the time it is still at work.
                    let turn = self.last_turn(&t.id)?;
                    if self.is_over_in_copy(t, &turn) { self.end_in_copy(&t.id) } else { Ok(()) }
                });
            }
            Ok(())
        });
    }

    /// Its agent is gone, and nobody has told the person yet.
    fn is_over_in_copy(&self, t: &Task, turn: &Turn) -> bool {
        let is_at_work = t.status.is_open() && t.status != Status::Queued;
        is_at_work && self.is_in_copy(t) && !ai::is_alive(turn.pid, turn.started_at)
    }

    /// If its agent is gone, what it did goes to the folder, and with that its turn ends.
    pub(super) fn end_in_copy(&self, id: &str) -> Res<()> {
        let _folders = self.lock_folders();
        // While one begins, its agent is not written down yet, and it seems to be gone.
        let step = self.lock_step();
        let t = self.db().task(id)?;
        let turn = self.last_turn(id)?;
        let is_over = self.is_over_in_copy(&t, &turn);
        drop(step);
        if !is_over || self.is_too_soon(&turn.id) {
            return Ok(());
        }
        let brought = self.bring_back(&t, &turn);
        let _step = self.lock_step();
        // Again: its files took a while, and somebody may have ended it.
        let t = self.db().task(id)?;
        let now = self.last_turn(id)?;
        if now.id != turn.id || !t.status.is_open() {
            return Ok(());
        }
        match brought {
            // From here on it is one more in the folder, whose agent is gone.
            Ok(Left::Nothing) => self.check(&t),
            Ok(Left::Clash(files)) => {
                let progress = self.progress(&t, &now.id)?;
                self.conclude_apart(&t, &now, &files, &progress)
            }
            Err(_) if self.is_worth_another_try(&now.id) => Ok(()),
            Err(e) => self.finish_turn(&t, &now, Status::Stopped, Decision::Problem(e)),
        }
    }

    fn is_too_soon(&self, turn: &str) -> bool {
        lock(&self.copying).tried.get(turn).is_some_and(|(_, last)| last.elapsed() < PAUSE)
    }

    fn is_worth_another_try(&self, turn: &str) -> bool {
        let (mut copying, now) = (lock(&self.copying), Instant::now());
        let (first, last) = copying.tried.entry(turn.into()).or_insert((now, now));
        *last = now;
        first.elapsed() < PATIENCE && !self.is_leaving()
    }

    /// All of it or nothing. With the folders taken; `step`, only while its files move.
    fn bring_back(&self, t: &Task, turn: &Turn) -> Res<Left> {
        let c = self.db().copy_of(&t.id)?.ok_or(Reason::TaskNotPrepared)?;
        let (folder, copy) = (self.own_folder(t), Path::new(&t.folder));
        let halfway = self.db().halfway_arrivals()?;
        // One of another folder, which may not even be there, keeps nobody waiting.
        for a in halfway.iter().filter(|a| Path::new(&a.folder) == folder) {
            self.undo_arrival(a)?;
        }
        let mine = Now::of(copy)?.tree.clone();
        let left = git::marked(copy, &c.base, &mine)?;
        if !left.is_empty() {
            return Ok(Left::Clash(left));
        }
        let left = self.not_together(t, turn, &c, &folder)?;
        if !left.is_empty() {
            return Ok(Left::Clash(left));
        }
        let (loose, met) = self.loose_of(t, &c, &folder, &mine)?;
        let mut now = Now::of(&folder)?;
        let joined = loop {
            match git::join(&folder, &c.base, &now.tree, &mine)? {
                Joined::Whole(after) => {
                    let before = now.tree.clone();
                    // A file that git does not look at counts too, if this would write over it.
                    now = now.covering(&after)?;
                    if now.tree == before {
                        break Joined::Whole(after);
                    }
                }
                clash @ Joined::Clash { .. } => break clash,
            }
        };
        let (after, mut files) = match joined {
            Joined::Whole(after) => (after, Vec::new()),
            Joined::Clash { tree, files } => (tree, files),
        };
        files.extend(met.iter().map(|x| x.path.clone()));
        if !files.is_empty() {
            self.put_marks(&c, copy, [&mine, &now.tree, &after], &files, met)?;
            return Ok(Left::Clash(files));
        }
        if let Some(path) = git::same_but_for_capitals(&folder, &now.tree, &after)? {
            return Err(Reason::ClashLeft.with(path));
        }
        self.bring_left_out(&c, turn, copy, &folder)?;
        self.arrive(&c, turn, now, [&mine, &after], &folder, &loose)?;
        Ok(Left::Nothing)
    }

    /// Both are in the copy from now on, which comes from how the folder is right now.
    fn put_marks(
        &self,
        c: &TaskCopy,
        copy: &Path,
        [mine, now, both]: [&str; 3],
        files: &[String],
        met: Vec<Loose>,
    ) -> Res<()> {
        for (name, tree) in [("copy", now), ("own", mine), ("own-base", c.base.as_str())] {
            git::keep(copy, [&c.task, name], tree)?;
        }
        let clash = TaskCopy {
            own: mine.into(),
            own_base: c.base.clone(),
            clash: files.to_vec(),
            ..c.clone()
        };
        // Before the files, with where it came from: closing in between, the marks are explained.
        self.db().keep_copy(&clash)?;
        Now::of(copy)?.bring(both)?;
        let is_known = |x: &&Loose| met.iter().all(|m| m.path != x.path);
        let mut loose: Vec<_> = c.loose.iter().filter(is_known).cloned().collect();
        loose.extend(met.iter().cloned());
        self.db().keep_copy(&TaskCopy { base: now.into(), loose, ..clash })
    }

    /// The files move, and with them what is known of everybody who works in that folder.
    fn arrive(
        &self,
        c: &TaskCopy,
        turn: &Turn,
        now: Now,
        [mine, after]: [&str; 2],
        folder: &Path,
        loose: &[String],
    ) -> Res<()> {
        let (before, path) = (now.tree.clone(), folder.to_string_lossy());
        let own = git::own_between(folder, &before, after, None)?;
        let head = git::head(folder).unwrap_or_default();
        git::keep(folder, [&c.task, &c.turn], &before)?;
        git::keep(folder, [&c.task, "arrival"], after)?;
        // Until all is written down: whoever ends meanwhile would take these files for its own.
        let _step = self.lock_step();
        let others = self.points_with(&path, &before, after)?;
        self.drop_checks_in(&path)?;
        // First, since it can be done twice: one that is there already is not brought again.
        git::put_loose(&self.copy_folder(&c.task), folder, loose)?;
        let arrival = Arrival {
            turn: turn.id.clone(),
            task: c.task.clone(),
            folder: path.to_string(),
            before: before.clone(),
            after: after.into(),
            copy: mine.into(),
        };
        self.db().begin_arrival(&arrival)?;
        if let Err(e) = now.bring(after) {
            self.db().forget_arrival(&turn.id)?;
            return Err(e);
        }
        let turns = self.db().turns(&c.task)?;
        let noted = {
            let db = self.db();
            db.together(|| {
                others.iter().try_for_each(|(id, point)| db.move_point(id, point))?;
                for x in turns.iter().skip_while(|x| x.id != c.turn) {
                    // Of all that it did there, only its beginning is a moment of the folder.
                    let is_first = x.id == c.turn;
                    let (point, base) = if is_first { (&*before, &*head) } else { ("", "") };
                    db.set_point(&x.id, point, base)?;
                    db.set_own(&x.id, if x.id == turn.id { &own } else { &[] })?;
                }
                db.set_folder(&c.task, &path)?;
                db.forget_copy(&c.task)?;
                db.end_arrival(&turn.id)
            })
        };
        if let Err(e) = noted {
            // If not even this can be done, it is done when Lacrax opens again.
            let _ = self.undo_arrival(&arrival);
            return Err(e);
        }
        for name in ["arrival", "copy", "own", "own-base"] {
            let _ = git::forget(folder, [&c.task, name]);
        }
        Ok(())
    }

    /// The turns at work in a folder, each with how it was before it, and what came since then.
    fn points_with(&self, folder: &str, before: &str, after: &str) -> Res<Vec<(String, String)>> {
        let open = self.db().open_tasks()?;
        let mut points = Vec::new();
        for t in open.iter().filter(|t| t.folder == folder) {
            let turn = self.last_turn(&t.id)?;
            if t.status == Status::Queued {
                // It is looked at when it begins: by then its folder is another way.
                points.push((turn.id, String::new()));
            } else if !turn.point.is_empty() {
                let at = Path::new(folder);
                let point = git::with_what_came(at, &turn.point, before, after)?;
                git::keep(at, [&t.id, &turn.id], &point)?;
                points.push((turn.id, point));
            }
        }
        Ok(points)
    }

    /// Lacrax closed while its files moved: they are again as before, and it is done again.
    pub(super) fn undo_arrival(&self, a: &Arrival) -> Res<()> {
        git::take_back(Path::new(&a.folder), &a.before, &a.after)?;
        self.db().forget_arrival(&a.turn)
    }

    /// Its work is still in its copy, with the one of others: its AI goes on, or the person says.
    fn conclude_apart(
        &self,
        t: &Task,
        turn: &Turn,
        files: &[String],
        progress: &Progress,
    ) -> Res<()> {
        let (status, decision) = self.how_it_ended(t, turn, progress)?;
        let was_stopped = self.was_stopped(turn);
        let is_done = status == Status::Idle && !was_stopped && !self.is_leaving();
        if is_done && self.go_on(t, turn)? {
            return Ok(());
        }
        let turns = self.db().turns(&t.id)?;
        let tried = turns.iter().rev().take_while(|x| !x.clash.is_empty()).count();
        if is_done && tried < TRIES {
            let next = self.prepare_turn(t, &Said::default())?;
            return self.begin_next(t, turn, &Turn { clash: files.to_vec(), ..next }, None);
        }
        // What it waits for says enough of any other ending: the next message has both to do.
        let left = Decision::Problem(Reason::ClashLeft.with(files.join(", ")));
        let is_left = was_stopped || status == Status::Idle;
        let (status, decision) = if is_left { (Status::Stopped, left) } else { (status, decision) };
        self.finish_turn(t, turn, status, decision)
    }

    pub(super) fn was_stopped(&self, turn: &Turn) -> bool {
        fs::read_to_string(self.run(&turn.id).done()).is_ok_and(|said| said == STOPPED)
    }

    /// Before anything else that its AI is asked for: what two changed, and where each one is.
    pub(super) fn told_of_clash(&self, t: &Task) -> Res<Option<String>> {
        let c = self.db().copy_of(&t.id)?.filter(|c| !c.clash.is_empty());
        let Some(c) = c else { return Ok(None) };
        let files: String = c.clash.iter().map(|path| format!("\n- {path}")).collect();
        let (own, folder, before) = (&c.own, &c.base, &c.own_base);
        // Of these git has nothing to show: there it can read them, but not with a command.
        let is_loose = |path: &&String| c.loose.iter().any(|x| x.path == **path);
        let loose: Vec<_> = c.clash.iter().filter(is_loose).map(String::as_str).collect();
        let there = self.own_folder(t).to_string_lossy().replace('\\', "/");
        let of_the_loose = match loose[..] {
            [] => String::new(),
            _ => format!(
                " Git ignores {}: open the one of the folder with your tool to read files, in {there}, and add to yours \
what is new in it.",
                loose.join(", ")
            ),
        };
        Ok(Some(format!(
            "[While you worked in your copy, somebody else changed the same in the folder of the person. Your copy has now what \
both did, and in these files the two meet:{files}\n\
Git left marks in them: after <<<<<<< is what the folder has, and after ======= what you had. Put both together, so that each \
change goes on doing what it was for, and leave no marks. If a file has none, one of the two took it away, or git cannot \
mix it: see how each one had it, and leave it as it should be. `git show {folder}:<path>` is the file in the folder, \
`git show {own}:<path>` is yours, and `git show {before}:<path>` is how it was before the two: look there, and not in the \
folder itself.{of_the_loose} Change nothing else.]"
        )))
    }

    /// The person leaves what it had in its copy, for now: nothing of it was in the folder.
    pub(super) fn leave_copy(&self, t: &Task, c: &TaskCopy) -> Res<Apart> {
        {
            let _step = self.lock_step();
            self.stop_now(&t.id)?;
        }
        let copy = Path::new(&t.folder);
        let tree = Now::of(copy)?.tree.clone();
        let loose = self.keep_loose(t, c, &tree)?;
        // With marks it would be of nobody: what counts is how it was before them.
        let (tree, base) = if git::marked(copy, &c.base, &tree)?.is_empty() {
            (tree, c.base.clone())
        } else {
            (c.own.clone(), c.own_base.clone())
        };
        Ok(Apart { tree, base, turn: c.turn.clone(), loose })
    }

    /// The folder of a project, with nothing left halfway in it for this task.
    pub(super) fn back_home(&self, t: &Task) -> Res<Task> {
        let project = self.db().project(&t.project)?;
        self.get_ready(&project)?;
        self.mend_task(&t.id)?;
        Ok(Task { folder: project.path, ..t.clone() })
    }

    /// Where the agent of a turn worked, to read what it says of its files.
    pub(super) fn place_of(&self, t: &Task, turn: &str) -> String {
        let copy = self.db().copy_of_turn(turn).ok().flatten();
        copy.map_or_else(|| self.own_folder(t), PathBuf::from).to_string_lossy().into_owned()
    }
}
