//! Opens the conversation and its turn, where Codex asks for everything that it does.

use super::{job::Job, write};
use crate::{
    ai::{Run, images_of},
    codex::server::Server,
    common::{Reason, Res},
};
use serde_json::{Map, Value, json};

/// Without the first part it gave up one time in three, since its sandbox is read-only.
const ASKING: &str = " Permissions work on their own here. Run the command or make the edit directly: the person gets the \
request by itself, and once they allow it, it runs and it writes, although your sandbox says that it is read-only. So never ask \
for a permission in words or with QUESTION, and never say that you cannot change something before you tried. To edit a file use \
apply_patch and not a command: it shows the person each line that changes. When they deny something, do not try it in another \
way; but if they tell you what to do instead, do it, asking again like for anything else. Only the simplest commands that read \
your worktree do not wait. To read, use one of these on its own, with plain paths and no variables, scripts or redirections: \
Get-Content, Get-ChildItem, Select-String, rg, git status, git diff, git log and git show.";

const ONLY_PLAN: &str = " This time only plan: change nothing, and end with the steps you propose for the person to approve.";

pub(super) fn open_thread(
    server: &mut Server,
    job: &Job,
    servers: &Map<String, Value>,
) -> Res<Value> {
    let asking = if job.only_answers { "" } else { ASKING };
    let plan = if job.permissions == "plan" { ONLY_PLAN } else { "" };
    // What is of its agent goes last: it is told that the rest goes before what it says.
    let (general, own) = match job.rules.split_once("\n\n") {
        Some((general, own)) => (general, format!("\n\n{own}")),
        None => (job.rules.as_str(), String::new()),
    };
    let mut how = json!({
        "cwd": job.folder,
        "approvalPolicy": "untrusted",
        "approvalsReviewer": "user",
        // Another one trusts the person's repository for good, and leaves edits without an end.
        "sandbox": "read-only",
        "developerInstructions": format!("{general}{asking}{plan}{own}"),
        // What the plugins and the apps bring does not always ask, and has no way to be told to.
        "config": {"features": {"plugins": false, "apps": false}, "mcp_servers": servers},
    });
    if !job.model.is_empty() {
        how["model"] = json!(job.model);
    }
    let opened = if job.session.is_empty() {
        server.ask("thread/start", how)?
    } else {
        how["threadId"] = json!(job.session);
        how["excludeTurns"] = json!(true);
        server.ask("thread/resume", how)?
    };
    // The rules of a company can change what was asked for.
    if opened["approvalPolicy"] != "untrusted" || opened["approvalsReviewer"] != "user" {
        return Err(Reason::CodexUnguarded.with(&opened["approvalPolicy"]));
    }
    let id = opened["thread"]["id"].clone();
    write(&json!({"method": "lacrax/opened", "params": {
        "threadId": id, "model": opened["model"], "agent": job.plugin}}));
    Ok(id)
}

pub(super) fn input(run: &Run, text: &str) -> Vec<Value> {
    let text = json!({"type": "text", "text": text, "text_elements": []});
    let images = images_of(run).into_iter().map(|path| json!({"type": "localImage", "path": path}));
    std::iter::once(text).chain(images).collect()
}

/// The name that Codex gives to it.
pub(super) fn start_turn(
    server: &mut Server,
    job: &Job,
    thread: &Value,
    input: Vec<Value>,
) -> Res<Value> {
    let mut turn = json!({
        "threadId": thread,
        "input": input,
        "approvalPolicy": "untrusted",
        "approvalsReviewer": "user",
    });
    if !job.model.is_empty() {
        turn["model"] = json!(job.model);
    }
    let effort = if job.effort.is_empty() { normal_effort(server, job) } else { json!(job.effort) };
    if effort.is_string() {
        turn["effort"] = effort;
    }
    server.ask("turn/start", turn).map(|started| started["turn"]["id"].clone())
}

/// A conversation keeps its last effort: the normal one has to be said by its name.
fn normal_effort(server: &mut Server, job: &Job) -> Value {
    if job.session.is_empty() || job.model.is_empty() {
        return Value::Null;
    }
    let all = server.ask("model/list", json!({"includeHidden": true})).unwrap_or_default();
    let known = all["data"].as_array().into_iter().flatten().find(|m| m["model"] == *job.model);
    known.map_or(Value::Null, |m| m["defaultReasoningEffort"].clone())
}
