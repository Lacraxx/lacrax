//! What an AI writes when the person presses its button.

use super::Backend;
use crate::{
    ai::Ai,
    common::{Reason, Res},
    engine::ToAvoid,
};
use tauri::async_runtime::spawn_blocking;

/// Nothing: the person stopped it. On a thread of its own, since the window goes on asking.
#[tauri::command]
pub(crate) async fn propose_to_avoid(
    engine: Backend<'_>,
    task: String,
    ai: Ai,
    model: String,
    language: String,
) -> Res<Option<Vec<ToAvoid>>> {
    let engine = engine.inner().clone();
    spawn_blocking(move || engine.propose_to_avoid(&task, ai, &model, &language))
        .await
        .map_err(|e| Reason::Unexpected.with(e))?
}

#[tauri::command(async)]
pub(crate) fn stop_to_avoid(engine: Backend, task: String) {
    engine.stop_to_avoid(&task);
}
