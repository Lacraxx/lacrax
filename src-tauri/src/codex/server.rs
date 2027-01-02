//! A conversation with `codex app-server`: what it is asked, and what it says meanwhile.

use super::cli::command;
use crate::{
    ai::{
        Profile,
        pipe::{Input, PATIENCE, Pipe},
    },
    common::{Reason, Res, as_text},
};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    path::Path,
    process::{Command, Stdio},
    time::Instant,
};

/// How a conversation opens so that everything in it is asked for.
pub(super) fn guarded(folder: &Path, rules: &str, servers: &Value) -> Value {
    json!({
        "cwd": folder,
        "approvalPolicy": "untrusted",
        "approvalsReviewer": "user",
        // Another one trusts the person's repository for good, and leaves edits without an end.
        "sandbox": "read-only",
        "developerInstructions": rules,
        // What the plugins and the apps bring does not always ask, and has no way to be told to.
        "config": {"features": {"plugins": false, "apps": false}, "mcp_servers": servers},
    })
}

/// Whether it opened like that: the rules of a company can change what was asked for.
pub(super) fn check_guard(opened: &Value) -> Res<()> {
    if opened["approvalPolicy"] == "untrusted" && opened["approvalsReviewer"] == "user" {
        return Ok(());
    }
    Err(Reason::CodexUnguarded.with(&opened["approvalPolicy"]))
}

/// What it is told in words, as it takes it.
pub(super) fn words(text: &str) -> Value {
    json!({"type": "text", "text": text, "text_elements": []})
}

/// No turn uses the plugins of Codex, and bringing them holds the folder of a new account.
fn app_server(codex: &Profile) -> Command {
    let mut c = command(codex);
    c.arg("app-server");
    if codex.home.is_some() {
        c.args(["-c", "features.plugins=false"]);
    }
    c
}

pub(super) struct Server {
    pipe: Pipe,
    /// What it said while something else was expected.
    earlier: VecDeque<Value>,
    asked: u64,
}

impl Server {
    pub(super) fn open(codex: &Profile, folder: &Path, errors: Stdio) -> Res<Self> {
        Self::open_with(codex, folder, errors, json!({}))
    }

    /// With what Codex still calls experimental, which each program has to ask for.
    pub(super) fn open_with_more(codex: &Profile, folder: &Path) -> Res<Self> {
        let more = json!({"experimentalApi": true, "requestAttestation": false});
        Self::open_with(codex, folder, Stdio::null(), json!({"capabilities": more}))
    }

    fn open_with(codex: &Profile, folder: &Path, errors: Stdio, mut hello: Value) -> Res<Self> {
        let pipe = Pipe::open(app_server(codex).current_dir(folder), errors);
        let pipe = pipe.map_err(|e| Reason::CodexNotOpened.with(e))?;
        let mut server = Self { pipe, earlier: VecDeque::new(), asked: 0 };
        hello["clientInfo"] =
            json!({"name": "lacrax", "title": "Lacrax", "version": env!("CARGO_PKG_VERSION")});
        server.ask("initialize", hello)?;
        server.input().say(&json!({"method": "initialized"}));
        Ok(server)
    }

    pub(super) fn input(&self) -> &Input {
        &self.pipe.input
    }

    pub(super) fn ask(&mut self, method: &str, params: Value) -> Res<Value> {
        self.asked += 1;
        self.input().say(&json!({"id": self.asked, "method": method, "params": params}));
        let until = Instant::now() + PATIENCE;
        loop {
            let m = self.pipe.next_before(until).ok_or(Reason::CodexSilent)?;
            if m["method"].is_string() || m["id"] != self.asked {
                self.earlier.push_back(m);
            } else if m["error"].is_object() {
                return Err(Reason::CodexError.with(as_text(&m["error"]["message"])));
            } else {
                return Ok(m["result"].clone());
            }
        }
    }

    /// The same as `next`, for what is not worth a long wait.
    pub(super) fn next_soon(&mut self) -> Option<Value> {
        self.earlier.pop_front().or_else(|| self.pipe.next_before(Instant::now() + PATIENCE))
    }

    /// Waits for what it says next, however long. Nothing: it left.
    pub(super) fn next(&mut self) -> Option<Value> {
        self.earlier.pop_front().or_else(|| self.pipe.next())
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.pipe.let_go();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_account_that_was_added_here_is_opened_without_its_plugins() {
        let args = |home: Option<&str>| {
            let c = app_server(&Profile { path: "codex".into(), home: home.map(Into::into) });
            c.get_args().map(|x| x.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(args(None), "app-server", "the one of the person is as they have it");
        assert_eq!(args(Some("accounts/codex-2")), "app-server -c features.plugins=false");
    }
}
