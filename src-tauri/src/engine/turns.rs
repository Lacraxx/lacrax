//! What the person asks for: a new task, one more message, to go on, or to keep it for later.

use super::{Engine, Prompt, Said, review, said::How};
use crate::{
    ai::{
        Ai,
        permissions::{ASK, AUTO, FREE, PLAN},
    },
    common::{Reason, Res, lock, now, truncate_text},
    db::{Decision, Project, SavedTask, Status, Task, Turn},
    git,
};
use std::{
    fs,
    path::{Path, PathBuf},
};
use uuid::Uuid;

/// A window is not back at the very second: asking too early would only end the same way.
const MARGIN: i64 = 60_000;

/// Its AI does not remember these, and the person still has them in the conversation.
const AGAIN: &str = "[Before this message the person asked you for what comes next, and you were stopped halfway. You do \
not remember it, but whatever you had changed is still in the files.]";
const NOW: &str = "[And this is what they ask for now:]";

/// Where a new task works.
#[derive(Default)]
struct Place {
    branch: String,
    folder: PathBuf,
    base: String,
    started_from: String,
}

impl Engine {
    pub fn create(&self, project: &str, p: Prompt) -> Res<Task> {
        let (text, permissions) = (p.words()?, valid_mode(&p.permissions)?);
        // Without one it is a chat.
        let proj = if project.is_empty() { None } else { Some(self.db().project(project)?) };
        // First of all: one that cannot do it leaves nothing half made.
        let plugin = self.plugin_for(&p)?;
        let said = Said {
            text: text.into(),
            images: p.images.clone(),
            attached: p.attached.clone(),
            ..Default::default()
        };
        let turn = self.prepare_turn(&Task { ai: p.ai, ..Default::default() }, &said)?;
        let creating = lock(&self.creating);
        // Again: somebody may have just taken it out, and nobody would see what works in it.
        let proj = proj.map(|p| self.db().project(&p.id)).transpose()?;
        let title = first_line(text, 90);
        let id = Uuid::new_v4().to_string();
        let place = match &proj {
            Some(proj) => self.new_copy(proj, &title)?,
            None => self.new_room(&id)?,
        };
        let repo = proj.as_ref().map(|p| PathBuf::from(&p.path));
        let task = Task {
            id: id.clone(),
            project: proj.map(|p| p.id).unwrap_or_default(),
            title,
            status: Status::Queued,
            branch: place.branch,
            folder: place.folder.to_string_lossy().into_owned(),
            base: place.base,
            session: Uuid::new_v4().to_string(),
            ai: p.ai,
            agent: p.agent.clone(),
            model: p.model.clone(),
            effort: p.effort.clone(),
            permissions: permissions.into(),
            created_at: now(),
            started_from: place.started_from,
            ..Default::default()
        };
        // A copy that was just made is as its branch.
        let point = repo.map_or(Ok(String::new()), |repo| git::tree_of(&repo, &task.branch));
        // Failing here would leave a copy that is of no task.
        let point = point.unwrap_or_else(|e| self.without_point(&task, &e));
        let turn = self.at_point(&task, turn, point);
        {
            // Without its instruction nobody would know what to do, and it could never go on.
            let db = self.db();
            db.together(|| {
                db.create_task(&task)?;
                db.set_plugin(&id, &plugin)?;
                db.create_turn(&id, &turn)
            })?;
        }
        drop(creating);
        self.dispatch();
        self.tasks_changed();
        self.db().task(&id)
    }

    pub fn save_task(&self, project: &str, p: &Prompt) -> Res<()> {
        let text = p.words()?;
        let name = first_line(text, 60);
        let db = self.db();
        // Asked for again just as it was, it is the same one.
        let is_same = |s: &SavedTask| {
            s.instruction == text && s.project == project && s.ai == p.ai && s.agent == p.agent
        };
        if !db.saved_tasks()?.iter().any(is_same) {
            db.save_task(&SavedTask {
                id: Uuid::new_v4().to_string(),
                name,
                instruction: text.into(),
                project: db.project(project)?.id,
                ai: p.ai,
                agent: p.agent.clone(),
            })?;
        }
        drop(db);
        self.tasks_changed();
        Ok(())
    }

    /// The copy of a new task, and the branch that is only its own.
    fn new_copy(&self, proj: &Project, title: &str) -> Res<Place> {
        let repo = Path::new(&proj.path);
        let copies = self.home.join("worktrees").join(&proj.id[..8]);
        let short = slug(title);
        // A closed task keeps its place, also when the person has merged and deleted its branch.
        let taken: Vec<String> = self.db().tasks()?.into_iter().map(|t| t.folder).collect();
        let is_free = |n: &String| {
            !git::branch_exists(repo, &format!("lacrax/{n}"))
                && !taken.iter().any(|t| Path::new(t) == copies.join(n))
        };
        let name = (1..)
            .map(|n| if n == 1 { short.clone() } else { format!("{short}-{n}") })
            .find(is_free)
            .unwrap_or_default();
        let branch = format!("lacrax/{name}");
        let folder = copies.join(&name);
        let base = git::create_worktree(repo, &folder, &branch)?;
        let started_from = git::current_branch(repo).unwrap_or_default();
        Ok(Place { branch, folder, base, started_from })
    }

