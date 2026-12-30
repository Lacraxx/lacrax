//! The session of the person on GitHub, and where each project is there.

use super::Engine;
use crate::{
    common::Res,
    git,
    github::{self, Connection, Github},
};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Serialize, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ProjectRepo {
    pub project: String,
    /// "owner/name", or empty when it is not on GitHub.
    pub repo: String,
}

impl Engine {
    fn gh(&self) -> Res<PathBuf> {
        let chosen = self.db().settings().gh;
        github::locate(&chosen)
    }

    /// Whether GitHub CLI is there, and with whose account.
    pub fn github(&self) -> Res<Github> {
        match self.gh() {
            Ok(gh) => github::account(&gh, &self.home),
            Err(_) => Ok(Github { state: Connection::Missing, login: String::new() }),
        }
    }

    pub fn sign_in_github(&self) -> Res<()> {
        github::sign_in(&self.gh()?, &self.home)
    }

    pub fn project_repos(&self) -> Res<Vec<ProjectRepo>> {
        let projects = self.db().projects()?;
        let repo = |path: &str| {
            let path = Path::new(path);
            git::github_repo(path, &git::current_branch(path).unwrap_or_default())
        };
        let all = projects.into_iter();
        Ok(all
            .map(|p| ProjectRepo { repo: repo(&p.path).unwrap_or_default(), project: p.id })
            .collect())
    }
}
