//! Conversations with no project, what each one is called and how one goes away for good.

use super::Engine;
use crate::{
    common::{Reason, Res, truncate_text},
    git,
};
use std::{fs, path::PathBuf};

const LONGEST: usize = 90;
/// To name a conversation, how it begins is enough.
const ENOUGH: usize = 2000;
/// In letters: a chat that begins with so little may have only a greeting.
const LITTLE: usize = 30;

pub(super) fn clean(title: &str) -> String {
    let words = title.split_whitespace().collect::<Vec<_>>().join(" ");
    truncate_text(words.trim_matches(['"', '“', '”', '«', '»', '`']), LONGEST)
}

impl Engine {
    /// Empty and out of any repository: a chat sees nothing of the person until they show it.
    pub(super) fn chat_folder(&self, id: &str) -> PathBuf {
        self.home.join("chats").join(id)
    }

    /// Its AI names it, once there is a subject. Until then it stays as it was, without a name.
    pub fn name(&self, id: &str) {
        self.guard("naming a conversation", || {
            let (t, turns) = {
                let db = self.db();
                if !db.wants_title(id)? {
                    return Ok(());
                }
                (db.task(id)?, db.turns(id)?)
            };
            let said: Vec<_> = turns.iter().map(|turn| turn.instruction.as_str()).collect();
            let said = truncate_text(&said.join("\n\n"), ENOUGH);
            // Its title is another one once more is said, unless the person gave it theirs.
            let is_little = turns.len() == 1 && said.chars().count() <= LITTLE;
            let is_early = t.is_chat() && is_little && t.ai.titles_greetings();
            let asked = self.profile(t.ai).and_then(|p| t.ai.title(&p, &self.home, &said));
            // If it cannot, nobody has to do anything: what was asked for is a name too.
            let title = match asked {
                Ok(None) => return Ok(()),
                Ok(Some(title)) => clean(&title),
                Err(_) => String::new(),
            };
            let title = if title.is_empty() { &t.title } else { &title };
            if self.db().name_task(id, title, is_early)? {
                self.tasks_changed();
            }
            Ok(())
        });
    }

    pub fn rename(&self, id: &str, title: &str) -> Res<()> {
        let title = clean(title);
        if !title.is_empty() {
            self.db().rename_task(id, &title)?;
            self.tasks_changed();
        }
        Ok(())
    }

    /// All that Lacrax keeps of a conversation. What was done in a project stays in its folder.
    pub fn delete(&self, id: &str) -> Res<()> {
        let gone = self.gone().map_err(|e| Reason::TaskNotDeleted.with(e))?;
        {
            let _folders = self.lock_folders();
            let _step = self.lock_step();
            // Read with the locks taken: somebody may have gone on with it.
            let t = self.db().task(id)?;
            if t.status.is_open() {
                return Err(Reason::TaskOpen.into());
            }
            self.stop_compacting(id)?;
            self.drop_checks(id)?;
            // Nobody could stop it later.
            self.stop_running_of(id)?;
            let turns = self.db().every_turn(id)?;
            let summed = self.db().compactions(id)?;
            // First what is on disk: if Lacrax closes right here, it can be deleted again.
            if t.is_chat() {
                self.throw(&self.chat_folder(id), &gone)?;
            }
            let folder = self.own_folder(&t);
            if self.is_in_copy(&t) {
                self.take_away(id)?;
            }
            let checked = self.db().check_runs(id)?;
            let runs = turns.iter().map(|x| &x.id).chain(summed.iter().map(|c| &c.id));
            for run in runs.chain(checked.iter().map(|r| &r.id)) {
                self.throw(self.run(run).folder(), &gone)?;
            }
            let _ = fs::remove_dir_all(self.crew_folder(id));
            if !t.is_chat() {
                // Of a project that is not there any more, there is nothing to take away.
                let _ = git::forget_all(&folder, id);
            }
            self.db().delete_task(id)?;
            self.readers().tasks.remove(id);
        }
        self.tasks_changed();
        self.settled(id);
        self.empty(&gone);
        Ok(())
    }
}
