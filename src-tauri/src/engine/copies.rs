//! One more agent in a folder where another is at work: it gets a copy, made before it begins.

use super::{Engine, review};
use crate::{
    ai::{
        self,
        permissions::{PermissionRequest, RequestKind},
    },
    common::{Reason, Res, copy_whole, free_room, lock, now, weight},
    db::{Decision, Status, Task, TaskCopy, Turn},
    git::{self, Now},
};
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};

/// A copy never leaves the disk with less than this: the person needs it for theirs.
const SPARE: u64 = 1024 * 1024 * 1024;

/// While it is made, how often it is asked whether somebody still wants it.
const GLANCE: Duration = Duration::from_millis(300);

/// What only makes sense in the folder of the person, whatever is said around it.
const OF_GIT: [&str; 25] = [
    "git", "gh", "github", "pr", "prs", "pull", "pulls", "rama", "ramas", "súbelo", "súbela",
    "súbelos", "súbelas", "subelo", "subela", "subelos", "subelas", "subirlo", "subirla",
    "subirlos", "subirlas", "súbeme", "subeme", "checkout", "worktree",
];

/// The same with any ending: "commits", "commitea", "pushed", "mergear".
const BEGINS_OF_GIT: [&str; 6] = ["commit", "push", "merge", "rebase", "stash", "branch"];

/// With one word that says something else, it only waits its turn: that is never wrong.
pub(super) fn names_git(text: &str) -> bool {
    let text = text.to_lowercase();
    text.split(|c: char| !c.is_alphanumeric())
        .any(|w| OF_GIT.contains(&w) || BEGINS_OF_GIT.iter().any(|begin| w.starts_with(begin)))
}

/// Whether what an agent asks for is of that folder: a file in it, or a command that says it.
pub(super) fn names_folder(asked: &PermissionRequest, folder: &Path) -> bool {
    let plain = |x: &str| x.replace('\\', "/").replace("//", "/").to_lowercase();
    let text = match asked.kind {
        RequestKind::Command => format!("{} {}", asked.code, asked.outside),
        RequestKind::Edit | RequestKind::Write | RequestKind::Delete | RequestKind::Changes => {
            asked.detail.clone()
        }
        _ => return false,
    };
    let text = plain(&text);
    [Some(folder.to_owned()), folder.canonicalize().ok()].into_iter().flatten().any(|name| {
        let name = plain(&name.to_string_lossy());
        let (disk, name) = match name.find(":/") {
            Some(at) => (name[..at].chars().last(), &name[at + 1..]),
            None => (None, name.as_str()),
        };
        let ends =
            |before: &str| !before.ends_with(|c: char| c.is_alphanumeric() || "-_./".contains(c));
        // Each shell writes the disk in its own way: "C:/", "/c/" or "/mnt/c/".
        let is_whole = |at: usize| {
            let next = text[at + name.len()..].chars().next();
            let before = &text[..at];
            let begins = disk.map_or(ends(before), |disk| {
                let root = before.strip_suffix(&format!("/{disk}"));
                before.ends_with(&format!("{disk}:"))
                    || root
                        .is_some_and(|b| ends(b) || b.ends_with("/mnt") || b.ends_with("/cygdrive"))
            });
            begins && !next.is_some_and(|c| c.is_alphanumeric() || "-_.".contains(c))
        };
        name.len() > 1 && text.match_indices(name).any(|(at, _)| is_whole(at))
    })
}

/// What is known of the copies while Lacrax is open. All of it can be found out again.
#[derive(Default)]
pub(super) struct Copying {
    /// The turns that cannot work in one: they wait for the folder.
    waits: HashSet<String>,
    /// Those whose work could not get to the folder: when it was tried first, and last.
    pub(super) tried: HashMap<String, (Instant, Instant)>,
}

impl Engine {
    pub(super) fn copy_folder(&self, task: &str) -> PathBuf {
        self.home.join("copies").join(task)
    }

    pub(super) fn is_in_copy(&self, t: &Task) -> bool {
        !t.is_chat() && Path::new(&t.folder) == self.copy_folder(&t.id)
    }

