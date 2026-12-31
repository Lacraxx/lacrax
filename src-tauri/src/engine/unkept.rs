//! What git does not keep and goes with a copy: how it gets to the folder, or waits put aside.

use super::{Engine, watch::outcome};
use crate::{
    ai::{MessageKind, Verb},
    common::{Reason, Res},
    db::{Apart, Status, Task, TaskCopy, Turn},
    git::{self, Loose},
};
use std::{fs, path::Path};

/// The version of no file.
const NOT_YET: &str = "not together";

/// Some paths, once each.
fn once(mut all: Vec<String>) -> Vec<String> {
    all.sort();
    all.dedup();
    all
}

fn is_there(folder: &Path, path: &str) -> bool {
    folder.join(path.trim_end_matches('/')).symlink_metadata().is_ok()
}

impl Engine {
    /// Where two met and git leaves no marks, nothing in the files says that it is not done yet.
    pub(super) fn not_together(
        &self,
        t: &Task,
        turn: &Turn,
        c: &TaskCopy,
        folder: &Path,
    ) -> Res<Vec<String>> {
        if c.clash.is_empty() {
            return Ok(Vec::new());
        }
        let progress = self.progress(t, &turn.id)?;
        let (run, finish) = (self.run(&turn.id), progress.finish.as_ref());
        let (status, _) = outcome(t, &run, finish, progress.initialized, None);
        if status != Status::Idle || self.was_stopped(turn) {
            return Ok(c.clash.clone());
        }
        if turn.clash.is_empty() {
            // The person has said what to do with them, also if that was to leave them so.
            return Ok(Vec::new());
        }
        let met: Vec<_> = c.loose.iter().filter(|x| !x.mine.is_empty()).collect();
        let paths: Vec<_> = met.iter().map(|x| x.path.clone()).collect();
        let is_same = |all: &[Loose], x: &Loose| {
            all.iter().any(|now| now.path == x.path && now.version == x.mine)
        };
        let here = git::as_they_are(Path::new(&t.folder), &paths);
        let there = git::as_they_are(folder, &paths);
        let left = met.iter().filter(|x| is_same(&here, x) && !is_same(&there, x));
        Ok(left.map(|x| x.path.clone()).collect())
    }

    /// Of what git does not keep, what it changed, and those that somebody else changed too.
    pub(super) fn loose_of(
        &self,
        t: &Task,
        c: &TaskCopy,
        folder: &Path,
        mine: &str,
    ) -> Res<(Vec<String>, Vec<Loose>)> {
        let mine = self.loose_changed(t, c, mine)?;
        let paths: Vec<_> = mine.iter().map(|x| x.path.clone()).collect();
        let (mut brings, mut met) = (Vec::new(), Vec::new());
        for there in git::as_they_are(folder, &paths) {
            let Some(x) = mine.iter().find(|x| x.path == there.path) else { continue };
            if there.version == x.version {
                brings.push(there.path);
            } else if there.version != x.mine {
                met.push(Loose { mine: x.mine.clone(), ..there });
            }
        }
        Ok((brings, met))
    }

    /// Each one as it was when it was brought, and as it is now in the copy.
    fn loose_changed(&self, t: &Task, c: &TaskCopy, mine: &str) -> Res<Vec<Loose>> {
        let copy = Path::new(&t.folder);
        let turns = self.db().turns(&t.id)?;
        let mut paths = git::loose_in(copy, mine)?;
        for turn in turns.iter().skip_while(|x| x.id != c.turn) {
            // What it wrote with its own tools is of the person too, also where git does not look.
            paths.extend(self.with_reader(t, &turn.id, |l| {
                l.read(&self.run(&turn.id).events());
                let wrote = l.messages.iter().filter(|m| {
                    let is_change = matches!(m.verb, Some(Verb::Edit | Verb::Write));
                    m.kind == MessageKind::Action && is_change && m.denied.is_none()
                });
                let wrote = wrote.map(|m| m.text.clone());
                wrote.filter(|p| Path::new(p).is_relative()).collect::<Vec<_>>()
            }));
        }
        let paths = git::not_kept(copy, mine, once(paths))?;
        let was = |path: &str| {
            c.loose.iter().find(|x| x.path == path).map_or("", |x| x.version.as_str()).to_owned()
        };
        let mut mine = git::as_they_are(copy, &paths);
        // None of them is ever taken away from the person: there is no other copy of it.
        mine.retain(|x| !x.version.is_empty() && x.version != was(&x.path));
        let of = |x: Loose| Loose { version: was(&x.path), mine: x.version, path: x.path };
        Ok(mine.into_iter().map(of).collect())
    }

