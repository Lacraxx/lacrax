//! What the events of a turn of Codex mean. The ones named `lacrax/` are written by `bridge/`.

use super::{account::read_limits, reads};
use crate::{
    ai::{Ai, EventReader, Finish, Lines, Message, MessageKind, Verb, permissions, said_in},
    common::{Reason, as_list, as_text, relative_path},
};
use serde_json::Value;

pub(crate) fn on_event(r: &mut EventReader, e: &Value) {
    let (method, p) = (as_text(&e["method"]), &e["params"]);
    if method == "lacrax/opened" {
        (r.session, r.model) = (as_text(&p["threadId"]).into(), as_text(&p["model"]).into());
        r.agent = as_text(&p["agent"]).into();
        return;
    }
    // What its helpers do, each in a conversation of its own, stays out of this one.
    if p["threadId"].as_str().is_some_and(|t| t != r.session) {
        return;
    }
    match method {
        "turn/started" => r.initialized = true,
        "item/agentMessage/delta" => {
            r.answered = true;
            r.partial.push_str(as_text(&p["delta"]));
        }
        "item/started" => start(r, &p["item"]),
        "item/completed" => complete(r, &p["item"]),
        "lacrax/denied" => deny(r, p),
        "turn/plan/updated" => {
            let all = as_list(&p["plan"]);
            r.todos.set(all.map(|x| (as_text(&x["step"]), as_text(&x["status"]))));
        }
        // On going back to a conversation, Codex repeats what it had used.
        "thread/tokenUsage/updated" => {
            let usage = &p["tokenUsage"];
            let used = |k: &str| usage["last"][k].as_u64();
            r.used = used("totalTokens").or(r.used);
            r.most = usage["modelContextWindow"].as_u64().unwrap_or(r.most);
            if r.initialized {
                let used = |k: &str| used(k).unwrap_or(0);
                let fresh = used("inputTokens").saturating_sub(used("cachedInputTokens"));
                r.tokens += fresh + used("outputTokens");
            }
        }
        "account/rateLimits/updated" => {
            r.limits = read_limits(&p["rateLimits"]);
            // Until all of them are back, there is nothing to work with.
            let full = r.limits.iter().filter(|l| l.used >= 99.0).max_by_key(|l| l.resets_at);
            r.spent = full.cloned().or(r.spent.take());
        }
        "turn/completed" => finish(r, &p["turn"]),
        "lacrax/failed" => {
            let is_unguarded = p["reason"] == "codex_unguarded";
            r.answered |= !r.messages.is_empty();
            r.finish = Some(Finish {
                error: true,
                text: as_text(&p["message"]).into(),
                limit: None,
                reason: is_unguarded.then_some(Reason::CodexUnguarded),
            });
        }
        _ => {}
    }
}

fn finish(r: &mut EventReader, turn: &Value) {
    r.partial.clear();
    // Codex goes back to a whole turn, and only to one that ended.
    r.kept.extend(turn["id"].as_str().map(str::to_owned));
    let error = turn["status"] != "completed";
    // Which window it was, and when it is back, was told before with the figures of the plan.
    let is_spent = turn["error"]["codexErrorInfo"] == "usageLimitExceeded";
    let limit = (error && is_spent).then(|| r.spent.take().unwrap_or_default());
    let said = r.messages.iter().rfind(|m| m.kind == MessageKind::Text).map(|m| m.text.clone());
    let why = as_text(&turn["error"]["message"]);
    let text = if error { why.into() } else { said.unwrap_or_default() };
    let is_out = error && turn["error"]["codexErrorInfo"] == "unauthorized";
    let reason = is_out.then(|| Ai::Codex.signed_out());
    r.answered |= !r.messages.is_empty();
    r.finish = Some(Finish { error, text, limit, reason });
}

fn start(r: &mut EventReader, item: &Value) {
    match as_text(&item["type"]) {
        "agentMessage" => r.partial.clear(),
        "contextCompaction" => return r.compacts(),
        _ => {}
    }
    let id = as_text(&item["id"]);
    for (verb, what) in actions(&r.folder, &r.agent, item) {
        r.tell(Message::begins(id, verb, what));
    }
}

