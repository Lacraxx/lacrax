//! What the person writes to a Codex at work.

use crate::{
    ai::{Run, said},
    codex::server::Input,
    common::lock,
};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

/// One more message of the person, in the middle of a turn.
pub(super) fn steer(id: &str, thread: &Value, turn: &Value, text: &str) -> Value {
    json!({"id": id, "method": "turn/steer", "params": {
        "threadId": thread, "expectedTurnId": turn,
        "input": [{"type": "text", "text": text, "text_elements": []}]}})
}

/// What the person writes meanwhile, on its way to Codex.
#[derive(Clone, Default)]
pub(super) struct Midway(Arc<Mutex<Told>>);

#[derive(Default)]
struct Told {
    is_over: bool,
    /// Those that Codex has not said yet whether it takes.
    asked: HashSet<String>,
}

impl Midway {
    pub(super) fn listen(&self, run: &Run, input: &Input, thread: &Value, turn: &Value) {
        let (told, run, input) = (self.0.clone(), run.clone(), input.clone());
        let (thread, turn) = (thread.clone(), turn.clone());
        thread::spawn(move || {
            loop {
                {
                    let mut told = lock(&told);
                    if told.is_over {
                        return;
                    }
                    for (id, text) in said::take(&run) {
                        input.say(&steer(&id, &thread, &turn, &text));
                        told.asked.insert(id);
                    }
                }
                thread::sleep(Duration::from_millis(300));
            }
        });
    }

    pub(super) fn on_answer(&self, run: &Run, m: &Value) {
        let id = m["id"].as_str().unwrap_or_default();
        if lock(&self.0).asked.remove(id) && m["error"].is_object() {
            said::give_back(run, id);
        }
    }

    /// Without an answer, nobody read them.
    pub(super) fn end(&self, run: &Run) {
        let mut told = lock(&self.0);
        told.is_over = true;
        told.asked.drain().for_each(|id| said::give_back(run, &id));
    }
}
