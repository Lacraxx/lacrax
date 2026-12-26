//! What the window asks of Lacrax itself: its state, its settings, its icon and its versions.

use super::Backend;
use crate::{
    StartupProblem,
    common::Res,
    db::{Key, Pinnable, Settings},
    desktop::{
        closing, diagnosis, menu,
        tray::{self, TrayLine, TrayWords},
        update::{self, Back, FoundUpdate},
        window,
    },
    engine::{AppState, Engine},
};
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};

#[tauri::command(async)]
pub(crate) fn load_state(app: AppHandle) -> Res<AppState> {
    match app.try_state::<Arc<Engine>>() {
        Some(engine) => engine.load_state(),
        None => Err(app.state::<StartupProblem>().0.clone()),
    }
}

#[tauri::command(async)]
pub(crate) fn diagnosis(app: AppHandle) -> String {
    let engine = app.try_state::<Arc<Engine>>();
    let trouble = app.try_state::<StartupProblem>();
    diagnosis::write(engine.as_ref().map(|e| e.as_ref()), trouble.as_ref().map(|t| &t.0))
}

#[tauri::command(async)]
pub(crate) fn save_settings(engine: Backend, settings: Settings) -> Res<()> {
    engine.db().set_data(Key::Settings, &settings)
}

/// At the top of its part of the sidebar, or where it was.
#[tauri::command(async)]
pub(crate) fn pin(engine: Backend, what: Pinnable, id: String, on: bool) -> Res<()> {
    engine.pin(what, &id, on)
}

#[tauri::command]
pub(crate) async fn check_update(
    app: AppHandle,
    found: State<'_, FoundUpdate>,
) -> Res<Option<String>> {
    update::check(&app, &found).await
}

#[tauri::command]
pub(crate) async fn download_update(found: State<'_, FoundUpdate>) -> Res<()> {
    update::download(&found).await
}

/// `task` is the one that is open: it will be there again when Lacrax comes back.
#[tauri::command(async)]
pub(crate) fn install_update(app: AppHandle, found: State<FoundUpdate>, task: String) -> Res<()> {
    update::install(&app, &found, task, Back::Open)
}

#[tauri::command(async)]
pub(crate) fn dismiss_news(engine: Backend) -> Res<()> {
    engine.db().set_data(Key::News, &())
}

/// Without its icon there would be no way back to a window that is closed.
#[tauri::command(async)]
pub(crate) fn update_tray(app: AppHandle, words: TrayWords) {
    if tray::show(&app, words).is_err() && !tray::is_there(&app) {
        window::show_if_hidden(&app);
    }
}

/// What the menu next to the clock says. Nothing until the window has written it.
#[tauri::command(async)]
pub(crate) fn tray_words(app: AppHandle) -> Option<TrayWords> {
    tray::words(&app)
}

/// The menu is painted, and measures this.
#[tauri::command]
pub(crate) fn fit_tray_menu(app: AppHandle, height: f64) {
    menu::fit(&app, height);
}

#[tauri::command]
pub(crate) fn close_tray_menu(app: AppHandle) {
    menu::close(&app);
}

/// A line of the menu next to the clock.
#[tauri::command]
pub(crate) fn press_tray(app: AppHandle, line: TrayLine) {
    // Before the menu goes: the window that comes next takes its place in front.
    tray::press(&app, line);
    menu::close(&app);
}

/// Closes the window and nothing else, whatever the settings say.
#[tauri::command(async)]
pub(crate) fn stay_open(app: AppHandle) {
    closing::stay(&app);
}

/// The agents stop, and Lacrax closes.
#[tauri::command(async)]
pub(crate) fn quit(app: AppHandle) {
    closing::quit(&app);
}
