//! What Codex asks for in a turn: the little that does not wait, and what the person answers.

use super::{job::Job, midway::steer, write};
use crate::{
    ai::{
        Run,
        permissions::{Answer, ask, denial},
    },
    codex::{permissions::CHANGE, reads, server::Input},
    common::lock,
};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

pub(super) struct Turn {
    pub(super) run: Run,
    pub(super) job: Arc<Job>,
    pub(super) given: Vec<PathBuf>,
    pub(super) input: Input,
    /// What each edit does: Codex says it before it asks, and not when it does.
    pub(super) changes: HashMap<String, Value>,
    /// The requests that Codex took back.
    pub(super) gone: Arc<Mutex<HashSet<String>>>,
    /// What the person allowed, by its action.
    pub(super) allowed: Arc<Mutex<HashSet<String>>>,
}

/// What is asked for, whole, without what only tells one try from the next one.
fn action(asked: &Value) -> String {
    let mut asked = asked.clone();
    if let Some(p) = asked["params"].as_object_mut() {
        p.retain(|key, _| !["approvalId", "startedAtMs", "reason"].contains(&key.as_str()));
    }
    asked.to_string()
}

impl Turn {
    pub(super) fn listen(&mut self, method: &str, p: &Value) {
        let (id, changes) = match method {
            "item/started" if p["item"]["type"] == "fileChange" => {
                (&p["item"]["id"], &p["item"]["changes"])
            }
            "item/fileChange/patchUpdated" => (&p["itemId"], &p["changes"]),
            "serverRequest/resolved" => {
                lock(&self.gone).insert(p["requestId"].to_string());
                return;
            }
            _ => return,
        };
        self.changes.insert(id.as_str().unwrap_or_default().into(), changes.clone());
    }

    /// Nothing is allowed here but the simplest: what is not understood is denied.
    pub(super) fn on_request(&self, m: &Value) {
        let (id, p) = (m["id"].clone(), &m["params"]);
        let mut asked = json!({"method": m["method"], "params": p});
        let reply = |result: Value| self.input.say(&json!({"id": id, "result": result}));
        match m["method"].as_str().unwrap_or_default() {
            "item/commandExecution/requestApproval" | CHANGE if self.job.only_answers => {
                return reply(json!({"decision": "decline"}));
            }
            "item/commandExecution/requestApproval" => {
                if self.only_reads(p) {
                    return reply(json!({"decision": "accept"}));
                }
            }
            CHANGE => {
                let known = p["itemId"].as_str().and_then(|i| self.changes.get(i));
                let Some(changes) = known.filter(|c| c.as_array().is_some_and(|c| !c.is_empty()))
                else {
                    // Nobody can approve what cannot be shown.
                    return reply(json!({"decision": "decline"}));
                };
                match self.job.permissions.as_str() {
                    "plan" => return reply(json!({"decision": "decline"})),
                    "acceptEdits" if self.is_own_work(changes) => {
                        return reply(json!({"decision": "accept"}));
                    }
                    _ => asked["changes"] = changes.clone(),
                }
            }
            "mcpServer/elicitation/request" => {
                // A form or a page that a server wants filled in: nobody is in front of it.
                let is_tool = p["_meta"]["codex_approval_kind"] == "mcp_tool_call";
                if !is_tool || self.job.only_answers {
                    return reply(json!({"action": "decline", "content": null, "_meta": null}));
                }
            }
            "item/permissions/requestApproval" => {
                return reply(json!({"permissions": {}, "scope": "turn"}));
            }
            "item/tool/requestUserInput" => return reply(json!({"answers": {}})),
            _ => {
                let error = json!({"code": -32601, "message": "Lacrax does not do this"});
                return self.input.say(&json!({"id": id, "error": error}));
            }
        }
        // Where its sandbox is set up, Codex tries there first, and asks again to do it for real.
        if !p["itemId"].is_null() && lock(&self.allowed).remove(&action(&asked)) {
            return reply(json!({"decision": "accept"}));
        }
        self.wait_for_the_person(id, asked);
    }

    fn only_reads(&self, p: &Value) -> bool {
        let is_simple = p["kind"].is_null() || p["kind"] == "command";
        let line =
            p["command"].as_str().filter(|_| is_simple && p["networkApprovalContext"].is_null());
        let from = p["cwd"].as_str().map_or(self.job.folder.as_path(), Path::new);
        // There, nobody saw what it left in the copy, and git can run it: a hook, or a filter.
        let with_git = self.job.permissions != "acceptEdits";
        let reach = reads::Reach { copy: &self.job.folder, given: &self.given, from };
        line.is_some_and(|line| reads::only_reads(line, &reach, with_git))
    }

    /// Files of the copy, but not the hidden ones: `.git` or `.husky` hold what runs by itself.
    fn is_own_work(&self, changes: &Value) -> bool {
        let folder = &self.job.folder;
        let is_own = |path: &str| {
            let is_hidden = crate::ai::relative_path(&folder.to_string_lossy(), path)
                .split('/')
                .any(|part| part.starts_with('.'));
            !is_hidden && reads::is_inside(folder, folder, path)
        };
        changes.as_array().into_iter().flatten().all(|c| {
            let moved = &c["kind"]["move_path"];
            c["path"].as_str().is_some_and(is_own)
                && (moved.is_null() || moved.as_str().is_some_and(is_own))
        })
    }

    /// Apart: meanwhile Codex can say or ask for something else.
    fn wait_for_the_person(&self, id: Value, asked: Value) {
        let (run, input) = (self.run.clone(), self.input.clone());
        let (gone, allowed) = (self.gone.clone(), self.allowed.clone());
        let deadline = Duration::from_secs(self.job.seconds);
        thread::spawn(move || {
            let is_gone = || lock(&gone).contains(&id.to_string());
            let answer = ask(&run, deadline, asked.to_string().as_bytes(), is_gone);
            if is_gone() {
                return;
            }
            let is_allowed = matches!(answer, Ok(Answer::Allowed));
            if is_allowed {
                lock(&allowed).insert(action(&asked));
            }
            if let Ok(Answer::Denied(why)) = answer {
                let p = &asked["params"];
                write(&json!({"method": "lacrax/denied", "params": {
                    "threadId": p["threadId"], "itemId": p["itemId"], "message": why}}));
                // Before the answer: until it comes, the turn is there to hear it.
                if let Some(text) = said(&why) {
                    let steer = steer(&format!("said {id}"), &p["threadId"], &p["turnId"], &text);
                    input.say(&steer);
                }
            }
            let result = if asked["method"] == "mcpServer/elicitation/request" {
                let action = if is_allowed { "accept" } else { "decline" };
                json!({"action": action, "content": is_allowed.then(|| json!({})), "_meta": null})
            } else {
                json!({"decision": if is_allowed { "accept" } else { "decline" }})
            };
            input.say(&json!({"id": id, "result": result}));
        });
    }
}

/// Codex only takes a yes or a no: the reason of a no goes as one more message of the person.
fn said(why: &str) -> Option<String> {
    match denial(why) {
        Some((_, "")) if why.starts_with(crate::ai::permissions::EXPIRED) => Some(why.to_owned()),
        Some((_, "")) => None,
        Some((_, instead)) => {
            Some(format!("I did not allow that action. Do this instead: {instead}"))
        }
        None => None,
    }
}
