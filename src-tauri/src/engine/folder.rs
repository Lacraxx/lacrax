//! The folder of the person, where a task works: what in it is of its agent, and what never goes.

use super::Engine;
use crate::{
    ai::{self, Message, MessageKind, Run, Verb},
    common::{Reason, Res, is_inside, lock, relative_path},
    db::{Project, Status, Task, Turn},
    git::{self, Before, Now, Own, Work},
};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::MutexGuard,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

/// How long after its last word a file can still be of the agent.
const LAST_TOUCHES: Duration = Duration::from_secs(2);

/// What an agent said that it did to the files.
#[derive(Debug, Default, PartialEq)]
struct Told {
    /// Those that it edited, as git names them but in lower case.
    files: HashSet<String>,
    /// It ran something, or used a tool: any other file may be its own too.
    did_more: bool,
}

fn told_by(messages: &[Message], moved_to: &[String], folder: &str) -> Told {
    let mut told = Told::default();
    told.files.extend(moved_to.iter().map(|path| path.replace('\\', "/").to_lowercase()));
    for m in messages.iter().filter(|m| m.kind == MessageKind::Action && m.denied.is_none()) {
        match m.verb {
            Some(Verb::Read | Verb::Search | Verb::Open | Verb::Propose) => {}
            Some(Verb::Edit | Verb::Write | Verb::Delete) => {
                let real = |p: &Path| p.canonicalize().map(|p| p.to_string_lossy().into_owned());
                // By another name of the same folder, git calls it in its own way.
                let path = match (Path::new(&m.text).is_absolute(), real(Path::new(&m.text))) {
                    (false, _) => m.text.clone(),
                    (true, Ok(path)) => {
                        relative_path(&real(Path::new(folder)).unwrap_or_default(), &path)
                    }
                    (true, Err(_)) => {
                        told.did_more = true;
                        continue;
                    }
                };
                told.files.insert(path.replace('\\', "/").to_lowercase());
            }
            _ => told.did_more = true,
        }
    }
    told
}

/// When its agent opened, in seconds: what others had done before then is not its own.
fn began(run: &Run, turn: &Turn) -> i64 {
    let made = run.events().metadata().and_then(|m| m.created()).ok();
    let made = made.and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|t| t.as_secs() as i64);
    made.unwrap_or(turn.asked_at / 1000)
}

