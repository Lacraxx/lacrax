//! Whose account there is on GitHub, and where each project is there.

use super::Backend;
use crate::{common::Res, engine::ProjectRepo, github::Github};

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