    fn new_room(&self, id: &str) -> Res<Place> {
        let folder = self.chat_folder(id);
        fs::create_dir_all(&folder).map_err(|e| Reason::TaskNotPrepared.with(e))?;
        Ok(Place { folder, ..Default::default() })
    }

    /// Continues a task that waits for the person or has already ended.
    pub fn send(&self, id: &str, p: Prompt) -> Res<()> {
        self.send_at(id, p, 0)
    }

    /// Written while the window showed it at work: it reads it then, or it goes on with it.
    pub fn send_at_work(&self, id: &str, p: Prompt) -> Res<()> {
        if self.say_midway(id, &p)? { Ok(()) } else { self.send_at(id, p, 0) }
    }

    /// The same, but in the queue until that moment.
    fn send_at(&self, id: &str, p: Prompt, starts_at: i64) -> Res<()> {
        let permissions = valid_mode(&p.permissions)?;
        let _copies = self.lock_copies();
        let t = self.db().task(id)?;
        if t.status.is_open() {
            return Err(Reason::TaskBusy.into());
        }
        if t.discarded {
            return Err(Reason::WorkDiscarded.into());
        }
        if !t.is_chat() {
            // Out of Lacrax, nobody would see it work.
            self.db().project(&t.project)?;
        }
        let turns = self.db().turns(id)?;
        let last = turns.last();
        let unread = self.unread(&t, last)?;
        // Its agent never got to read what it was asked for: it all goes together.
        let before = unread.map(|turn| Said {
            text: turn.instruction.clone(),
            images: self.images_of(turn),
            attached: self.attached_of(turn),
            comments: turn.comments.clone(),
            how: None,
        });
        let comments = self.chosen_comments(id, &p.comments)?;
        let now =
            Said { text: p.text, images: p.images, attached: p.attached, comments, how: None };
        let left = last.map(|turn| self.left_unsaid(turn)).unwrap_or_default();
        let all = before.into_iter().chain(left).chain([now]);
        let all = Said::join(all);
        if all.is_empty() {
            return Err(Reason::PromptEmpty.into());
        }
        self.drop_checks(id)?;
        // Before `step`: in a large project it takes a while, and the watcher goes on.
        self.restore_copy(&t)?;
        if t.status.is_closed() {
            self.settle_base(&t)?;
        }
        let t = self.db().task(id)?;
        let point = self.point_now(&t);
        let _step = self.lock_step();
        let turn = self.prepare_turn(&t, &all)?;
        let turn = self.at_point(&t, turn, point);
        let kept = turns.len() - usize::from(unread.is_some());
        self.tell_again(self.untold(&t, &turns[..kept]), &turn)?;
        {
            let db = self.db();
            db.together(|| {
                db.set_options(id, &p.model, &p.effort, permissions)?;
                match unread {
                    // Kept, the person and the agent would read it twice.
                    Some(before) => {
                        db.replace_turn(id, &before.id, &turn, &Uuid::new_v4().to_string())?;
                    }
                    None => db.create_turn(id, &turn)?,
                }
                db.forget_comments(id, &p.comments)?;
                db.set_start(id, starts_at)?;
                db.set_status(id, Status::Queued, None)?;
                // Whatever it does now is not there yet.
                db.set_merged(id, "")
            })?;
        }
        match (unread, last) {
            (Some(before), _) => {
                let _ = fs::remove_dir_all(self.run(&before.id).folder());
                let _ = self.repo_of(&t).and_then(|repo| git::forget(&repo, [id, &before.id]));
            }
            (None, Some(last)) => self.forget_unsaid(last),
            (None, None) => {}
        }
        self.dispatch_now();
        self.tasks_changed();
        self.settled(id);
        self.conversation_changed(id);
        Ok(())
    }

    /// Before what it is asked for now, what it was asked and does not remember.
    fn tell_again(&self, untold: &[Turn], turn: &Turn) -> Res<()> {
        if untold.is_empty() {
            return Ok(());
        }
        let file = self.run(&turn.id).instruction();
        let failed = |e: std::io::Error| Reason::PromptNotSaved.with(e);
        let now = fs::read_to_string(&file).map_err(failed)?;
        let before: Vec<_> = untold.iter().map(review::asked_in).collect();
        let all = format!("{AGAIN}\n\n{}\n\n{NOW}\n\n{now}", before.join("\n\n"));
        fs::write(file, all).map_err(failed)
    }

    pub fn resume(&self, id: &str, p: Prompt, otherwise: &str) -> Res<()> {
        let t = self.db().task(id)?;
        self.send(id, self.written_or(&t, p, otherwise)?)
    }

