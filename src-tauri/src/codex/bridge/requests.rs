//! What Codex asks for in a turn: the little that does not wait, and what the person answers.

use super::{job::Job, midway::steer, reviewer, write};
use crate::{
    ai::{
        Run,
        permissions::{AUTO, Answer, Denier, FREE, PLAN, ask, denial},
        pipe::Input,
        reads,
    },
    codex::{
        permissions::{CHANGE, plain_command},
        shell,
    },
    common::{as_list, as_text, lock, relative_path},
};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

pub(super) struct Turn {
    run: Run,
    job: Arc<Job>,
    given: Vec<PathBuf>,
    input: Input,
    /// What each edit does: Codex says it before it asks, and not when it does.
    changes: HashMap<String, Value>,
    /// The requests that Codex took back.
    gone: Arc<Mutex<HashSet<String>>>,
    /// What was allowed, by its action.
    allowed: Arc<Mutex<HashSet<String>>>,
    /// The person said, with the turn already begun, that it goes on alone.
    is_alone: Arc<AtomicBool>,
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
    /// `given`, by the real name that each one had before the turn could do anything.
    pub(super) fn new(run: &Run, job: Job, given: Vec<PathBuf>, input: &Input) -> Self {
        Self {
            run: run.clone(),
            job: Arc::new(job),
            given,
            input: input.clone(),
            changes: HashMap::new(),
            gone: Arc::default(),
            allowed: Arc::default(),
            is_alone: Arc::default(),
        }
    }

