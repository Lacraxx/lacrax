//! What a task did, for the person to read it and to say something of it.

use super::Backend;
use crate::{common::Res, engine::TaskReview, git};

#[tauri::command(async)]
pub(crate) fn list_changes(engine: Backend, task: String) -> Res<Vec<git::FileChange>> {
    engine.work(&task, |work, own| work.named_changes(own))
}

#[tauri::command(async)]
pub(crate) fn file_diff(engine: Backend, task: String, path: String) -> Res<Vec<git::DiffLine>> {
    engine.work(&task, |work, own| work.diff(&own.base, &path))
}

#[tauri::command(async)]
pub(crate) fn list_files(engine: Backend, task: String) -> Res<Vec<String>> {
    engine.work(&task, |work, _| work.files())
}

#[tauri::command(async)]
pub(crate) fn read_file(engine: Backend, task: String, path: String) -> Res<String> {
    engine.work(&task, |work, _| work.read(&path))
}

/// What the person has seen of its changes, and what they say of them.
#[tauri::command(async)]
pub(crate) fn task_review(engine: Backend, task: String) -> Res<TaskReview> {
    engine.review(&task)
}

#[tauri::command(async)]
pub(crate) fn see_file(
    engine: Backend,
    task: String,
    path: String,
    version: String,
    on: bool,
) -> Res<()> {
    engine.see_file(&task, &path, &version, on)
}

#[tauri::command(async)]
pub(crate) fn add_comment(
    engine: Backend,
    task: String,
    path: String,
    line: u32,
    code: String,
    words: String,
) -> Res<()> {
    engine.comment(&task, &path, line, &code, &words)
}

#[tauri::command(async)]
pub(crate) fn rewrite_comment(
    engine: Backend,
    task: String,
    comment: String,
    words: String,
) -> Res<()> {
    engine.rewrite_comment(&task, &comment, &words)
}

#[tauri::command(async)]
pub(crate) fn forget_comments(engine: Backend, task: String, comments: Vec<String>) -> Res<()> {
    engine.forget_comments(&task, &comments)
}