    /// If the person wrote nothing the agent reads `otherwise`, which comes in their language.
    fn written_or(&self, t: &Task, mut p: Prompt, otherwise: &str) -> Res<Prompt> {
        if p.text.trim().is_empty() && p.comments.is_empty() && !self.has_unread(t)? {
            p.text = otherwise.into();
        }
        Ok(p)
    }

    /// The last message, if nobody read it: its agent never opened, or failed before anything else.
    fn unread<'a>(&self, t: &Task, last: Option<&'a Turn>) -> Res<Option<&'a Turn>> {
        let Some(last) = last else { return Ok(None) };
        // Something came after it, and the person went back: it was read then.
        if self.db().rewinds(&t.id)?.iter().any(|r| r.place == last.id) {
            return Ok(None);
        }
        let failed = self.with_reader(t, &last.id, |l| {
            l.read(&self.run(&last.id).events());
            l.went_unread()
        });
        Ok((!t.session_started || last.pid == 0 || failed).then_some(last))
    }

    fn has_unread(&self, t: &Task) -> Res<bool> {
        let last = self.db().last_turn(&t.id)?;
        Ok(self.unread(t, last.as_ref())?.is_some())
    }

    /// The person signed in again: what could not get through goes on its way.
    pub(super) fn retry_signed_out(&self, ai: Ai) {
        self.guard("sending again after signing in", || {
            let tasks = self.db().tasks()?;
            let is_signed_out = |t: &Task| {
                matches!(&t.decision, Some(Decision::Problem(p)) if p.reason == ai.signed_out())
            };
            let waits =
                |t: &&Task| t.ai == ai && t.status == Status::Stopped && is_signed_out(t);
            for t in tasks.iter().filter(waits) {
                // One that cannot go does not keep the others waiting.
                self.guard("sending again after signing in", || {
                    // Halfway through its work, how to go on is up to the person.
                    if !self.has_unread(t)? {
                        return Ok(());
                    }
                    let left = self.left_unsaid(&self.last_turn(&t.id)?);
                    let How { model, effort, permissions } =
                        Said::join(left).how.unwrap_or_else(|| How::of(t));
                    let same = Prompt { model, effort, permissions, ..Default::default() };
                    self.send(&t.id, same)
                });
            }
            Ok(())
        });
    }

    /// Goes on by itself when the window of the plan that ran out is back, at the time it says.
    pub fn wait_for_limit(&self, id: &str, p: Prompt, otherwise: &str) -> Res<()> {
        let t = self.db().task(id)?;
        let resets_at = match &t.decision {
            Some(Decision::Limit(spent)) => spent.limit.resets_at,
            _ => 0,
        };
        if t.status != Status::Limit || resets_at == 0 {
            return Err(Reason::RequestGone.into());
        }
        self.send_at(id, self.written_or(&t, p, otherwise)?, resets_at + MARGIN)
    }
}

pub(super) fn valid_mode(p: &str) -> Res<&str> {
    match p {
        // Without saying it, never more than what was asked for.
        "" => Ok(ASK),
        ASK | AUTO | FREE | PLAN => Ok(p),
        _ => Err(Reason::PermissionMode.into()),
    }
}

/// What names something of the person: short enough for the sidebar.
pub(super) fn first_line(text: &str, most: usize) -> String {
    truncate_text(text.lines().next().unwrap_or_default().trim(), most)
}

/// A short, safe name for the branch: "Añadir envío" becomes "anadir-envio".
pub(super) fn slug(title: &str) -> String {
    let mut s = String::new();
    for c in title.to_lowercase().chars() {
        let c = match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            s.push(c);
        } else if !s.is_empty() && !s.ends_with('-') {
            s.push('-');
        }
        if s.len() >= 40 {
            // Cut at the last whole word.
            s.truncate(s.rfind('-').unwrap_or(s.len()));
            break;
        }
    }
    let s = s.trim_matches('-');
    if s.is_empty() { "task".into() } else { s.into() }
}

#[cfg(test)]
mod tests {
    #[test]
    fn slugs() {
        assert_eq!(super::slug("Añadir envío: ¿ya?"), "anadir-envio-ya");
        assert_eq!(super::slug("¿¿??"), "task");
        assert_eq!(super::slug("../../etc && rm"), "etc-rm");
    }

    #[test]
    fn only_the_four_modes_and_none_of_them_by_mistake() {
        let mode = |p| super::valid_mode(p).ok();
        assert_eq!(mode(""), Some("default"), "nobody goes on alone without choosing it");
        for known in ["auto", "default", "bypassPermissions", "plan"] {
            assert_eq!(mode(known), Some(known));
        }
        for other in ["acceptEdits", "dontAsk", "Auto", " auto"] {
            assert_eq!(mode(other), None, "{other}");
        }
    }
}
