//! What the person writes while an agent works: it reads it between two steps, or when it ends.

use super::{Engine, ImageAttachment, Prompt, attached, copies::names_git, turns::valid_mode};
use crate::{
    ai::{Ai, Attached, Comment, Run, permissions::AUTO, said},
    common::{Reason, Res, write_whole},
    db::{Status, Task, Turn},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{fs, path::PathBuf};

#[derive(Serialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Said {
    pub text: String,
    pub images: Vec<ImageAttachment>,
    pub attached: Vec<Attached>,
    /// The window asks for them apart, with their place.
    #[serde(skip)]
    pub comments: Vec<Comment>,
    /// Chosen for this message, while its agent worked in another way.
    #[serde(skip)]
    pub how: Option<How>,
}

/// Who answers, with which model, how hard it tries, and what it does without asking.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct How {
    /// Nothing: whoever does it now.
    #[serde(default)]
    pub ai: Option<Ai>,
    pub model: String,
    pub effort: String,
    pub permissions: String,
}

impl How {
    pub(super) fn of(t: &Task) -> Self {
        let [model, effort, permissions] = [&t.model, &t.effort, &t.permissions].map(Clone::clone);
        Self { ai: Some(t.ai), model, effort, permissions }
    }
}

/// As it waits. Its images are apart: whoever looks whether there is something reads this often.
#[derive(Serialize, Deserialize)]
pub(super) struct Waiting {
    pub(super) text: String,
    pub(super) images: u32,
    pub(super) attached: Vec<Attached>,
    /// Those that wait since before there were any have none.
    #[serde(default)]
    pub(super) comments: Vec<Comment>,
    /// Nothing: as its task is.
    #[serde(default)]
    how: Option<How>,
    /// Its agent is in a copy, and this only makes sense in the folder.
    #[serde(default)]
    needs_folder: bool,
}

/// Where what goes with a message waits.
fn beside(run: &Run, id: &str) -> PathBuf {
    run.said().join(id)
}

fn read(run: &Run, id: &str, waiting: Value) -> Option<Said> {
    let one: Waiting = serde_json::from_value(waiting).ok()?;
    let images = attached::read_images(&beside(run, id), one.images);
    let Waiting { text, attached, comments, how, .. } = one;
    Some(Said { text, images, attached, comments, how })
}

pub(super) fn images_waiting(run: &Run, id: &str) -> Vec<ImageAttachment> {
    let found = said::waiting(run).into_iter().find(|(known, _)| known == id);
    found.and_then(|(id, one)| read(run, &id, one)).map(|said| said.images).unwrap_or_default()
}

impl Said {
    /// Several messages that go as one, in their order.
    pub(super) fn join(all: impl IntoIterator<Item = Self>) -> Self {
        let mut one = Self::default();
        for said in all {
            one.text = format!("{}\n\n{}", one.text, said.text.trim()).trim().to_owned();
            one.images.extend(said.images);
            one.attached.extend(said.attached);
            // Lacrax closed between two steps, and it is in both of them.
            let is_new = |c: &Comment| one.comments.iter().all(|known| known.id != c.id);
            let new: Vec<_> = said.comments.into_iter().filter(is_new).collect();
            one.comments.extend(new);
            // The last thing that was chosen.
            one.how = said.how.or(one.how);
        }
        one
    }

    /// A comment says enough by itself. An image or a file does not.
    pub(super) fn is_empty(&self) -> bool {
        self.text.trim().is_empty() && self.comments.is_empty()
    }
}

impl Engine {
    /// False: no agent is at work in it, and it goes as a message of its own.
    pub(super) fn say_midway(&self, id: &str, p: &Prompt) -> Res<bool> {
        let _step = self.lock_step();
        let t = self.db().task(id)?;
        let status = t.status;
        let how = How {
            ai: Some(p.ai.unwrap_or(t.ai)),
            model: p.model.clone(),
            effort: p.effort.clone(),
            permissions: valid_mode(&p.permissions)?.into(),
        };
        let now = How::of(&t);
        // What it asked for since then, the person has not read: this is never its answer.
        let waits = matches!(status, Status::Question | Status::Limit | Status::Stopped);
        if !status.is_open() && !waits {
            return Ok(false);
        }
        let comments = self.chosen_comments(id, &p.comments)?;
        let text = p.text.trim();
        if text.is_empty() && comments.is_empty() {
            return Err(Reason::PromptEmpty.into());
        }
        let run = self.run(&self.last_turn(id)?.id);
        // Also to go back to how its task is, after choosing another way for one that still waits.
        let has_chosen = said::waiting(&run).iter().any(|(_, one)| !one["how"].is_null());
        let how = (has_chosen || how != now).then_some(how);
        let said = said::next_id(&run);
        fs::create_dir_all(run.said()).map_err(|e| Reason::PromptNotSaved.with(e))?;
        // The files as they are now, not as they will be when it ends.
        attached::keep_images(&beside(&run, &said), &p.images)?;
        let attached = attached::keep_files(&beside(&run, &said).join("files"), &p.attached)?;
        let images = p.images.len() as u32;
        let needs_folder = self.is_in_copy(&t) && names_git(text);
        let one = Waiting { text: text.into(), images, attached, comments, how, needs_folder };
        write_whole(&said::path(&run, &said), json!(one).to_string().as_bytes())?;
        // Now that they wait there: the same as when they are taken back.
        self.db().forget_comments(id, &p.comments)?;
        self.conversation_changed(id);
        Ok(true)
    }