fn complete(r: &mut EventReader, item: &Value) {
    if matches!(item["type"].as_str(), Some("agentMessage" | "plan")) {
        return r.says(as_text(&item["text"]));
    }
    if item["type"] == "contextCompaction" {
        // How much is left it says apart, right before this.
        let used = r.used;
        r.has_compacted(item["completedAtMs"].as_i64().unwrap_or(0), None);
        r.used = used;
        return;
    }
    let id = as_text(&item["id"]);
    // Some only say that they ended.
    if !r.messages.iter().any(|m| m.id == id && m.kind == MessageKind::Action) {
        start(r, item);
    }
    let error = matches!(item["status"].as_str(), Some("failed" | "declined"));
    let result = result_of(item);
    let moved = as_list(&item["changes"]).filter_map(|c| c["kind"]["move_path"].as_str());
    r.moved_to.extend(moved.map(|path| relative_path(&r.folder, path)));
    // One action for each file, in their order.
    let mut lines = as_list(&item["changes"]).map(lines_of);
    for m in r.messages.iter_mut().filter(|m| m.id == id && m.kind == MessageKind::Action) {
        (m.live, m.error) = (false, error);
        m.lines = lines.next().flatten();
        if m.verb == Some(Verb::Run) {
            m.took = item["durationMs"].as_u64().and_then(|ms| ms.try_into().ok());
        }
        // What the person asked for instead is already there.
        if m.denied.is_none() {
            m.brings(&result);
        }
    }
}

/// One that is not of text, like an image, brings nothing to count.
fn lines_of(change: &Value) -> Option<Lines> {
    let diff = change["diff"].as_str().filter(|diff| !diff.is_empty())?;
    let whole = diff.lines().count() as u32;
    Some(match change["kind"]["type"].as_str() {
        Some("add") => Lines { added: whole, removed: 0 },
        Some("delete") => Lines { added: 0, removed: whole },
        _ => Lines::of(diff.lines()),
    })
}

/// An MCP tool asks without saying which action it is: it is the one that is waiting.
fn deny(r: &mut EventReader, p: &Value) {
    let Some((who, asked)) = p["message"].as_str().and_then(permissions::denial) else { return };
    let last = r.messages.iter().rfind(|m| m.live && m.kind == MessageKind::Action);
    let id = p["itemId"].as_str().map(str::to_owned).or(last.map(|m| m.id.clone()));
    for m in r.messages.iter_mut().filter(|m| Some(&m.id) == id.as_ref()) {
        (m.live, m.error, m.denied, m.result) = (false, true, Some(who), asked.to_owned());
    }
}

/// Codex says for which one it asks, but not when it is a tool of a server.
pub(crate) fn is_about(asked: &Value, action: &Message) -> bool {
    let p = &asked["params"];
    match p["itemId"].as_str() {
        Some(id) => action.id == id,
        None => {
            let tool =
                format!("{} {}", as_text(&p["serverName"]), as_text(&p["_meta"]["tool_name"]));
            action.verb == Some(Verb::Use) && action.text == tool
        }
    }
}

/// What an item does: nothing when it only thinks, and several things when it is of several files.
fn actions(folder: &str, agent: &str, item: &Value) -> Vec<(Verb, String)> {
    let one = |verb: Verb, text: String| vec![(verb, text)];
    match as_text(&item["type"]) {
        "commandExecution" => {
            let line = as_text(&item["command"]);
            let from = item["cwd"].as_str().unwrap_or(folder);
            match reads::looked_at(line, from, folder, agent) {
                looks if !looks.is_empty() => looks,
                _ => one(Verb::Run, reads::script(line).unwrap_or_else(|| line.into())),
            }
        }
        "fileChange" => {
            let read = |c: &Value| {
                let verb = match c["kind"]["type"].as_str() {
                    Some("add") => Verb::Write,
                    Some("delete") => Verb::Delete,
                    _ => Verb::Edit,
                };
                (verb, relative_path(folder, as_text(&c["path"])))
            };
            as_list(&item["changes"]).map(read).collect()
        }
        "mcpToolCall" => {
            one(Verb::Use, format!("{} {}", as_text(&item["server"]), as_text(&item["tool"])))
        }
        "dynamicToolCall" => one(Verb::Use, as_text(&item["tool"]).into()),
        "webSearch" => one(Verb::Search, as_text(&item["query"]).into()),
        "imageView" => one(Verb::Read, relative_path(folder, as_text(&item["path"]))),
        "collabAgentToolCall" if item["tool"] == "spawnAgent" => {
            one(Verb::Delegate, as_text(&item["prompt"]).into())
        }
        _ => Vec::new(),
    }
}