    fn mode(&self) -> &str {
        if self.is_alone.load(Ordering::Relaxed) { AUTO } else { &self.job.permissions }
    }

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
        self.changes.insert(as_text(id).into(), changes.clone());
    }

    /// Nothing is allowed here but the simplest: what is not understood is denied.
    pub(super) fn on_request(&self, m: &Value) {
        let (id, p) = (m["id"].clone(), &m["params"]);
        let mut asked = json!({"method": m["method"], "params": p});
        let reply = |result: Value| self.input.say(&json!({"id": id, "result": result}));
        let decide = |what: &str| reply(json!({"decision": what}));
        match as_text(&m["method"]) {
            "item/commandExecution/requestApproval" | CHANGE if self.job.only_answers => {
                return decide("decline");
            }
            "item/commandExecution/requestApproval" => {
                if self.only_reads(p) {
                    return decide("accept");
                }
            }
            CHANGE => {
                let known = p["itemId"].as_str().and_then(|i| self.changes.get(i));
                let Some(changes) = known.filter(|c| c.as_array().is_some_and(|c| !c.is_empty()))
                else {
                    // Nobody can approve what cannot be shown.
                    return decide("decline");
                };
                match self.mode() {
                    PLAN => return decide("decline"),
                    AUTO if self.is_own_work(changes) => return decide("accept"),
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
        let action = action(&asked);
        if !p["itemId"].is_null() && lock(&self.allowed).remove(&action) {
            return decide("accept");
        }
        if self.mode() == FREE {
            return reply(answer_to(&asked, true));
        }
        let is_given = self.touches_what_was_given(&asked["changes"]) || self.names_a_folder(p);
        let is_given = is_given || self.is_about_the_keys(&asked["changes"], p);
        let step = (self.mode() == AUTO && !is_given).then_some(&asked);
        let step = step.and_then(reviewer::step);
        asked["mode"] = json!(self.mode());
        self.wait_for_an_answer(id, asked, action, step);
    }

    fn only_reads(&self, p: &Value) -> bool {
        let from = p["cwd"].as_str().map_or(self.job.folder.as_path(), Path::new);
        // There, nobody saw what it left in the folder, and git can run it: a hook, or a filter.
        let with_git = self.mode() != AUTO;
        let reach = reads::Reach { folder: &self.job.folder, given: &self.given, from };
        plain_command(p).is_some_and(|line| shell::only_looks(line, &reach, with_git))
    }

    /// Files of the project, but not the hidden ones: `.git` or `.husky` hold what runs by itself.
    fn is_own_work(&self, changes: &Value) -> bool {
        let folder = &self.job.folder;
        let is_own = |path: &str| {
            let is_hidden = relative_path(&folder.to_string_lossy(), path)
                .split('/')
                .any(|part| part.starts_with('.'));
            !is_hidden && reads::is_inside(folder, folder, path)
        };
        as_list(changes).all(|c| {
            let moved = &c["kind"]["move_path"];
            c["path"].as_str().is_some_and(is_own)
                && (moved.is_null() || moved.as_str().is_some_and(is_own))
        })
    }

    /// It is only to be read: its reviewer does not know that.
    fn touches_what_was_given(&self, changes: &Value) -> bool {
        let is_given = |path: &Value| {
            let mut given = self.given.iter();
            path.as_str().is_some_and(|p| given.any(|g| reads::is_inside(g, &self.job.folder, p)))
        };
        as_list(changes).any(|c| is_given(&c["path"]) || is_given(&c["kind"]["move_path"]))
    }

    /// It changes the keys of the person: its reviewer does not know that there is no other copy.
    fn is_about_the_keys(&self, changes: &Value, p: &Value) -> bool {
        let folder = self.job.folder.to_string_lossy();
        let is_key = |path: &Value| {
            let path = path.as_str().map(|path| relative_path(&folder, path));
            path.is_some_and(|p| self.job.keys.iter().any(|key| key.eq_ignore_ascii_case(&p)))
        };
        let is_edited =
            as_list(changes).any(|c| is_key(&c["path"]) || is_key(&c["kind"]["move_path"]));
        let line = as_text(&p["command"]).to_lowercase();
        is_edited || self.job.keys.iter().any(|key| names_file(&line, key))
    }

    /// Whether a command that does more than read is about a folder of the person, or runs there.
    fn names_a_folder(&self, p: &Value) -> bool {
        let plain = |x: &str| {
            let x = x.replace('\\', "/").to_lowercase();
            x.trim_start_matches("//?/").replace("//", "/")
        };
        let line = as_text(&p["command"]);
        let script = plain(&shell::script(line).unwrap_or_else(|| line.into()));
        let from = plain(as_text(&p["cwd"]));
        let folders = self.job.reads.iter().filter(|p| !self.run.is_kept(p));
        let mut names = folders.flat_map(|p| [Some(p.clone()), p.canonicalize().ok()]).flatten();
        names.any(|name| {
            let name = plain(&name.to_string_lossy());
            script.contains(&name) || from.contains(&name)
        })
    }

    /// First of its reviewer, if there is a `step` for it. Apart: meanwhile Codex goes on talking.
    fn wait_for_an_answer(&self, id: Value, mut asked: Value, action: String, step: Option<Value>) {
        let (run, job, input) = (self.run.clone(), self.job.clone(), self.input.clone());
        let (gone, allowed) = (self.gone.clone(), self.allowed.clone());
        let is_alone = self.is_alone.clone();
        let deadline = Duration::from_secs(self.job.seconds);
        thread::spawn(move || {
            let is_gone = || lock(&gone).contains(&id.to_string());
            // Without one, or if it fails, nobody has said yes.
            let doubt = step.map(|step| reviewer::doubt(&run, &job, &step));
            let answer = if matches!(doubt, Some(Ok(None))) {
                Ok(Answer::Allowed { always: false })
            } else {
                asked["doubt"] = json!(doubt.and_then(Result::ok).flatten());
                ask(&run, deadline, asked.to_string().as_bytes(), is_gone)
            };
            if is_gone() {
                return;
            }
            let is_allowed = matches!(answer, Ok(Answer::Allowed { .. }));
            if is_allowed {
                lock(&allowed).insert(action);
            }
            if matches!(answer, Ok(Answer::Allowed { always: true })) {
                is_alone.store(true, Ordering::Relaxed);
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
            input.say(&json!({"id": id, "result": answer_to(&asked, is_allowed)}));
        });
    }
}

/// Not when it is only the end of a word, as "process.env" has the name of ".env".
fn names_file(line: &str, path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    let mut found = line.match_indices(&name);
    found.any(|(at, _)| !line[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_'))
}

/// A yes or a no, in the shape that each request takes it.
fn answer_to(asked: &Value, is_allowed: bool) -> Value {
    let what = if is_allowed { "accept" } else { "decline" };
    if asked["method"] == "mcpServer/elicitation/request" {
        return json!({"action": what, "content": is_allowed.then(|| json!({})), "_meta": null});
    }
    json!({"decision": what})
}

/// Codex only takes a yes or a no: the reason of a no goes as one more message of the person.
fn said(why: &str) -> Option<String> {
    match denial(why)? {
        (Denier::Time | Denier::Place, _) => Some(why.to_owned()),
        (Denier::Person, "") => None,
        (_, instead) => Some(format!("I did not allow that action. Do this instead: {instead}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_names_the_file_of_the_keys_and_not_a_word_that_ends_like_it() {
        for line in ["echo x > .env", "sed -i s/a/b/ ./api/.env", "cp '.env' .env.old", "del .ENV"]
        {
            assert!(names_file(&line.to_lowercase(), "api/.env"), "{line}");
        }
        for line in ["node -e process.env.port", "npm test", "cat env"] {
            assert!(!names_file(line, ".env"), "{line}");
        }
    }
}
