//! What the window asks of each AI: its program, its account and its models.

use super::Backend;
use crate::{
    ai::Ai,
    common::{Problem, Reason, Res, winget},
    db::ModelRecord,
};
use serde::Serialize;
use tauri::async_runtime::spawn_blocking;

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub(crate) struct ProgramInfo {
    path: String,
    version: String,
    /// How many days ago it brought this version, when that is up to it and not to its app.
    days: Option<u32>,
    error: Option<Problem>,
    /// What would bring it here, as it is written in a terminal. Nothing: Lacrax cannot.
    installs: Option<String>,
}

#[tauri::command(async)]
pub(crate) fn program_info(engine: Backend, ai: Ai) -> ProgramInfo {
    let found = engine.program(ai).and_then(|p| Ok((ai.version(&p)?, p)));
    let installs = winget::locate().map(|_| winget::line(ai.package()));
    match found {
        Ok((version, p)) => ProgramInfo {
            path: p.display().to_string(),
            version,
            days: ai.age(&p),
            error: None,
            installs,
        },
        Err(error) => ProgramInfo {
            path: String::new(),
            version: String::new(),
            days: None,
            error: Some(error),
            installs,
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

/// It lasts as long as its installer. On a thread of its own, since the window goes on asking.
#[tauri::command]
pub(crate) async fn install_program(engine: Backend<'_>, ai: Ai) -> Res<bool> {
    let engine = engine.inner().clone();
    spawn_blocking(move || engine.install_program(ai))
        .await
        .map_err(|e| Reason::Unexpected.with(e))?
}

#[tauri::command(async)]
pub(crate) fn stop_installing(engine: Backend, ai: Ai) {
    engine.stop_installing(ai);
}

/// The same: it lasts as long as the window where the person signs in.
#[tauri::command]
pub(crate) async fn sign_in(engine: Backend<'_>, ai: Ai) -> Res<bool> {
    let engine = engine.inner().clone();
    spawn_blocking(move || engine.sign_in(ai)).await.map_err(|e| Reason::Unexpected.with(e))?
}

#[tauri::command(async)]
pub(crate) fn model_records(engine: Backend) -> Res<Vec<ModelRecord>> {
    engine.db().model_records()
}