    /// What no tree has, such as a new project with a git of its own: it would go with the copy.
    pub(super) fn bring_left_out(
        &self,
        c: &TaskCopy,
        turn: &Turn,
        copy: &Path,
        folder: &Path,
    ) -> Res<()> {
        let all = git::left_out(copy)?;
        let is_mine = |path: &str| c.loose.iter().any(|x| x.path == path && x.version == turn.id);
        if let Some(path) = all.iter().find(|p| is_there(folder, p) && !is_mine(p)) {
            return Err(Reason::ClashLeft.with(path));
        }
        if all.is_empty() {
            return Ok(());
        }
        // Noted first: what is left there halfway is of this turn, which does it again.
        let noted = all.iter().filter(|p| !is_mine(p)).map(|path| Loose {
            path: path.clone(),
            version: turn.id.clone(),
            mine: String::new(),
        });
        let loose = c.loose.iter().cloned().chain(noted).collect();
        self.db().keep_copy(&TaskCopy { loose, ..c.clone() })?;
        all.iter().try_for_each(|path| git::put_left_out(copy, folder, path))
    }

    /// Its copy goes away, and git would not have these: they wait with what was said.
    pub(super) fn keep_loose(&self, t: &Task, c: &TaskCopy, tree: &str) -> Res<Vec<Loose>> {
        let (copy, kept) = (Path::new(&t.folder), self.run(&c.turn).apart());
        let mut all = self.loose_changed(t, c, tree)?;
        for x in &mut all {
            if c.loose.iter().any(|known| known.path == x.path && known.mine == x.mine) {
                // Not put together with what the person has, which is never written over with it.
                x.version = NOT_YET.into();
            }
        }
        let paths: Vec<_> = all.iter().map(|x| x.path.clone()).collect();
        let left_out = git::left_out(copy)?;
        // Of a time before that did not get to its end.
        let _ = fs::remove_dir_all(&kept);
        git::put_loose(copy, &kept, &paths)?;
        left_out.iter().try_for_each(|path| git::put_left_out(copy, &kept, path))?;
        all.extend(left_out.into_iter().map(|path| Loose { path, ..Default::default() }));
        Ok(all)
    }

    /// What was kept so, before anything moves. With something else in its place, it stays there.
    pub(super) fn check_loose(&self, a: &Apart, folder: &Path) -> Res<()> {
        let paths: Vec<_> = a.loose.iter().map(|x| x.path.clone()).collect();
        let there = git::as_they_are(folder, &paths);
        let fits = |x: &Loose| {
            if x.mine.is_empty() {
                return !is_there(folder, &x.path);
            }
            let now = there.iter().find(|now| now.path == x.path);
            now.is_some_and(|now| now.version == x.version || now.version == x.mine)
        };
        if a.loose.iter().all(fits) { Ok(()) } else { Err(Reason::BranchMovedOn.into()) }
    }

    pub(super) fn bring_loose(&self, a: &Apart, folder: &Path) -> Res<()> {
        let kept = self.run(&a.turn).apart();
        a.loose.iter().try_for_each(|x| git::put_left_out(&kept, folder, &x.path))?;
        let _ = fs::remove_dir_all(kept);
        Ok(())
    }
}
