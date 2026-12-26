//! What the window asks of each AI: its program, its account and its models.

use super::Backend;
use crate::{
    ai::Ai,
    common::{Problem, Res},
    db::ModelRecord,
};
use serde::Serialize;

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub(crate) struct ProgramInfo {
    path: String,
    version: String,
    /// How many days ago it brought this version, when that is up to it and not to its app.
    days: Option<u32>,
    error: Option<Problem>,
}

#[tauri::command(async)]
pub(crate) fn program_info(engine: Backend, ai: Ai) -> ProgramInfo {
    let found = engine.program(ai).and_then(|p| Ok((ai.version(&p)?, p)));
    match found {
        Ok((version, p)) => {
            ProgramInfo { path: p.display().to_string(), version, days: ai.age(&p), error: None }
        }
        Err(error) => ProgramInfo {
            path: String::new(),
            version: String::new(),
            days: None,
            error: Some(error),
        },
    }
}

#[tauri::command(async)]
pub(crate) fn refresh_account(engine: Backend, ai: Ai) -> Res<()> {
    engine.refresh_account(ai)
}

#[tauri::command(async)]
pub(crate) fn update_program(engine: Backend, ai: Ai) -> Res<()> {
    engine.update_program(ai)
}

#[tauri::command(async)]
pub(crate) fn sign_in(engine: Backend, ai: Ai) -> Res<()> {
    engine.sign_in(ai)
}

#[tauri::command(async)]
pub(crate) fn model_records(engine: Backend) -> Res<Vec<ModelRecord>> {
    engine.db().model_records()
}
