//! Who looks at each step of a turn that works alone: the reviewer of Codex, apart from the turn.

use super::job::Job;
use crate::{
    ai::{Run, leaving::leaves, said},
    codex::{
        permissions::{CHANGE, plain_command},
        reads,
        server::{Server, check_guard, guarded},
        servers,
    },
    common::{Reason, Res, as_list, as_text},
};
use serde_json::{Value, json};
use std::fs;

/// The step as its reviewer takes it. Nothing for what only a person can let go on.
pub(super) fn step(asked: &Value) -> Option<Value> {
    let p = &asked["params"];
    if asked["method"] == CHANGE {
        return Some(json!({"type": "custom_tool_call", "call_id": "step", "name": "apply_patch",
            "input": patch(&asked["changes"])}));
    }
    // A tool of a server, or an answer to a running command: there is no way to ask for them.
    let line = plain_command(p).filter(|_| asked["method"] != "mcpServer/elicitation/request")?;
    let script = reads::script(line).unwrap_or_else(|| line.into());
    let told = json!({"cmd": script, "workdir": p["cwd"]}).to_string();
    (!leaves(&script)).then(|| {
        json!({"type": "function_call", "call_id": "step", "name": "exec_command", "arguments": told})
    })
}

/// The edits as Codex writes them: its reviewer refuses any other shape.
fn patch(changes: &Value) -> String {
    let one = |c: &Value| {
        let (path, diff) = (as_text(&c["path"]), as_text(&c["diff"]));
        let kind = &c["kind"];
        match as_text(&kind["type"]) {
            "add" => {
                let lines: String = diff.lines().map(|l| format!("+{l}\n")).collect();
                format!("*** Add File: {path}\n{lines}")
            }
            "delete" => format!("*** Delete File: {path}\n"),
            _ => {
                let to = kind["move_path"].as_str();
                let to = to.map(|to| format!("*** Move to: {to}\n")).unwrap_or_default();
                // Where each part begins is found by its lines, and not by their number.
                let line =
                    |l: &str| if l.starts_with("@@ -") { "@@\n".into() } else { format!("{l}\n") };
                let lines: String =
                    diff.lines().filter(|l| !l.starts_with('\\')).map(line).collect();
                format!("*** Update File: {path}\n{to}{lines}")
            }
        }
    };
    format!("*** Begin Patch\n{}*** End Patch", as_list(changes).map(one).collect::<String>())
}

/// What it has against a step, or nothing. If it cannot say it, that is not a yes.
pub(super) fn doubt(run: &Run, job: &Job, step: &Value) -> Res<Option<String>> {
    // Another program, that lasts what the answer does: the one of the turn stays as it was.
    let mut server = Server::open_with_more(&job.codex, &job.folder)?;
    let mut how = guarded(&job.folder, "", &servers::none(&mut server, &job.folder)?);
    how["ephemeral"] = json!(true);
    let opened = server.ask("thread/start", how)?;
    check_guard(&opened)?;
    let asked = fs::read_to_string(run.instruction()).map_err(|e| Reason::CodexSilent.with(e))?;
    let meanwhile = said::heard(run).into_iter().map(|(_, text)| text);
    let messages = std::iter::once(asked).chain(meanwhile);
    let messages: Vec<_> = messages.map(|text| json!({"role": "user", "text": text})).collect();
    let review = json!({"threadId": opened["thread"]["id"], "toolCall": step, "rootEvidence": {
        "messages": messages,
        // It is told what this turn began with, and that there was more before.
        "missingUserInstructions": !job.session.is_empty(), "missingAssistantContext": true}});
    let said = &server.ask("thread/guardianReview", review)?["assessment"];
    let is_fine = said["outcome"] == "allow";
    Ok((!is_fine).then(|| as_text(&said["rationale"]).to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edit_is_told_in_the_words_of_its_reviewer() {
        let changes = json!([
            {"path": "C:/copy/a.ts", "kind": {"type": "update", "move_path": "C:/copy/b.ts"},
                "diff": "@@ -1,2 +1,2 @@\n-a\n+b\n c\n\\ No newline at end of file\n"},
            {"path": ".github/x.yml", "kind": {"type": "add"}, "diff": "on: push\n\njobs:\n"},
            {"path": "old.ts", "kind": {"type": "delete"}, "diff": "a\n"},
        ]);
        let expected = "*** Begin Patch\n*** Update File: C:/copy/a.ts\n*** Move to: C:/copy/b.ts\n@@\n-a\n+b\n c\n\
            *** Add File: .github/x.yml\n+on: push\n+\n+jobs:\n*** Delete File: old.ts\n*** End Patch";
        assert_eq!(patch(&changes), expected);
    }

    #[test]
    fn what_only_a_person_can_say_never_gets_to_a_reviewer() {
        let command = |more: Value| {
            let mut p = json!({"kind": "command", "command": "npm test", "cwd": "C:/copy"});
            p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            step(&json!({"method": "item/commandExecution/requestApproval", "params": p}))
        };
        let told = r#"{"cmd":"npm test","workdir":"C:/copy"}"#;
        assert_eq!(command(json!({})).unwrap()["arguments"], told);
        for more in [
            json!({"command": "git push"}),
            json!({"kind": "writeStdin"}),
            json!({"networkApprovalContext": {"host": "example.com"}}),
        ] {
            assert_eq!(command(more.clone()), None, "{more}");
        }
        let tool =
            json!({"method": "mcpServer/elicitation/request", "params": {"serverName": "shop"}});
        assert_eq!(step(&tool), None);
    }
}