fn result_of(item: &Value) -> String {
    [&item["aggregatedOutput"], &item["error"]["message"]]
        .into_iter()
        .find_map(Value::as_str)
        .map_or_else(|| said_in(&item["result"]["content"]), str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{Limit, TodoState, permissions::Denier};
    use serde_json::json;

    fn read(events: &[(&str, Value)]) -> EventReader {
        let mut r = EventReader::new(Ai::Codex, r"C:\copy");
        on_event(
            &mut r,
            &json!({"method": "lacrax/opened", "params": {"threadId": "t", "model": "gpt-6-luna"}}),
        );
        for (method, params) in events {
            on_event(&mut r, &json!({"method": method, "params": params}));
        }
        r
    }

    #[test]
    fn a_conversation_with_what_it_ran_and_what_it_changed() {
        let line =
            r"'C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe' -Command 'node --test'";
        // Out of Windows that shell can be anything, and it is told.
        let ran = if cfg!(windows) { "node --test" } else { line };
        let command = |status: &str, output: Value| {
            json!({"threadId": "t", "item": {"type": "commandExecution",
            "id": "1", "command": line, "status": status, "aggregatedOutput": output}})
        };
        let edit = json!({"threadId": "t", "item": {"type": "fileChange", "id": "2", "status": "completed", "changes": [
            {"path": r"C:\copy\a.ts", "kind": {"type": "update"}}, {"path": r"C:\copy\b.ts", "kind": {"type": "add"}},
            {"path": r"C:\copy\old.ts", "kind": {"type": "delete"}}]}});
        let said = |text: &str| json!({"threadId": "t", "item": {"type": "agentMessage", "id": "3", "text": text}});
        let r = read(&[
            ("turn/started", json!({"threadId": "t"})),
            ("item/started", command("inProgress", Value::Null)),
            ("item/completed", command("failed", json!("1 failed"))),
            ("item/completed", edit),
            ("item/agentMessage/delta", json!({"threadId": "t", "delta": "Al"})),
            ("item/completed", said("All set")),
            // A helper of its own: its work is not told twice.
            (
                "item/completed",
                json!({"threadId": "other", "item": {"type": "agentMessage", "text": "Mine"}}),
            ),
            ("turn/completed", json!({"threadId": "t", "turn": {"status": "completed"}})),
        ]);
        let told: Vec<_> = r
            .messages
            .iter()
            .map(|m| (m.verb, m.text.as_str(), m.result.as_str(), m.error))
            .collect();
        assert_eq!(
            told,
            [
                (Some(Verb::Run), ran, "1 failed", true),
                (Some(Verb::Edit), "a.ts", "", false),
                (Some(Verb::Write), "b.ts", "", false),
                (Some(Verb::Delete), "old.ts", "", false),
                (None, "All set", "", false),
            ]
        );
        assert!(r.initialized && r.partial.is_empty() && !r.messages.iter().any(|m| m.live));
        assert_eq!((r.session.as_str(), r.model.as_str()), ("t", "gpt-6-luna"));
        let end = Finish { error: false, text: "All set".into(), limit: None, reason: None };
        assert_eq!(r.finish, Some(end));
    }

    #[test]
    fn it_says_how_long_a_command_took_and_the_lines_of_each_file() {
        let item = |item: Value| ("item/completed", json!({"threadId": "t", "item": item}));
        let r = read(&[
            item(
                json!({"type": "commandExecution", "id": "1", "command": "make", "status": "completed",
                "aggregatedOutput": format!("{}done", "x\n".repeat(3000)), "durationMs": 61500}),
            ),
            item(
                json!({"type": "fileChange", "id": "2", "status": "completed", "durationMs": 9, "changes": [
                {"path": r"C:\copy\a.ts", "kind": {"type": "update"}, "diff": "@@ -1,2 +1,3 @@\n-a\n+b\n+c\n d\n"},
                {"path": r"C:\copy\b.ts", "kind": {"type": "add"}, "diff": "x\n\n- y\n"},
                {"path": r"C:\copy\c.ts", "kind": {"type": "delete"}, "diff": "z\n"},
                {"path": r"C:\copy\d.png", "kind": {"type": "update"}, "diff": ""}]}),
            ),
        ]);
        let run = &r.messages[0];
        assert_eq!((run.took, run.lines), (Some(61500), None));
        assert!(run.result.ends_with("done") && run.left_out > 0 && !run.is_cut);
        let lines: Vec<_> = r.messages[1..].iter().map(|m| (m.took, m.lines)).collect();
        let changed = |added, removed| (None, Some(Lines { added, removed }));
        assert_eq!(lines, [changed(2, 1), changed(3, 0), changed(0, 1), (None, None)]);
    }

    #[test]
    fn its_plan_is_a_list_that_comes_whole_each_time() {
        let plan = |states: [&str; 2]| {
            let steps = ["Look", "Write"].into_iter().zip(states);
            let steps: Vec<_> =
                steps.map(|(step, status)| json!({"step": step, "status": status})).collect();
            ("turn/plan/updated", json!({"threadId": "t", "turnId": "1", "plan": steps}))
        };
        let edit = |id: &str| {
            let change = json!([{"path": r"C:\copy\a.ts", "kind": {"type": "update"}}]);
            let item =
                json!({"type": "fileChange", "id": id, "status": "completed", "changes": change});
            ("item/completed", json!({"threadId": "t", "item": item}))
        };
        let mut helper = plan(["completed", "completed"]);
        helper.1["threadId"] = json!("other");
        let r = read(&[
            edit("1"),
            plan(["inProgress", "pending"]),
            edit("2"),
            plan(["completed", "inProgress"]),
            edit("3"),
            // The one of a helper of its own is not this one.
            helper,
        ]);
        let of: Vec<_> = r.messages.iter().map(|m| m.todo.as_deref()).collect();
        assert_eq!(of, [None, Some("1"), Some("2")]);
        let list = r.todos.told(&mut Vec::new());
        assert_eq!(
            list.iter().map(|x| x.state).collect::<Vec<_>>(),
            [TodoState::Done, TodoState::Now]
        );
    }

    #[test]
    #[cfg(windows)]
    fn what_it_only_reads_is_not_told_as_a_command() {
        let ran = |id: &str, script: &str, status: &str| {
            let line = format!(
                r"'C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe' -Command '{script}'"
            );
            let item = json!({"type": "commandExecution", "id": id, "command": line,
                "cwd": r"C:\copy\src", "status": status, "aggregatedOutput": "x"});
            ("item/completed", json!({"threadId": "t", "item": item}))
        };
        let r = read(&[
            ran("1", "Get-Content a.ts; Get-Content ../b.ts", "completed"),
            ran("2", "rg -n total", "completed"),
            ran("3", "Get-Content gone.ts", "failed"),
            ran("4", "Get-Content ../../secret.txt", "completed"),
        ]);
        let told: Vec<_> =
            r.messages.iter().map(|m| (m.verb.unwrap(), m.text.as_str(), m.error)).collect();
        assert_eq!(
            told,
            [
                (Verb::Read, "src/a.ts", false),
                (Verb::Read, "b.ts", false),
                (Verb::Search, "rg -n total", false),
                (Verb::Read, "src/gone.ts", true),
                (Verb::Run, "Get-Content ../../secret.txt", false),
            ]
        );
        assert!(r.messages.iter().all(|m| m.result == "x" && !m.live));
    }

    #[test]
    fn a_denial_says_whose_it_was_and_what_they_asked_for() {
        let item = |status: &str| json!({"threadId": "t", "item": {"type": "commandExecution", "id": "1", "command": "rm a", "status": status}});
        let denied = |id: Value| {
            let message =
                "The person denied this permission. They ask you to do this instead: keep it";
            json!({"threadId": "t", "itemId": id, "message": message})
        };
        for id in [json!("1"), Value::Null] {
            let r = read(&[
                ("item/started", item("inProgress")),
                ("lacrax/denied", denied(id)),
                ("item/completed", item("declined")),
            ]);
            let m = &r.messages[0];
            assert_eq!(
                (m.denied, m.result.as_str(), m.live),
                (Some(Denier::Person), "keep it", false)
            );
        }
    }

    #[test]
    fn only_what_this_turn_used_counts() {
        let used = json!({"threadId": "t", "tokenUsage": {"last": {"inputTokens": 100, "cachedInputTokens": 80, "outputTokens": 5}}});
        let events = [
            ("thread/tokenUsage/updated", used.clone()),
            ("turn/started", json!({"threadId": "t"})),
            ("thread/tokenUsage/updated", used.clone()),
            ("thread/tokenUsage/updated", used),
        ];
        assert_eq!(read(&events).tokens, 50);
    }

    #[test]
    fn how_full_it_is_and_when_it_sums_up() {
        let usage = |last: Value| {
            let usage = json!({"last": last, "total": {"totalTokens": 99999}, "modelContextWindow": 258_400});
            ("thread/tokenUsage/updated", json!({"threadId": "t", "tokenUsage": usage}))
        };
        let item = |at: Value| {
            let item = json!({"type": "contextCompaction", "id": "1", "completedAtMs": at});
            json!({"threadId": "t", "item": item})
        };
        // Before its turn begins it says again what there was, and that is not spent twice.
        let again = usage(json!({"totalTokens": 10507, "inputTokens": 10502, "outputTokens": 5}));
        let r = read(&[again.clone(), ("item/started", item(Value::Null))]);
        assert_eq!((r.used, r.most, r.tokens), (Some(10507), 258_400, 0));
        assert!(r.messages[0].live && r.messages[0].kind == MessageKind::Compacted);
        let r = read(&[
            again,
            ("item/started", item(Value::Null)),
            usage(json!({"totalTokens": 1299})),
            ("item/completed", item(json!(1_798_509_753_138_i64))),
        ]);
        assert_eq!((r.used, r.messages.len()), (Some(1299), 1));
        assert_eq!((r.messages[0].live, r.messages[0].asked_at), (false, 1_798_509_753_138));
    }

    #[test]
    fn running_out_of_plan_is_not_any_other_failure() {
        let ends = |info: Value| {
            let turn = json!({"status": "failed", "error": {"message": "No more", "codexErrorInfo": info}});
            read(&[("turn/completed", json!({"threadId": "t", "turn": turn}))]).finish.unwrap()
        };
        assert_eq!(ends(json!("usageLimitExceeded")).limit, Some(Limit::default()));
        let other = ends(json!("serverOverloaded"));
        assert!(other.error && other.limit.is_none() && other.text == "No more");
    }

    #[test]
    fn the_end_brings_the_window_that_ran_out() {
        let window = |used: u32, resets_at: u32| json!({"usedPercent": used, "windowDurationMins": 300, "resetsAt": resets_at});
        let told = |primary: Value, secondary: Value| {
            let limits = json!({"limitId": "codex", "primary": primary, "secondary": secondary});
            ("account/rateLimits/updated", json!({"rateLimits": limits}))
        };
        let end = |events: &[(&str, Value)]| {
            let mut r = read(events);
            // The figures of the account take them away as they come.
            r.new_limits();
            let error = json!({"message": "No more", "codexErrorInfo": "usageLimitExceeded"});
            let turn = json!({"threadId": "t", "turn": {"status": "failed", "error": error}});
            on_event(&mut r, &json!({"method": "turn/completed", "params": turn}));
            r.finish.unwrap().limit.unwrap().resets_at
        };
        assert_eq!(end(&[told(window(100, 7), window(40, 9))]), 7000);
        assert_eq!(end(&[told(window(100, 7), window(100, 9))]), 9000);
        assert_eq!(end(&[told(window(60, 7), window(40, 9))]), 0);
    }
}