    /// The person has just let it go on alone: that is newer than the mode of what waits.
    pub(super) fn leave_waiting_alone(&self, run: &Run) -> Res<()> {
        for (id, mut one) in said::waiting(run) {
            if !one["how"].is_null() {
                one["how"]["permissions"] = AUTO.into();
                write_whole(&said::path(run, &id), one.to_string().as_bytes())?;
            }
        }
        Ok(())
    }

    /// For the person to write it again. Nothing: its agent was faster.
    pub fn take_back(&self, task: &str, id: &str) -> Res<Option<Said>> {
        let _step = self.lock_step();
        let run = self.run(&self.last_turn(task)?.id);
        let found = said::waiting(&run).into_iter().find(|(known, _)| known == id);
        let said = found.and_then(|(id, said)| read(&run, &id, said));
        if let Some(said) = &said {
            // First: closing Lacrax in between leaves them twice, and never lost.
            self.db().keep_comments(task, &said.comments)?;
        }
        let said = said.filter(|_| said::remove(&run, id));
        self.conversation_changed(task);
        Ok(said)
    }

    pub(super) fn waiting_comments(&self, turn: &Turn) -> Vec<Comment> {
        let read = |said| serde_json::from_value::<Waiting>(said).ok();
        let all = said::waiting(&self.run(&turn.id)).into_iter();
        all.filter_map(|(_, said)| read(said)).flat_map(|one| one.comments).collect()
    }

    /// Those that its last turn did not get to read.
    pub(super) fn left_unsaid(&self, turn: &Turn) -> Vec<Said> {
        let run = self.run(&turn.id);
        let all = said::waiting(&run).into_iter();
        all.filter_map(|(id, said)| read(&run, &id, said)).collect()
    }

    /// They go in another turn, which already has them.
    pub(super) fn forget_unsaid(&self, turn: &Turn) {
        let run = self.run(&turn.id);
        for (id, _) in said::waiting(&run) {
            said::remove(&run, &id);
            let _ = fs::remove_dir_all(beside(&run, &id));
        }
    }

    /// It ended without reading something: that goes next, by itself. False: there was nothing.
    pub(super) fn go_on(&self, t: &Task, turn: &Turn) -> Res<bool> {
        let left = self.left_unsaid(turn);
        if left.is_empty() || self.is_leaving() {
            return Ok(false);
        }
        // Read before its last words, it may not say yet that its AI has the conversation.
        let t = &self.db().task(&t.id)?;
        let all = Said::join(left);
        let How { ai, model, effort, permissions } = all.how.clone().unwrap_or_else(|| How::of(t));
        let turns = self.db().turns(&t.id)?;
        let ai = ai.unwrap_or(t.ai);
        let to = if ai == t.ai { t.clone() } else { self.hand_to(t, ai, &turns)? };
        let to = Task { model, effort, permissions, ..to };
        let next = self.prepare_turn(&to, &all)?;
        self.brief(&to, &turns, &next)?;
        self.begin_next(t, turn, &next, Some(&to))?;
        // Now that they are in the history: closing Lacrax in between loses none.
        self.forget_unsaid(turn);
        Ok(true)
    }

    /// One more turn right after another, which ends here with nobody told. `to`: as it goes on.
    pub(super) fn begin_next(
        &self,
        t: &Task,
        turn: &Turn,
        next: &Turn,
        to: Option<&Task>,
    ) -> Res<()> {
        self.end_turn(t, turn)?;
        let next = self.at_point(t, next.clone());
        {
            let db = self.db();
            db.together(|| {
                db.create_turn(&t.id, &next)?;
                if let Some(to) = to {
                    if to.ai != t.ai {
                        db.set_session(to)?;
                    }
                    db.set_options(&t.id, &to.model, &to.effort, &to.permissions)?;
                }
                db.set_start(&t.id, 0)?;
                db.set_status(&t.id, Status::Queued, None).map(drop)
            })?;
        }
        self.tasks_changed();
        self.conversation_changed(&t.id);
        Ok(())
    }
}
