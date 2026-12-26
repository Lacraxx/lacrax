//! What goes to GitHub, and with whose account.

use super::Backend;
use crate::{
    common::Res,
    engine::{ProjectRepo, PullCheck, PullOffer},
    github::{Github, PullState, PullTarget},
};

#[tauri::command(async)]
pub(crate) fn github_info(engine: Backend) -> Res<Github> {
    engine.github()
}

#[tauri::command(async)]
pub(crate) fn sign_in_github(engine: Backend) -> Res<()> {
    engine.sign_in_github()
}

#[tauri::command(async)]
pub(crate) fn project_repos(engine: Backend) -> Res<Vec<ProjectRepo>> {
    engine.project_repos()
}

#[tauri::command(async)]
pub(crate) fn pull_offer(engine: Backend, task: String) -> Res<PullOffer> {
    engine.pull_offer(&task)
}

#[tauri::command(async)]
pub(crate) fn check_pull(engine: Backend, task: String) -> Res<PullCheck> {
    engine.check_pull(&task)
}

#[tauri::command(async)]
pub(crate) fn pull_state(engine: Backend, task: String) -> Res<Option<PullState>> {
    engine.pull_state(&task)
}

/// `seen` is what the person had in front when they pressed it: nothing else is published.
#[tauri::command(async)]
pub(crate) fn publish_task(
    engine: Backend,
    task: String,
    seen: PullTarget,
    title: String,
    text: String,
) -> Res<()> {
    engine.publish(&task, &seen, &title, &text)
}
