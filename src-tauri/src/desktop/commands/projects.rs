//! What the person does with a project.

use super::Backend;
use crate::{common::Res, db::Project, engine::ProjectPage};
use std::path::Path;

#[tauri::command(async)]
pub(crate) fn add_project(engine: Backend, path: String) -> Res<Project> {
    let project = engine.add_project(Path::new(&path))?;
    let (engine, id) = (engine.inner().clone(), project.id.clone());
    std::thread::spawn(move || engine.look_ahead(&id));
    Ok(project)
}

#[tauri::command(async)]
pub(crate) fn remove_project(engine: Backend, project: String) -> Res<()> {
    engine.remove_project(&project)
}

#[tauri::command(async)]
pub(crate) fn rename_project(engine: Backend, project: String, name: String) -> Res<()> {
    engine.rename_project(&project, &name)
}

#[tauri::command(async)]
pub(crate) fn project_page(engine: Backend, project: String) -> Res<ProjectPage> {
    engine.project_page(&project)
}

#[tauri::command(async)]
pub(crate) fn project_files(engine: Backend, project: String) -> Res<Vec<String>> {
    engine.project_files(&project)
}

#[tauri::command(async)]
pub(crate) fn revoke_command(engine: Backend, project: String, command: String) -> Res<()> {
    engine.db().revoke(&project, &command)
}