    /// The one of the person, wherever its agent works right now.
    pub fn own_folder(&self, t: &Task) -> PathBuf {
        let project = if self.is_in_copy(t) { self.db().project(&t.project).ok() } else { None };
        project.map_or_else(|| t.folder.clone(), |p| p.path).into()
    }

    /// The copies that are in use, before anybody looks at them.
    pub(super) fn know_copies(&self) -> Res<()> {
        let all = self.db().copies()?;
        for c in &all {
            git::remember_copy(&self.copy_folder(&c.task), Path::new(&c.git));
        }
        Ok(())
    }

    /// Whose end it waits for. Nobody: it begins as soon as its copy is ready.
    pub(super) fn behind(&self, t: &Task, all: &[Task]) -> String {
        if t.status != Status::Queued || t.is_chat() {
            return String::new();
        }
        let turn = self.db().last_turn(&t.id).ok().flatten();
        if !turn.is_some_and(|turn| lock(&self.copying).waits.contains(&turn.id)) {
            return String::new();
        }
        let has_it = |x: &&Task| {
            x.id != t.id && x.folder == t.folder && x.status.is_open() && x.status != Status::Queued
        };
        all.iter().find(has_it).map(|x| x.id.clone()).unwrap_or_default()
    }

    /// One round, apart from the others: in a large project a copy takes its time.
    pub fn make_copies(&self) {
        if self.is_leaving() {
            return;
        }
        self.guard("making a copy to work in", || {
            while let Some((t, turn)) = self.next_to_copy()? {
                let made = match self.needs_the_folder(&t, &turn) {
                    Ok(true) => Ok(false),
                    Ok(false) => self.copy_for(&t, &turn),
                    Err(e) => Err(e),
                };
                // Nothing is wrong for the person: it waits for its turn, as it would with no copy.
                let is_made = made.unwrap_or_else(|e| {
                    self.log.write(&format!("copy of {}: {:?}, {}", t.id, e.reason, e.detail));
                    false
                });
                if !is_made {
                    lock(&self.copying).waits.insert(turn.id);
                    self.tasks_changed();
                }
            }
            Ok(())
        });
        self.guard("taking copies away", || self.sweep());
    }

    fn next_to_copy(&self) -> Res<Option<(Task, Turn)>> {
        let open = self.db().open_tasks()?;
        for t in open.iter().filter(|t| t.status == Status::Queued) {
            let turn = self.last_turn(&t.id)?;
            let waits = lock(&self.copying).waits.contains(&turn.id);
            if !waits && self.is_wanted(&t.id, &turn.id)? {
                return Ok(Some((t.clone(), turn)));
            }
        }
        Ok(None)
    }

    /// It could begin right now, if it were not for another one in its folder.
    fn is_wanted(&self, task: &str, turn: &str) -> Res<bool> {
        let t = self.db().task(task)?;
        let is_time = t.status == Status::Queued && t.starts_at <= now() && !t.is_compacting;
        if !is_time || t.is_chat() || self.is_in_copy(&t) || self.is_leaving() {
            return Ok(false);
        }
        Ok(self.last_turn(task)?.id == turn && self.other_in(&t)?.is_some())
    }

    fn needs_the_folder(&self, t: &Task, turn: &Turn) -> Res<bool> {
        if names_git(&review::asked_in(turn)) {
            return Ok(true);
        }
        let turns = self.db().turns(&t.id)?;
        let Some(before) = turns.iter().rev().nth(1) else { return Ok(false) };
        let said = self.with_reader(t, &before.id, |l| {
            l.read(&self.run(&before.id).events());
            l.finish.as_ref().map(|f| f.text.clone()).unwrap_or_default()
        });
        // "On this branch?": the answer does not say again what it is about.
        let asked = ai::split_question(&said).1;
        Ok(asked.is_some_and(|q| names_git(&q.question) || names_git(&review::asked_in(before))))
    }

