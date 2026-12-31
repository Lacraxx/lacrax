//! What opens out of Lacrax: an editor, a folder, a page or a notice.

use super::Backend;
use crate::{
    common::{Reason, Res, no_window},
    desktop::{notices, window},
    engine::Engine,
};
use std::{path::Path, process::Command};
use tauri::{AppHandle, Emitter};
use tauri_plugin_opener::OpenerExt;

#[tauri::command(async)]
pub(crate) fn open_editor(engine: Backend, task: String) -> Res<()> {
    let t = engine.db().task(&task)?;
    open_in_editor(&engine, &engine.own_folder(&t).to_string_lossy())
}

/// Where a chat leaves the files that it writes.
#[tauri::command(async)]
pub(crate) fn open_folder(app: AppHandle, engine: Backend, task: String) -> Res<()> {
    let t = engine.db().task(&task)?;
    open_in_the_system(&app, engine.own_folder(&t).to_string_lossy().into_owned())
}

/// The folder of a project.
#[tauri::command(async)]
pub(crate) fn open_project(engine: Backend, project: String) -> Res<()> {
    let folder = engine.db().project(&project)?.path;
    open_in_editor(&engine, &folder)
}

/// The same, where the system shows it.
#[tauri::command(async)]
pub(crate) fn open_project_folder(app: AppHandle, engine: Backend, project: String) -> Res<()> {
    let folder = engine.db().project(&project)?.path;
    open_in_the_system(&app, folder)
}

/// One file of an agent, for the person to change it by hand.
#[tauri::command(async)]
pub(crate) fn open_agent_file(engine: Backend, agent: String, file: String) -> Res<()> {
    let file = engine.agent_file(&agent, &file)?;
    open_in_editor(&engine, &file.to_string_lossy())
}

/// Only of those that the page of the project shows.
#[tauri::command(async)]
pub(crate) fn open_project_file(engine: Backend, project: String, file: String) -> Res<()> {
    let is_shown = engine.project_page(&project)?.pieces.iter().any(|p| p.file == file);
    if !is_shown {
        return Err(Reason::FileUnreadable.with(file));
    }
    let folder = engine.db().project(&project)?.path;
    open_in_editor(&engine, &Path::new(&folder).join(file).to_string_lossy())
}

/// A folder, or one file.
fn open_in_editor(engine: &Engine, path: &str) -> Res<()> {
    let (program, name) = match engine.db().settings().editor.as_str() {
        "cursor" => ("cursor.cmd", "Cursor"),
        _ => ("code.cmd", "VS Code"),
    };
    let opened = no_window(&mut Command::new(program)).arg(path).spawn();
    opened.map(drop).map_err(|_| Reason::EditorMissing.with(name))
}

fn open_in_the_system(app: &AppHandle, folder: String) -> Res<()> {
    app.opener().open_path(folder, None::<&str>).map_err(|e| Reason::LinkFailed.with(e))
}

#[tauri::command(async)]
pub(crate) fn open_link(app: AppHandle, url: String) -> Res<()> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err(Reason::LinkInvalid.into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| Reason::LinkFailed.with(e))
}

/// A Windows notice, already written by the window. A click on it opens its task, if it has one.
#[tauri::command(async)]
pub(crate) fn notify(
    app: AppHandle,
    task: String,
    project: String,
    title: String,
    body: String,
) -> Res<()> {
    let (handle, open) = (app.clone(), task.clone());
    let on_click = move || {
        window::bring_to_front(&handle);
        if !open.is_empty() {
            let _ = handle.emit("open-task", &open);
        }
    };
    notices::show(&app.config().identifier, [&task, &project, &title, &body], on_click)
        .map_err(|e| Reason::NoticeFailed.with(e))
}
