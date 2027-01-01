//! What the person asks of a task, or of a chat.

use super::Backend;
use crate::{
    ai::{Context, Message},
    common::Res,
    db::Task,
    engine::{self, ImageAttachment, Looked, Prompt, RewindCheck, Said},
};
use std::{path::PathBuf, thread};
use tauri::{AppHandle, Emitter};

/// What the person chose in their folders, or dropped on the window.
#[tauri::command(async)]
pub(crate) fn look_at(paths: Vec<PathBuf>) -> Res<Looked> {
    engine::look_at(&paths)
}

#[tauri::command(async)]
pub(crate) fn save_task(engine: Backend, project: String, prompt: Prompt) -> Res<()> {
    engine.save_task(&project, &prompt)
}

#[tauri::command(async)]
pub(crate) fn forget_saved(app: AppHandle, engine: Backend, saved: String) -> Res<()> {
    engine.db().forget_saved(&saved)?;
    let _ = app.emit("tasks", ());
    Ok(())
}

#[tauri::command(async)]
pub(crate) fn create_task(engine: Backend, project: String, prompt: Prompt) -> Res<Task> {
    let task = engine.create(&project, prompt)?;
    name(&engine, &task.id);
    Ok(task)
}

/// Apart: its AI takes a couple of seconds, and nobody waits for a title.
fn name(engine: &Backend, task: &str) {
    let (engine, task) = (engine.inner().clone(), task.to_owned());
    thread::spawn(move || engine.name(&task));
}

#[tauri::command(async)]
pub(crate) fn rename_task(engine: Backend, task: String, title: String) -> Res<()> {
    engine.rename(&task, &title)
}

#[tauri::command(async)]
pub(crate) fn delete_task(engine: Backend, task: String) -> Res<()> {
    engine.delete(&task)
}

#[tauri::command(async)]
pub(crate) fn send_message(
    engine: Backend,
    task: String,
    prompt: Prompt,
    at_work: bool,
) -> Res<()> {
    if at_work { engine.send_at_work(&task, prompt) } else { engine.send(&task, prompt) }?;
    // A greeting said nothing to name it by.
    name(&engine, &task);
    Ok(())
}

/// What its agent has not read yet, for the person to write it again.
#[tauri::command(async)]
pub(crate) fn take_back(engine: Backend, task: String, said: String) -> Res<Option<Said>> {
    engine.take_back(&task, &said)
}

#[tauri::command(async)]
pub(crate) fn check_rewind(engine: Backend, task: String, turn: String) -> Res<RewindCheck> {
    engine.check_rewind(&task, &turn)
}

/// The message that it went back to, for the person to write it again.
#[tauri::command(async)]
pub(crate) fn rewind_task(engine: Backend, task: String, turn: String) -> Res<Said> {
    engine.rewind(&task, &turn)
}

#[tauri::command(async)]
pub(crate) fn recover_aside(engine: Backend, task: String, aside: String) -> Res<()> {
    engine.recover(&task, &aside)
}

#[tauri::command(async)]
pub(crate) fn see_task(engine: Backend, task: String) -> Res<()> {
    engine.see(&task)
}

#[tauri::command(async)]
pub(crate) fn answer_permission(
    engine: Backend,
    task: String,
    request: String,
    allow: bool,
    message: Option<String>,
    always: bool,
) -> Res<()> {
    engine.answer(&task, &request, allow, message.as_deref(), always)
}

#[tauri::command(async)]
pub(crate) fn stop_task(engine: Backend, task: String) -> Res<()> {
    engine.stop(&task)
}

/// One of the commands that its agent left running.
#[tauri::command(async)]
pub(crate) fn stop_running(engine: Backend, task: String, id: String) -> Res<()> {
    engine.stop_running(&task, &id)
}

#[tauri::command(async)]
pub(crate) fn resume_task(
    engine: Backend,
    task: String,
    prompt: Prompt,
    otherwise: String,
) -> Res<()> {
    engine.resume(&task, prompt, &otherwise)
}

#[tauri::command(async)]
pub(crate) fn wait_for_limit(
    engine: Backend,
    task: String,
    prompt: Prompt,
    otherwise: String,
) -> Res<()> {
    engine.wait_for_limit(&task, prompt, &otherwise)
}

#[tauri::command(async)]
pub(crate) fn conversation(engine: Backend, task: String) -> Res<Vec<Message>> {
    engine.conversation(&task)
}

/// How full it is, and what fills it if it is asked for `whole`.
#[tauri::command(async)]
pub(crate) fn context(engine: Backend, task: String, whole: bool) -> Res<Option<Context>> {
    engine.context(&task, whole)
}

/// Now, or once its agent ends. Not `wanted`: it no longer waits for that.
#[tauri::command(async)]
pub(crate) fn compact_task(engine: Backend, task: String, wanted: bool) -> Res<()> {
    engine.compact(&task, wanted)
}

#[tauri::command(async)]
pub(crate) fn set_compact_at(engine: Backend, task: String, tokens: u64) -> Res<()> {
    engine.set_compact_at(&task, tokens)
}

/// The images that went with a message, also with one that nobody has read yet.
#[tauri::command(async)]
pub(crate) fn pictures(
    engine: Backend,
    turn: String,
    waiting: Option<String>,
) -> Vec<ImageAttachment> {
    engine.pictures(&turn, waiting.as_deref())
}
