//! What the person does with an agent.

use super::Backend;
use crate::{
    ai::Ai,
    common::Res,
    engine::{AgentPage, NewAgent, Prompt},
};
use std::path::Path;

#[tauri::command(async)]
pub(crate) fn build_agent(engine: Backend, prompt: Prompt, own: NewAgent) -> Res<String> {
    engine.build_agent(prompt, own)
}

#[tauri::command(async)]
pub(crate) fn bring_agent(engine: Backend, path: String) -> Res<String> {
    engine.bring_agent(Path::new(&path))
}

#[tauri::command(async)]
pub(crate) fn agent_page(engine: Backend, agent: String) -> Res<AgentPage> {
    engine.agent_page(&agent)
}

#[tauri::command(async)]
pub(crate) fn tell_agent(engine: Backend, agent: String, prompt: Prompt) -> Res<()> {
    engine.tell_agent(&agent, prompt)
}

#[tauri::command(async)]
pub(crate) fn ask_agent_again(engine: Backend, agent: String, prompt: Prompt) -> Res<()> {
    engine.ask_agent_again(&agent, prompt)
}

#[tauri::command(async)]
pub(crate) fn stop_agent(engine: Backend, agent: String) -> Res<()> {
    engine.stop_agent(&agent)
}

/// `seen` is what acts by itself in what the person had in front: nothing else is approved.
#[tauri::command(async)]
pub(crate) fn approve_agent(
    engine: Backend,
    agent: String,
    proposal: String,
    seen: String,
) -> Res<()> {
    engine.approve_agent(&agent, &proposal, &seen)
}

#[tauri::command(async)]
pub(crate) fn discard_proposal(engine: Backend, agent: String) -> Res<()> {
    engine.discard_proposal(&agent)
}

#[tauri::command(async)]
pub(crate) fn delete_agent(engine: Backend, agent: String) -> Res<()> {
    engine.delete_agent(&agent)
}

/// The id of the new one.
#[tauri::command(async)]
pub(crate) fn duplicate_agent(engine: Backend, agent: String) -> Res<String> {
    engine.duplicate_agent(&agent)
}

#[tauri::command(async)]
pub(crate) fn set_agent_look(
    engine: Backend,
    agent: String,
    name: Option<String>,
    job: Option<String>,
    face: Option<String>,
) -> Res<()> {
    engine.set_agent_look(&agent, name.as_deref(), job.as_deref(), face.as_deref())
}

#[tauri::command(async)]
pub(crate) fn set_agent_options(
    engine: Backend,
    agent: String,
    ai: Ai,
    model: String,
    effort: String,
    permissions: String,
) -> Res<()> {
    engine.set_agent_options(&agent, ai, &model, &effort, &permissions)
}

#[tauri::command(async)]
pub(crate) fn turn_hook(engine: Backend, agent: String, hook: String, on: bool) -> Res<()> {
    engine.turn_hook(&agent, &hook, on)
}
