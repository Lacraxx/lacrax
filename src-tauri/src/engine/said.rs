//! What the person writes while an agent works: it reads it between two steps, or when it ends.

use super::{Engine, ImageAttachment, Prompt, attached};
use crate::{
    ai::{Attached, Comment, Run, said},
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
}

/// Where what goes with a message waits.
fn beside(run: &Run, id: &str) -> PathBuf {
    run.said().join(id)
}

fn read(run: &Run, id: &str, waiting: Value) -> Option<Said> {
    let Waiting { text, images, attached, comments } = serde_json::from_value(waiting).ok()?;
    Some(Said { text, images: attached::read_images(&beside(run, id), images), attached, comments })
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
        let status = self.db().task(id)?.status;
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
        let said = said::next_id(&run);
        fs::create_dir_all(run.said()).map_err(|e| Reason::PromptNotSaved.with(e))?;
        // The files as they are now, not as they will be when it ends.
        attached::keep_images(&beside(&run, &said), &p.images)?;
        let attached = attached::keep_files(&beside(&run, &said).join("files"), &p.attached)?;
        let one = Waiting { text: text.into(), images: p.images.len() as u32, attached, comments };
        write_whole(&said::path(&run, &said), json!(one).to_string().as_bytes())?;
        // Now that they wait there: the same as when they are taken back.
        self.db().forget_comments(id, &p.comments)?;
        self.conversation_changed(id);
        Ok(true)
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
        let all = Said::join(left);
        let next = self.prepare_turn(t, &all)?;
        self.end_turn(t, turn)?;
        // Again: what its agent brought may have moved where its work starts.
        let t = &{ self.db().task(&t.id)? };
        let next = self.at_point(t, next, self.point_now(t));
        {
            let db = self.db();
            db.together(|| {
                db.create_turn(&t.id, &next)?;
                db.set_start(&t.id, 0)?;
                db.set_status(&t.id, Status::Queued, None).map(drop)
            })?;
        }
        // Now that they are in the history: closing Lacrax in between loses none.
        self.forget_unsaid(turn);
        self.tasks_changed();
        self.conversation_changed(&t.id);
        Ok(true)
    }
}
