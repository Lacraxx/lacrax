//! What the window can ask for, by what it is about. `src/lib/api.ts` is its other half.

mod agents;
mod ais;
mod checks;
mod git;
mod github;
mod lacrax;
mod outside;
mod projects;
mod tasks;
mod voice;
mod words;
mod work;

pub(crate) use agents::*;
pub(crate) use ais::*;
pub(crate) use checks::*;
pub(crate) use git::*;
pub(crate) use github::*;
pub(crate) use lacrax::*;
pub(crate) use outside::*;
pub(crate) use projects::*;
pub(crate) use tasks::*;
pub(crate) use voice::*;
pub(crate) use words::*;
pub(crate) use work::*;

use crate::engine::Engine;
use std::sync::Arc;
use tauri::State;

type Backend<'a> = State<'a, Arc<Engine>>;
