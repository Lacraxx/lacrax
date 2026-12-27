//! What an AI writes in a box, when the person presses its button.

use super::Backend;
use crate::{
    ai::Ai,
    common::{Reason, Res},
    engine::{Words, WordsFor},
};
use tauri::async_runtime::spawn_blocking;

/// Nothing: the person stopped it. On a thread of its own, since the window goes on asking.
#[tauri::command]
pub(crate) async fn propose_words(
    engine: Backend<'_>,
    task: String,
    what: WordsFor,
    ai: Ai,
    model: String,
    language: String,
) -> Res<Option<Words>> {
    let engine = engine.inner().clone();
    spawn_blocking(move || engine.propose_words(&task, what, ai, &model, &language))
        .await
        .map_err(|e| Reason::Unexpected.with(e))?
}

#[tauri::command(async)]
pub(crate) fn stop_words(engine: Backend, task: String, what: WordsFor) {
    engine.stop_words(&task, what);
}
