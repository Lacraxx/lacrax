//! How a project is checked, and how the work of a task came out.

use super::Backend;
use crate::{
    ai::Ai,
    common::Res,
    db::Check,
    engine::{ProjectChecks, TaskChecks},
};

#[tauri::command(async)]
pub(crate) fn project_checks(engine: Backend, project: String) -> Res<ProjectChecks> {
    engine.project_checks(&project)
}

/// An AI looks at the project and proposes. `asked` is what the person wants to change.
#[tauri::command(async)]
pub(crate) fn propose_checks(
    engine: Backend,
    project: String,
    ai: Ai,
    model: String,
    asked: String,
    language: String,
) -> Res<()> {
    engine.propose_checks(&project, ai, &model, &asked, &language)
}

#[tauri::command(async)]
pub(crate) fn stop_proposing(engine: Backend, project: String) -> Res<()> {
    engine.stop_proposing(&project)
}

/// All of them, as the person had them in front.
#[tauri::command(async)]
pub(crate) fn save_checks(engine: Backend, project: String, checks: Vec<Check>) -> Res<()> {
    engine.save_checks(&project, checks)
}

#[tauri::command(async)]
pub(crate) fn discard_checks(engine: Backend, project: String) -> Res<()> {
    engine.discard_checks(&project)
}

#[tauri::command(async)]
pub(crate) fn check_alone(engine: Backend, project: String, on: bool) -> Res<()> {
    engine.check_alone(&project, on)
}

#[tauri::command(async)]
pub(crate) fn task_checks(engine: Backend, task: String) -> Res<TaskChecks> {
    engine.task_checks(&task)
}

#[tauri::command(async)]
pub(crate) fn check_task(engine: Backend, task: String, commands: Vec<String>) -> Res<()> {
    engine.check_task(&task, &commands)
}

#[tauri::command(async)]
pub(crate) fn stop_checks(engine: Backend, task: String) -> Res<()> {
    engine.stop_checks(&task)
}

#[tauri::command(async)]
pub(crate) fn check_output(engine: Backend, task: String, command: String) -> Res<String> {
    engine.check_output(&task, &command)
}