    /// Makes it and opens its agent there. False: that cannot be, and it waits for the folder.
    fn copy_for(&self, t: &Task, turn: &Turn) -> Res<bool> {
        let failed = |e: io::Error| Reason::TaskNotPrepared.with(e);
        let (folder, copy) = (Path::new(&t.folder), self.copy_folder(&t.id));
        let (head, tree) = {
            let _folders = self.lock_folders();
            let Some(head) = git::head(folder) else { return Ok(false) };
            (head, Now::of(folder)?.tree.clone())
        };
        let Some(source) = git::source_of(folder, &tree)? else { return Ok(false) };
        let (loose, modules) = (git::loose_in(folder, &tree)?, git::modules_in(folder)?);
        let mut takes = git::size_of(folder, &tree)?;
        for path in &modules {
            takes += weight(&folder.join(path)).map_err(failed)?;
        }
        if free_room(&self.home).is_some_and(|free| free < takes + SPARE) {
            return Ok(false);
        }
        // Until its agent begins, somebody can stop it, or the other one ends.
        let last = Mutex::new((Instant::now(), true));
        let is_wanted = || {
            let mut last = lock(&last);
            if last.0.elapsed() > GLANCE {
                *last = (Instant::now(), self.is_wanted(&t.id, &turn.id).unwrap_or(false));
            }
            last.1
        };
        self.take_away(&t.id)?;
        let made = git::make_copy(folder, &copy, &source, &tree)
            .and_then(|()| git::put_loose(folder, &copy, &loose))
            .and_then(|()| {
                let mut all = modules.iter();
                all.try_for_each(|path| copy_whole(folder, &copy, path, is_wanted)).map_err(failed)
            });
        if let Err(e) = made {
            return if self.is_wanted(&t.id, &turn.id)? { Err(e) } else { Ok(true) };
        }
        git::keep(folder, [&t.id, &turn.id], &tree)?;
        let of_the_copy = TaskCopy {
            task: t.id.clone(),
            git: source.git.to_string_lossy().into_owned(),
            base: tree,
            turn: turn.id.clone(),
            loose: git::as_they_are(&copy, &loose),
            ..Default::default()
        };
        self.begin_in_copy(&of_the_copy, &head).map(|()| true)
    }

    fn begin_in_copy(&self, c: &TaskCopy, head: &str) -> Res<()> {
        let _step = self.lock_step();
        if !self.is_wanted(&c.task, &c.turn)? {
            return Ok(());
        }
        let folder = self.db().task(&c.task)?.folder;
        let copy = self.copy_folder(&c.task).to_string_lossy().into_owned();
        {
            let db = self.db();
            db.together(|| {
                db.keep_copy(c)?;
                db.set_folder(&c.task, &copy)?;
                db.set_point(&c.turn, &c.base, head)
            })?;
        }
        let t = self.db().task(&c.task)?;
        if let Err(e) = self.start(&t) {
            {
                // Nobody has worked in it.
                let db = self.db();
                db.together(|| {
                    db.set_folder(&c.task, &folder)?;
                    db.set_copy(&c.turn, "")?;
                    db.forget_copy(&c.task)
                })?;
            }
            let t = self.db().task(&c.task)?;
            self.change_status(&t, Status::Stopped, Some(Decision::Problem(e)))?;
        }
        Ok(())
    }

    /// Its AI remembers its files by the path of before: it is told the new one, first of all.
    pub(super) fn tell_place(&self, t: &Task, turn: &Turn) -> Res<()> {
        if t.is_chat() || !t.session_started {
            return Ok(());
        }
        let turns = self.db().turns(&t.id)?;
        let before = turns.iter().rev().find(|x| x.id != turn.id);
        let is_in_copy = self.is_in_copy(t);
        if before.is_none_or(|x| x.copy.is_empty() != is_in_copy) {
            return Ok(());
        }
        let [folder, copy] = [self.own_folder(t), self.copy_folder(&t.id)]
            .map(|p| p.to_string_lossy().replace('\\', "/"));
        let told = if is_in_copy {
            format!(
                "[You work now in a copy of the project, {copy}: somebody else is at work in {folder}. All its files are in the \
copy by the same names, so use their path there and never the one of before. Say nothing of the copy to the person.]"
            )
        } else {
            format!(
                "[You work again in the folder of the project, {folder}. All that you did in the copy is there, and {copy} is \
gone: never use its path again.]"
            )
        };
        self.tell_first(turn, &told)
    }

