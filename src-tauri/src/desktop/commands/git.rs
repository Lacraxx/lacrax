//! Whether Git is on this PC, and bringing it.

use super::Backend;
use crate::{
    common::{Reason, Res, winget},
    git,
};
use serde::Serialize;
use tauri::async_runtime::spawn_blocking;

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub(crate) struct GitInfo {
    /// Empty: it is not here.
    version: String,
    /// What would bring it, as it is written in a terminal. Nothing: Lacrax cannot.
    installs: Option<String>,
}

#[tauri::command(async)]
pub(crate) fn git_info() -> GitInfo {
    let version = git::version().unwrap_or_default();
    GitInfo { version, installs: winget::locate().map(|_| winget::line(git::PACKAGE)) }
}

/// It lasts as long as its installer.
#[tauri::command]
pub(crate) async fn install_git(engine: Backend<'_>) -> Res<()> {
    let engine = engine.inner().clone();
    spawn_blocking(move || engine.install_git()).await.map_err(|e| Reason::Unexpected.with(e))?
}

#[tauri::command(async)]
pub(crate) fn stop_installing_git(engine: Backend) {
    engine.stop_installing_git();
}
