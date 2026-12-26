//! What the person writes to a Codex at work.

use crate::{
    ai::{Run, pipe::Input, said},
    codex::server::words,
    common::{as_text, lock},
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
        "input": [words(text)]}})
}

/// What the person writes meanwhile, on its way to Codex.
#[derive(Clone)]
pub(super) struct Midway {
    run: Run,
    told: Arc<Mutex<Told>>,
}

#[derive(Default)]
struct Told {
    is_over: bool,
    /// Those that Codex has not said yet whether it takes.
    asked: HashSet<String>,
}

impl Midway {
    pub(super) fn new(run: &Run) -> Self {
        Self { run: run.clone(), told: Arc::default() }
    }

    pub(super) fn listen(&self, input: &Input, thread: &Value, turn: &Value) {
        let (own, input) = (self.clone(), input.clone());
        let (thread, turn) = (thread.clone(), turn.clone());
        thread::spawn(move || {
            loop {
                {
                    let mut told = lock(&own.told);
                    if told.is_over {
                        return;
                    }
                    for (id, text) in said::take(&own.run) {
                        input.say(&steer(&id, &thread, &turn, &text));
                        told.asked.insert(id);
                    }
                }
                thread::sleep(Duration::from_millis(300));
            }
        });
    }

    pub(super) fn on_answer(&self, m: &Value) {
        let id = as_text(&m["id"]);
        if lock(&self.told).asked.remove(id) && m["error"].is_object() {
            said::give_back(&self.run, id);
        }
    }

    /// Without an answer, nobody read them.
    pub(super) fn end(&self) {
        let mut told = lock(&self.told);
        told.is_over = true;
        told.asked.drain().for_each(|id| said::give_back(&self.run, &id));
    }
}