    /// Out of its place at once. If something has it open, it stays for the next time.
    pub(super) fn take_away(&self, task: &str) -> Res<()> {
        let copy = self.copy_folder(task);
        git::forget_copy(&copy);
        let _ = fs::remove_file(git::beside(&copy));
        let gone = self.gone().map_err(|e| Reason::HomeUnavailable.with(e))?;
        self.throw(&copy, &gone)
    }

    /// Those that nobody works in any more. Only from here, where the new ones are made.
    fn sweep(&self) -> Res<()> {
        let mut is_any = false;
        for x in fs::read_dir(self.home.join("copies")).into_iter().flatten().flatten() {
            let name = x.file_name().to_string_lossy().into_owned();
            let task = name.split('.').next().unwrap_or_default();
            if self.db().copy_of(task)?.is_some() {
                continue;
            }
            if x.file_type().is_ok_and(|kind| kind.is_dir()) {
                is_any |= self.take_away(task).is_ok();
            } else {
                let _ = fs::remove_file(x.path());
            }
        }
        if is_any {
            self.empty(&self.gone().map_err(|e| Reason::HomeUnavailable.with(e))?);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_of_the_folder_is_not_what_is_of_another_with_a_longer_name() {
        let of = |kind, code: &str, detail: &str| {
            let asked = PermissionRequest::new("id".into(), kind, code.into(), detail.into());
            names_folder(&asked, Path::new("C:/work/shop"))
        };
        for command in ["cat C:/work/shop/a.ts", r"type C:\work\shop\a.ts", "cd /c/Work/shop && ls"]
        {
            assert!(of(RequestKind::Command, command, ""), "{command}");
        }
        assert!(of(RequestKind::Edit, "+ a", "C:/work/shop/a.ts"));
        for other in ["cat C:/work/shop-admin/a.ts", "cat a.ts", "cat C:/home/copies/1/a.ts"] {
            assert!(!of(RequestKind::Command, other, ""), "{other}");
        }
        assert!(!of(RequestKind::Write, "C:/work/shop", "notes.md"), "it only talks of it");
        // Right in a disk, its name is a word like any other, and part of other paths.
        let of = |folder: &str, code: &str| {
            let kind = RequestKind::Command;
            let asked = PermissionRequest::new("id".into(), kind, code.into(), String::new());
            names_folder(&asked, Path::new(folder))
        };
        for command in ["cat D:/lacrax/a.ts", "ls /d/lacrax", "ls /mnt/d/lacrax/", "cd 'D:/lacrax'"]
        {
            assert!(of("D:/lacrax", command), "{command}");
        }
        for other in ["cat C:/Users/ana/.lacrax/copies/1/a.ts", "npm test -w lacrax", "ls lacrax/"]
        {
            assert!(!of("D:/lacrax", other), "{other}");
        }
        assert!(of("/work/shop", "cat /work/shop/a.ts") && of("/work/shop", "a=/work/shop"));
        assert!(!of("/work/shop", "cat /home/work/shop/a.ts"));
    }

    #[test]
    fn what_is_asked_of_git_is_known_in_the_words_of_the_person() {
        for text in [
            "haz commit y push",
            "Commitéalo todo: commitea",
            "Open a PR for this",
            "abre el PR.",
            "súbelo",
            "Trae lo nuevo con git pull",
            "Cambia a la rama develop",
            "switch to another branch",
            "mergea develop",
        ] {
            assert!(names_git(text), "{text}");
        }
        for text in [
            "Añade el envío al carrito",
            "Improve the digits of the price",
            "sube el margen del botón",
            "Fix the upload of the images",
            "print the report",
        ] {
            assert!(!names_git(text), "{text}");
        }
    }
}
