//! An AI that only answers: how it is asked, and what it said. The person decides what comes of it.

use super::{Engine, watch::ending};
use crate::{
    ai::{Ai, EventReader, Launch, Run},
    common::{Reason, Res},
};
use serde::de::DeserializeOwned;
use std::fs;

/// Models dress their answer up now and then, in a block of code. Nothing: it cannot be read.
pub(super) fn object_in<T: DeserializeOwned>(text: &str) -> Option<T> {
    let (from, to) = (text.find('{')?, text.rfind('}')?);
    serde_json::from_str(text.get(from..=to)?).ok()
}

impl Engine {
    /// It has no tools, nor a conversation to go back to: all it knows goes in `words`.
    pub(super) fn ask_only(
        &self,
        run: &Run,
        ai: Ai,
        model: &str,
        rules: &str,
        words: &str,
    ) -> Res<(u32, u64)> {
        let program = self.program(ai)?;
        let opened = fs::create_dir_all(run.folder())
            .and_then(|()| fs::write(run.instruction(), words))
            .map_err(|e| Reason::PromptNotSaved.with(e))
            .and_then(|()| {
                let launch = Launch {
                    run,
                    folder: &self.home,
                    session: "",
                    is_new: true,
                    forks_at: "",
                    model,
                    effort: "",
                    permissions: "default",
                    seconds: 60,
                    rules,
                    plugin: None,
                    reads: &[],
                    keys: &[],
                    only_answers: true,
                    compact_at: 0,
                    compacts: false,
                };
                ai.launch(&program, &self.program, &launch)
            });
        // What it was shown is not left there.
        opened.inspect_err(|_| drop(fs::remove_dir_all(run.folder())))
    }

    /// Once it has ended: what it answered, or why it did not.
    pub(super) fn heard(&self, run: &Run, ai: Ai) -> Res<String> {
        let mut reader = EventReader::new(ai, "");
        reader.read(&run.events());
        self.learn_limits(ai, reader.new_limits())?;
        if let Some(finish) = &reader.finish {
            self.learn_session(ai, finish)?;
        }
        ending(ai, run, reader.finish.as_ref(), reader.initialized)
    }
}
