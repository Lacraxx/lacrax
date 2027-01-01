//! Summing up a conversation when the person asks for it: its AI goes on with more room.

use super::Engine;
use crate::{
    ai::{self, Ai, Message, MessageKind},
    common::{Reason, Res, now},
    db::{Compaction, Status, Task, Turn},
};
use std::fs;
use uuid::Uuid;

/// What an AI did for a turn, and then to sum up what was said until there: where, and which one.
pub(super) fn runs_of<'a>(
    turn: &'a Turn,
    all: &'a [Compaction],
) -> impl DoubleEndedIterator<Item = (&'a str, Ai)> {
    let after = all.iter().filter(|c| c.place == turn.id).map(|c| (c.id.as_str(), c.ai));
    std::iter::once((turn.id.as_str(), turn.ai)).chain(after)
}

impl Engine {
    /// Right now or, if it cannot be yet, once its agent ends. Not `wanted`: not even then.
    pub fn compact(&self, id: &str, wanted: bool) -> Res<()> {
        let _step = self.lock_step();
        let t = self.db().task(id)?;
        if !wanted {
            return self.compact_later(id, false);
        }
        if t.is_compacting {
            return Ok(());
        }
        // With no plan left it could not either: it is for when it goes on.
        if t.status.is_open() || t.status == Status::Limit {
            return self.compact_later(id, true);
        }
        if !t.session_started {
            return Err(Reason::RequestGone.into());
        }
        let turns = self.db().turns(id)?;
        if !self.untold(&t, &turns).is_empty() {
            // What it does not remember goes with the next message: only then is it all there.
            return self.compact_later(id, true);
        }
        self.begin_compacting(&t)
    }

    fn compact_later(&self, id: &str, wanted: bool) -> Res<()> {
        if self.db().set_compacts_next(id, wanted)? {
            self.tasks_changed();
        }
        Ok(())
    }

    /// Near how many tokens this conversation is summed up by itself, from its next turn on.
    pub fn set_compact_at(&self, id: &str, tokens: u64) -> Res<()> {
        self.db().set_compact_at(id, tokens)?;
        self.tasks_changed();
        Ok(())
    }

    /// Out of any turn: what the task waits for stays as it was. With `step` taken.
    pub(super) fn begin_compacting(&self, t: &Task) -> Res<()> {
        let one = Compaction {
            id: Uuid::new_v4().to_string(),
            task: t.id.clone(),
            place: self.last_turn(&t.id)?.id,
            ai: t.ai,
            asked_at: now(),
            ..Default::default()
        };
        // Two at once in the same conversation would write over each other.
        self.leave_all(|x| x.id == t.id)?;
        let run = self.run(&one.id);
        let failed = |e: std::io::Error| Reason::TaskNotPrepared.with(e);
        fs::create_dir_all(run.folder()).map_err(failed)?;
        fs::write(run.instruction(), "").map_err(failed)?;
        self.db().create_compaction(&one)?;
        let begun = self.launch(t, &run, true).and_then(|(pid, started_at)| {
            let saved = self.db().set_compaction_process(&one.id, pid, started_at);
            if saved.is_err() {
                // Nobody could watch it nor stop it later.
                ai::stop(pid, started_at);
            }
            saved
        });
        if begun.is_err() {
            self.db().forget_compaction(&one.id)?;
            let _ = fs::remove_dir_all(run.folder());
        }
        self.tasks_changed();
        self.conversation_changed(&t.id);
        begun
    }

    /// What each of them said since the last round. With `step` taken.
    pub(super) fn check_compactions(&self) -> Res<()> {
        let open = self.db().open_compactions()?;
        for one in &open {
            self.guard(&format!("summing up {}", one.task), || self.check_compaction(one));
        }
        Ok(())
    }

    fn check_compaction(&self, one: &Compaction) -> Res<()> {
        let t = self.db().task(&one.task)?;
        // Checked before reading: otherwise an ending written in between is lost.
        let live = ai::is_alive(one.pid, one.started_at);
        let finish = self.progress(&t, &one.id)?.finish;
        if live {
            return Ok(());
        }
        if let Some(f) = &finish {
            self.learn_session(one.ai, f)?;
            super::watch::ran_out(f).map(|limit| self.spent(one.ai, limit)).transpose()?;
        }
        self.end_compacting(&t, one)
    }

    fn end_compacting(&self, t: &Task, one: &Compaction) -> Res<()> {
        let _ = fs::write(self.run(&one.id).done(), "");
        self.db().close_compaction(&one.id)?;
        self.forget_reader(&t.id);
        self.conversation_changed(&t.id);
        self.tasks_changed();
        Ok(())
    }

    /// Its AI keeps the conversation as it was. With `step` taken.
    pub(super) fn stop_compacting(&self, id: &str) -> Res<()> {
        let open = self.db().open_compactions()?;
        for one in open.iter().filter(|c| c.task == id) {
            ai::stop(one.pid, one.started_at);
            let t = self.db().task(id)?;
            self.end_compacting(&t, one)?;
        }
        Ok(())
    }

    /// Lacrax is closing for good.
    pub(super) fn stop_all_compacting(&self) -> Res<()> {
        let open = self.db().open_compactions()?;
        for one in &open {
            self.guard(&format!("summing up {}", one.task), || self.stop_compacting(&one.task));
        }
        Ok(())
    }

    /// One line in the conversation: it is doing it, it did it, or it could not.
    pub(super) fn told_compaction(&self, t: &Task, one: &Compaction) -> Message {
        let (told, finish) = self.with_reader(t, &one.id, |l| {
            l.read(&self.run(&one.id).events());
            let told = l.messages.iter().rfind(|m| m.kind == MessageKind::Compacted);
            (told.cloned(), l.finish.clone())
        });
        // It has not said yet that it began, or it never got to.
        let mut m = told.unwrap_or_else(|| Message { live: true, ..Default::default() });
        if let Some(f) = finish.filter(|_| m.live) {
            (m.live, m.error, m.text) = (false, true, f.text);
        }
        (m.unfinished, m.live) = (m.live && one.closed, m.live && !one.closed);
        if m.asked_at == 0 {
            m.asked_at = one.asked_at;
        }
        Message { kind: MessageKind::Compacted, between_turns: true, ..m }
    }
}
