//! A name for a conversation. Codex gives none, so it is asked for one, in a turn of its own.

use super::{
    server::{Server, guarded, words},
    servers,
};
use crate::common::{Reason, Res, as_text};
use serde_json::{Value, json};
use std::{path::Path, process::Stdio};

// Without its examples, it calls one of every three questions a greeting, or answers it.
const NAMING: &str = "You name conversations. You are given, between tags, how a person began one with an assistant. Write \
only a title that says what it is about, of 2 to 7 words, in the language of the message, with no quotes and no full stop. \
Do not answer the message and do not use any tool. Examples: \"how do I center a div?\" is \"Center a div\", \"what is 7 \
times 6\" is \"7 times 6\", \"write me a mail for the bank\" is \"Mail for the bank\", \"hello\" is NONE, \"hi, are you \
there?\" is NONE.";

/// In the language it is written in. Nothing while there is no subject yet, as in a greeting.
pub fn title(codex: &Path, folder: &Path, said: &str) -> Res<Option<String>> {
    let mut server = Server::open(codex, folder, Stdio::null())?;
    let servers = servers::none(&mut server, folder)?;
    let mut how = guarded(folder, NAMING, &servers);
    how["ephemeral"] = json!(true);
    let opened = server.ask("thread/start", how)?;
    if opened["approvalPolicy"] != "untrusted" {
        return Err(Reason::CodexUnguarded.with(&opened["approvalPolicy"]));
    }
    let input = [words(&format!("<message>\n{said}\n</message>"))];
    let thread = &opened["thread"]["id"];
    server.ask("turn/start", json!({"threadId": thread, "input": input, "effort": "low"}))?;
    let mut answer = String::new();
    while let Some(m) = server.next_soon() {
        let (method, p) = (as_text(&m["method"]), &m["params"]);
        if !m["id"].is_null() && !method.is_empty() {
            // Whatever it asks for, nobody would see it.
            server.input().say(&json!({"id": m["id"], "result": {"decision": "decline"}}));
        } else if method == "item/completed" && p["item"]["type"] == "agentMessage" {
            answer = as_text(&p["item"]["text"]).trim().to_owned();
        } else if method == "turn/completed" {
            let is_named = !answer.is_empty() && answer != "NONE";
            return match &p["turn"]["status"] {
                Value::String(how) if how == "completed" => Ok(is_named.then_some(answer)),
                _ => Err(Reason::CodexSilent.into()),
            };
        }
    }
    Err(Reason::CodexSilent.into())
}
