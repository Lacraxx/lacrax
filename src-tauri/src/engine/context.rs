//! How full the conversation of a task is, for its AI.

use super::{Engine, compact::runs_of};
use crate::{
    ai::{AiKind, Context, Kept},
    common::Res,
    db::Task,
};
use std::path::Path;

impl Engine {
    /// By what its AI said as it worked. If `whole`, also what fills it: that takes a second.
    pub fn context(&self, id: &str, whole: bool) -> Res<Option<Context>> {
        let (t, turns, compactions, settings) = {
            let db = self.db();
            (db.task(id)?, db.turns(id)?, db.compactions(id)?, db.settings())
        };
        // Nobody said anything in it yet, or nobody can go on with it.
        if turns.is_empty() || !(t.session_started || t.status.is_open()) {
            return Ok(None);
        }
        let (mut used, mut most) = (None, 0);
        // What another one said of it was of its own conversation.
        let all = turns.iter().flat_map(|x| runs_of(x, &compactions));
        let runs: Vec<_> = all.filter(|(_, ai)| *ai == t.ai).map(|(run, _)| run).collect();
        for run in runs.iter().rev() {
            let said = self.with_reader(&t, run, |l| {
                l.read(&self.run(run).events());
                (l.used, l.most)
            });
            (used, most) = (used.or(said.0), if most == 0 { said.1 } else { most });
            if used.is_some() && most > 0 {
                break;
            }
        }
        let used = used.unwrap_or(0);
        let compact_at = if t.compact_at > 0 { t.compact_at } else { settings.compact_at };
        let is_at_work = t.status.is_open() || t.is_compacting;
        let own = self.readers().limits.get(&t.model).copied();
        let limit = match compact_at {
            0 => own.unwrap_or(0),
            chosen => chosen,
        };
        // It never goes over what its model takes, and Codex says nothing else.
        let limit = if limit == 0 || most > 0 && limit > most { most } else { limit };
        let known = Context { used, limit, most, parts: Vec::new() };
        // At work, how much there is left after summing it up is said in a moment.
        let is_missing = used == 0 && !is_at_work
            || compact_at == 0 && t.ai.kind == AiKind::Claude && own.is_none();
        if !whole && !is_missing {
            return Ok(Some(known));
        }
        let last = runs.last().copied().unwrap_or_default();
        // One that cannot say it leaves what is known, which is enough to go on.
        let asked = self.ask_context(&t, last, compact_at).ok().flatten();
        if compact_at == 0 {
            let limit = asked.as_ref().map_or(own.unwrap_or(0), |c| c.limit);
            self.readers().limits.insert(t.model.clone(), limit);
        }
        let Some(asked) = asked else { return Ok(Some(known)) };
        if used == 0 && !is_at_work {
            self.with_reader(&t, last, |l| l.used = Some(asked.used));
        }
        Ok(Some(Context { most, ..asked }))
    }

    /// Its AI, which does not go on with it. With no lock taken: it takes a second or two.
    fn ask_context(&self, t: &Task, last: &str, compact_at: u64) -> Res<Option<Context>> {
        let rules = self.run(last).rules();
        t.ai.context(
            &self.profile(t.ai)?,
            &Kept {
                folder: Path::new(&t.folder),
                session: if t.session_started { &t.session } else { "" },
                forks_at: &t.forks_at,
                model: &t.model,
                compact_at,
                rules: rules.exists().then_some(&rules),
            },
        )
    }
}