impl Engine {
    /// Taken before `step`, never after: going on, going back and checking never meet in a folder.
    pub(super) fn lock_folders(&self) -> MutexGuard<'_, ()> {
        lock(&self.folders)
    }

    /// The task with its folder there. What worked in a copy that is gone goes on in its project.
    pub(super) fn in_its_folder(&self, t: Task) -> Res<Task> {
        if t.is_chat() {
            fs::create_dir_all(&t.folder).map_err(|e| Reason::TaskNotPrepared.with(e))?;
            return Ok(t);
        }
        let project = self.db().project(&t.project)?;
        if self.is_in_copy(&t) {
            // Not asked to git, which is the one of the project: that may be what is not there.
            if !Path::new(&project.path).is_dir() {
                return Err(Reason::FolderGone.with(&project.path));
            }
            if Path::new(&t.folder).is_dir() {
                self.mend_task(&t.id)?;
                return Ok(t);
            }
            // Somebody took it away, and with it what was not in the folder.
            self.db().forget_copy(&t.id)?;
        }
        if t.folder != project.path && git::is_worktree(Path::new(&t.folder)) {
            self.mend_task(&t.id)?;
            return Ok(t);
        }
        self.get_ready(&project)?;
        self.mend_task(&t.id)?;
        if t.folder != project.path {
            self.db().set_folder(&t.id, &project.path)?;
        }
        Ok(Task { folder: project.path, ..t })
    }

    /// Some git knows how the folder of a project is: its own, or one that Lacrax has apart.
    pub(super) fn get_ready(&self, project: &Project) -> Res<()> {
        let (folder, at) = (Path::new(&project.path), self.git_of(&project.id));
        // The two do not call a file the same: a turn ends in the git where it began.
        let is_there = |t: &Task| t.project == project.id && t.status != Status::Queued;
        if at.exists() && self.db().open_tasks()?.iter().any(is_there) {
            return Ok(());
        }
        let ready = git::get_ready(folder, &at).and_then(|is_left| {
            let gone = self.gone().map_err(|e| Reason::HomeUnavailable.with(e))?;
            if is_left { self.throw(&at, &gone) } else { Ok(()) }
        });
        match ready {
            Err(e) if e.reason == Reason::FolderGone => Err(e),
            // Its agent works all the same, and nobody can go back.
            Err(e) => {
                self.log.write(&format!("git of {}: {:?}, {}", project.id, e.reason, e.detail));
                Ok(())
            }
            Ok(()) => Ok(()),
        }
    }

    fn git_of(&self, project: &str) -> PathBuf {
        self.home.join("git").join(project)
    }

    /// The folders with a git apart, before anybody looks at them.
    pub(super) fn know_gits(&self) -> Res<()> {
        let projects = self.db().projects()?;
        for p in &projects {
            git::remember(Path::new(&p.path), &self.git_of(&p.id));
        }
        Ok(())
    }

    /// The first look at a folder with no git reads all of it: done before anybody waits for it.
    pub fn look_ahead(&self, project: &str) {
        let project = self.db().project(project);
        if let Ok(p) = project.as_ref()
            && self.git_of(&p.id).exists()
        {
            let _ = Now::of(Path::new(&p.path));
        }
    }

    /// The other task that is at work in the same folder, if there is one.
    pub(super) fn other_in(&self, t: &Task) -> Res<Option<Task>> {
        let open = self.db().open_tasks()?;
        let is_there =
            |x: &Task| x.id != t.id && x.folder == t.folder && x.status != Status::Queued;
        Ok(open.into_iter().find(is_there))
    }

    /// Before its files move: another agent would find them changed under its feet.
    pub(super) fn is_alone(&self, t: &Task) -> Res<()> {
        match self.other_in(t)? {
            Some(other) => Err(Reason::FolderBusy.with(other.title)),
            None => Ok(()),
        }
    }

    /// The turn that is about to begin, with how everything was right before it.
    pub(super) fn at_point(&self, t: &Task, turn: Turn) -> Turn {
        // In a copy there is none: nothing of it is in the folder yet.
        if t.is_chat() || self.is_in_copy(t) {
            return turn;
        }
        let folder = Path::new(&t.folder);
        let point = Now::of(folder).map(|now| now.tree.clone());
        let point =
            point.and_then(|tree| git::keep(folder, [&t.id, &turn.id], &tree).map(|()| tree));
        // Without it the task goes on, and nobody can go back.
        let point = point.unwrap_or_else(|e| {
            self.log.write(&format!("point of {}: {:?}, {}", t.id, e.reason, e.detail));
            String::new()
        });
        Turn { point, base: git::head(folder).unwrap_or_default(), ..turn }
    }

    /// The commit of others that came to its folder since a turn began.
    pub(super) fn brought_since(&self, t: &Task, turn: &Turn) -> Option<String> {
        if turn.base.is_empty() {
            return None;
        }
        git::brought(Path::new(&t.folder), &turn.base, began(&self.run(&turn.id), turn))
    }

    /// The files that the agent of a turn changed, up to now.
    pub(super) fn own_in(&self, t: &Task, turn: &Turn) -> Res<Vec<Before>> {
        if self.is_in_copy(t) {
            // Nobody else works there: it is all its own, from its first turn in it.
            let Some(c) = self.db().copy_of(&t.id)? else { return Ok(Vec::new()) };
            let copy = Path::new(&t.folder);
            return git::own_between(copy, &c.base, &Now::of(copy)?.tree, None);
        }
        if !turn.copy.is_empty() {
            // Known since it got to the folder.
            return Ok(turn.own.clone());
        }
        if turn.point.is_empty() {
            return Ok(Vec::new());
        }
        let (folder, run) = (Path::new(&t.folder), self.run(&turn.id));
        let came = self.brought_since(t, turn);
        let came = came.as_deref().map(|commit| (turn.base.as_str(), commit));
        let mut own = git::own_between(folder, &turn.point, &Now::of(folder)?.tree, came)?;
        let told = self.with_reader(t, &turn.id, |l| {
            l.read(&run.events());
            told_by(&l.messages, &l.moved_to, &t.folder)
        });
        let last_word = run.events().metadata().and_then(|m| m.modified()).ok();
        let has_ended = turn.rests > 0 || !ai::is_alive(turn.pid, turn.started_at);
        let is_later = |path: &str| {
            let touched = folder.join(path).metadata().and_then(|m| m.modified()).ok();
            let limit = last_word.filter(|_| has_ended).map(|end| end + LAST_TOUCHES);
            limit.zip(touched).is_some_and(|(limit, touched)| touched > limit)
        };
        // The person goes on with theirs in the same folder, also with Lacrax closed.
        own.retain(|b| {
            let is_rest = if turn.woke {
                // Since it ended the first time, only what it says that it did.
                turn.own.iter().any(|known| known.path == b.path)
            } else {
                told.did_more && !is_later(&b.path)
            };
            told.files.contains(&b.path.to_lowercase()) || is_rest
        });
        Ok(own)
    }

    /// The same of several turns, one after another: how each file was before all of them.
    pub(super) fn own_since(&self, t: &Task, turns: &[Turn]) -> Res<Vec<Before>> {
        let mut all = Vec::new();
        for turn in turns {
            all.extend(if turn.closed { turn.own.clone() } else { self.own_in(t, turn)? });
        }
        Ok(git::first_of(all))
    }

    fn own_of(&self, t: &Task) -> Res<Own> {
        let turns = self.db().turns(&t.id)?;
        let begun: Vec<_> = turns.into_iter().filter(|x| x.closed || x.pid != 0).collect();
        Own::of(Path::new(&t.folder), &self.own_since(t, &begun)?)
    }

    /// Reads the work of a task: its folder, and what of it is its own.
    pub fn work<T>(&self, id: &str, read: impl FnOnce(&Work, &Own) -> Res<T>) -> Res<T> {
        let t = self.db().task(id)?;
        read(&Work(Path::new(&t.folder)), &self.own_of(&t)?)
    }

    pub(super) fn count_changes(&self, t: &Task) -> Res<()> {
        if t.is_chat() {
            return Ok(());
        }
        // Only what the window says of it depends on this.
        self.counted(t).or_else(|e| {
            self.log.write(&format!("changes of {}: {:?}, {}", t.id, e.reason, e.detail));
            Ok(())
        })
    }

    fn counted(&self, t: &Task) -> Res<()> {
        let own = self.own_of(t)?;
        if own.base != t.base {
            // Its files as they were, for git to have them whatever comes after.
            git::keep(Path::new(&t.folder), [&t.id, "base"], &own.base)?;
            self.db().set_base(&t.id, &own.base)?;
        }
        let c = Work(Path::new(&t.folder)).changes(&own)?;
        let (added, removed) = (c.iter().map(|x| x.added).sum(), c.iter().map(|x| x.removed).sum());
        self.db().set_counts(&t.id, c.len() as u32, added, removed)
    }

    /// What was half done when Lacrax closed.
    pub fn settle(&self) {
        self.guard("putting files back", || self.mend());
        self.guard("deleting what is left", || {
            let gone = self.gone().map_err(|e| Reason::HomeUnavailable.with(e))?;
            self.empty(&gone);
            Ok(())
        });
        self.guard("tidying up", || {
            let projects = self.db().projects()?;
            for p in projects {
                // One whose folder is not there today waits: nothing is wrong with Lacrax.
                let _ = git::tidy(Path::new(&p.path));
            }
            Ok(())
        });
    }

    /// Where what is not needed any more waits to be deleted.
    pub(super) fn gone(&self) -> std::io::Result<PathBuf> {
        let gone = self.home.join("gone");
        fs::create_dir_all(&gone).map(|()| gone)
    }

    /// With no lock taken: a large one takes a while.
    pub(super) fn empty(&self, gone: &Path) {
        for old in fs::read_dir(gone).into_iter().flatten().flatten() {
            let _ = fs::remove_dir_all(old.path());
        }
    }

    /// Out of its place at once, whatever it takes to delete it. Never something of the person.
    pub(super) fn throw(&self, folder: &Path, gone: &Path) -> Res<()> {
        if !folder.exists() {
            return Ok(());
        }
        if !is_inside(&self.home, folder) {
            return Err(Reason::TaskNotDeleted.with(folder.display()));
        }
        fs::rename(folder, gone.join(Uuid::new_v4().to_string()))
            .map_err(|e| Reason::TaskNotDeleted.with(e))
    }

    /// When Lacrax or an agent last wrote in the folder. Nothing: there is an agent at work in it.
    pub(super) fn at_rest_since(&self, t: &Task, last: Option<&Turn>) -> Res<Option<SystemTime>> {
        if t.status.is_open() {
            return Ok(None);
        }
        let ended = last.and_then(|x| {
            let run = self.run(&x.id);
            // One that stays for what it left running has answered, and is not done.
            let file = if x.rests > 0 { run.events() } else { run.done() };
            file.metadata().ok()?.modified().ok()
        });
        let moved = self
            .db()
            .rewinds(&t.id)?
            .last()
            .map(|r| UNIX_EPOCH + Duration::from_millis(r.created_at.max(0).unsigned_abs()));
        Ok(ended.max(moved))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ai::permissions::Denier,
        common::TestFolder,
        db::{Key, Settings},
    };

    fn did(verb: Verb, text: &str) -> Message {
        Message {
            kind: MessageKind::Action,
            verb: Some(verb),
            text: text.into(),
            ..Default::default()
        }
    }

    #[test]
    fn nothing_out_of_the_folder_of_lacrax_is_thrown_away() {
        let place = TestFolder::new();
        let (home, shop) = (place.join("home"), place.join("shop"));
        fs::create_dir_all(&shop).unwrap();
        let engine = Engine::new(home.clone(), "no-program".into(), |_| {}).unwrap();
        let gone = engine.gone().unwrap();
        for other in [&shop, &home.join("../shop"), &home] {
            let e = engine.throw(other, &gone).unwrap_err();
            assert_eq!(e.reason, Reason::TaskNotDeleted, "{}", other.display());
        }
        fs::create_dir_all(home.join("chats/1")).unwrap();
        engine.throw(&home.join("chats/1"), &gone).unwrap();
        assert!(shop.exists() && !home.join("chats/1").exists());
    }

    #[test]
    fn nothing_begins_while_the_files_of_a_folder_move() {
        let home = TestFolder::new();
        let engine = Engine::new(home.to_path_buf(), "no-program".into(), |_| {}).unwrap();
        let settings = Settings { claude: "C:/nowhere/claude.exe".into(), ..Default::default() };
        engine.db().set_data(Key::Settings, &settings).unwrap();
        let t = Task { id: "t".into(), status: Status::Queued, ..Default::default() };
        engine.db().create_task(&t).unwrap();
        engine.db().create_turn("t", &Turn { id: "a".into(), ..Default::default() }).unwrap();
        let status = || engine.db().task("t").unwrap().status;
        let moving = engine.lock_folders();
        engine.tick();
        assert_eq!(status(), Status::Queued);
        drop(moving);
        engine.tick();
        assert_ne!(status(), Status::Queued, "it was its turn");
    }

    #[test]
    fn an_agent_says_which_files_are_its_own_unless_it_runs_something() {
        let edits = [did(Verb::Read, "a.ts"), did(Verb::Edit, "src\\Cart.ts")];
        let told = told_by(&edits, &[], "C:/shop");
        assert_eq!((told.files, told.did_more), (HashSet::from(["src/cart.ts".into()]), false));
        for verb in [Verb::Run, Verb::Use, Verb::Delegate] {
            assert!(told_by(&[did(verb, "npm run format")], &[], "C:/shop").did_more, "{verb:?}");
        }
        let denied = Message { denied: Some(Denier::Person), ..did(Verb::Write, "b.ts") };
        assert_eq!(told_by(&[denied], &[], "C:/shop"), Told::default());
    }
}
