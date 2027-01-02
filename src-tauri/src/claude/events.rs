//! What the events of a turn of Claude Code mean.

use crate::{
    ai::{Ai, EventReader, Finish, Left, Limit, Lines, Message, Verb, permissions, said_in},
    common::{as_list, as_moment, as_text, relative_path},
};
use serde_json::Value;
use std::path::Path;

pub(crate) fn on_event(r: &mut EventReader, e: &Value) {
    // What subagents do stays out of the conversation.
    if e["parent_tool_use_id"].is_string() {
        return;
    }
    // What its program says by itself is not in its history, and nobody can go back to it.
    let is_kept = e["error"].is_null() && e["message"]["model"] != "<synthetic>";
    if matches!(e["type"].as_str(), Some("assistant" | "user")) && is_kept {
        r.kept.extend(e["uuid"].as_str().map(str::to_owned));
    }
    if matches!(e["type"].as_str(), Some("assistant" | "user" | "stream_event")) {
        r.goes_on();
    }
    match as_text(&e["type"]) {
        "system" if e["subtype"] == "background_tasks_changed" => know_left(r, &e["tasks"]),
        "system" if e["subtype"] == "task_started" => {
            if let Some(x) = r.left.iter_mut().find(|x| e["task_id"] == *x.id) {
                x.action = as_text(&e["tool_use_id"]).into();
                r.has_new_left = true;
            }
        }
        "system" if e["subtype"] == "init" => {
            r.initialized = true;
            r.model = as_text(&e["model"]).into();
            r.session = as_text(&e["session_id"]).into();
        }
        "system" if e["subtype"] == "status" => {
            if e["status"] == "compacting" {
                r.compacts();
            } else if e["compact_result"] == "failed" {
                let at = as_moment(&e["written_at"]).unwrap_or(0);
                r.has_compacted(at, Some(as_text(&e["compact_error"])));
            }
        }
        "system" if e["subtype"] == "compact_boundary" => {
            r.has_compacted(as_moment(&e["written_at"]).unwrap_or(0), None);
        }
        "stream_event" => {
            fill(r, &e["event"]["usage"]);
            if let Some(t) = e["event"]["delta"]["text"].as_str() {
                r.answered = true;
                r.partial.push_str(t);
            }
        }
        // Said by the program and not by its AI: the window tells it with its own words.
        "assistant" if e["error"] == "authentication_failed" => r.signed_out = true,
        "assistant" => hear(r, e),
        "user" => {
            let said = as_list(&e["message"]["content"]);
            let ends: Vec<_> = said.filter(|c| c["type"] == "tool_result").collect();
            // It comes once: with several of them, nobody says of which one it is.
            let came = if ends.len() == 1 { &e["tool_use_result"] } else { &Value::Null };
            ends.into_iter().for_each(|c| end_action(r, c, came));
        }
        "rate_limit_event" => know_limits(r, &e["rate_limit_info"]),
        "result" => {
            finish(r, e);
            r.answers_now();
        }
        _ => {}
    }
}

/// What goes on by itself, each time all of it: a command, or a helper at work.
fn know_left(r: &mut EventReader, all: &Value) {
    let before = std::mem::take(&mut r.left);
    let known = |id: &str| before.iter().find(|x| x.id == id).cloned().unwrap_or_default();
    let now = as_list(all).map(|x| Left {
        id: as_text(&x["task_id"]).into(),
        is_command: x["task_type"] == "local_bash",
        name: as_text(&x["description"]).into(),
        since: x["start_time"].as_i64().unwrap_or(0),
        ..known(as_text(&x["task_id"]))
    });
    r.left = now.collect();
    r.has_new_left = true;
}

/// Where Claude Code leaves what a command says, by what it says as that begins.
fn output_of(result: &str) -> Option<&str> {
    let path = result.split_once("Output is being written to: ")?.1;
    Some(&path[..path.find(".output")? + ".output".len()])
}

/// All that went into its last answer, and that answer: what the conversation takes now.
fn fill(r: &mut EventReader, usage: &Value) {
    let count = |key: &str| usage[key].as_u64().unwrap_or(0);
    let read = ["input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens"];
    let read: u64 = read.map(count).iter().sum();
    if read > 0 {
        r.used = Some(read + count("output_tokens"));
    }
}

/// Its words, and the actions that it begins.
fn hear(r: &mut EventReader, e: &Value) {
    fill(r, &e["message"]["usage"]);
    r.answered |= e["error"].is_null();
    let content = &e["message"]["content"];
    let is_of_the_plan = |c: &Value| as_text(&c["text"]).contains("hit your");
    // Of the server in a hurry it says the same error, and that one is not of the plan.
    if e["error"] == "rate_limit" && r.spent.is_none() && as_list(content).any(is_of_the_plan) {
        r.spent = Some(Limit::default());
    }
    for c in as_list(content) {
        match as_text(&c["type"]) {
            "text" => r.says(as_text(&c["text"])),
            "tool_use" if is_of_its_own(r, c) => {}
            "tool_use" => {
                let (verb, what) = describe_action(&r.folder, as_text(&c["name"]), &c["input"]);
                let about =
                    if verb == Verb::Run { as_text(&c["input"]["description"]) } else { "" };
                let begun = Message::begins(as_text(&c["id"]), verb, what);
                r.tell(Message { about: about.trim().into(), ..begun });
            }
            _ => {}
        }
    }
}

/// What it does only to keep its list, or to find its own tools: it is not work to be told.
fn is_of_its_own(r: &mut EventReader, c: &Value) -> bool {
    let input = &c["input"];
    match as_text(&c["name"]) {
        "TaskCreate" => r.todos.add(as_text(&c["id"]), as_text(&input["subject"])),
        "TaskUpdate" => {
            let (state, text) = (input["status"].as_str(), input["subject"].as_str());
            r.todos.mark(as_text(&input["taskId"]), state, text);
        }
        // The same list, in those that are told to keep it as before.
        "TodoWrite" => {
            let all = as_list(&input["todos"]);
            r.todos.set(all.map(|x| (as_text(&x["content"]), as_text(&x["status"]))));
        }
        "TaskList" | "TaskGet" | "ToolSearch" => {}
        _ => return false,
    }
    true
}

/// Its number, which comes apart or, with several at once, only in words: "Task #1 created".
fn number_of(said: &str, came: &Value) -> Option<String> {
    let apart = came["task"]["id"].as_str().map(str::to_owned);
    apart.or_else(|| {
        let after = said.split_once('#')?.1;
        let end = after.find(|c: char| !c.is_ascii_digit()).unwrap_or(after.len());
        Some(after[..end].to_owned()).filter(|n| !n.is_empty())
    })
}

/// How Claude Code starts what it says of an output that was too long for it to bring.
const TOO_LONG: &str = "<persisted-output>";

/// How one of them went, or who did not allow it. `came` is the same, as its tool tells it.
fn end_action(r: &mut EventReader, c: &Value, came: &Value) {
    // Without one it is of no action: a text has none either, and is not taken for it.
    let id = &c["tool_use_id"];
    let result = text_of(&c["content"]);
    let number = || number_of(&result, came).filter(|_| c["is_error"] != true);
    if r.todos.is_made(as_text(id), number) {
        return;
    }
    if let Some(x) = r.left.iter_mut().find(|x| !x.action.is_empty() && *id == *x.action)
        && let Some(output) = output_of(&result)
    {
        x.output = output.into();
        r.has_new_left = true;
    }
    let Some(m) = r.messages.iter_mut().rfind(|m| *id == *m.id) else { return };
    m.live = false;
    m.error = c["is_error"] == true;
    let denial = permissions::denial(&result).filter(|_| m.error);
    m.denied = denial.map(|(who, _)| who);
    m.lines = lines_of(came);
    match (denial, result.strip_prefix(TOO_LONG)) {
        (Some((_, asked)), _) => m.brings(asked),
        (None, Some(note)) => {
            let note = note.trim_end().trim_end_matches("</persisted-output>").trim();
            m.brings_the_start(came["stdout"].as_str().unwrap_or(note));
        }
        (None, None) => m.brings(&result),
    }
}

/// Of a file that was there, by what changed in it. A new one came in whole.
fn lines_of(came: &Value) -> Option<Lines> {
    if came["type"] == "create" {
        let added = came["content"].as_str()?.lines().count() as u32;
        return Some(Lines { added, removed: 0 });
    }
    let hunks = came["structuredPatch"].as_array().filter(|hunks| !hunks.is_empty())?;
    let lines = hunks.iter().flat_map(|hunk| as_list(&hunk["lines"]));
    Some(Lines::of(lines.filter_map(Value::as_str)))
}

fn know_limits(r: &mut EventReader, info: &Value) {
    let window = |(key, kind): (&str, &str)| {
        let v = &info["unifiedWindows"][key];
        Some(Limit::new(kind, v["utilization"].as_f64()? * 100.0, moment(v)))
    };
    let known = [("five_hour", "session"), ("seven_day", "weekly_all")];
    r.limits = known.into_iter().filter_map(window).collect();
    r.spent = (info["status"] == "rejected").then(|| {
        let resets_at = moment(info);
        let which = r.limits.iter().find(|l| resets_at > 0 && l.resets_at == resets_at);
        Limit::new(which.map_or("", |l| &l.kind), 100.0, resets_at)
    });
}

fn finish(r: &mut EventReader, e: &Value) {
    let used = |k: &str| e["usage"][k].as_u64().unwrap_or(0);
    r.tokens += used("input_tokens") + used("cache_creation_input_tokens") + used("output_tokens");
    r.most = e["modelUsage"][&r.model]["contextWindow"].as_u64().unwrap_or(r.most);
    r.partial.clear();
    let errors: Vec<_> = as_list(&e["errors"]).filter_map(Value::as_str).collect();
    let text = e["result"].as_str().map_or_else(|| errors.join("\n"), str::to_owned);
    let error = e["is_error"] == true || e["subtype"] != "success";
    let limit = r.spent.take().filter(|_| error);
    let reason = (error && r.signed_out).then(|| Ai::CLAUDE.signed_out());
    r.finish = Some(Finish { error, text, limit, reason });
}

/// In its folder, or in the skills of its own agent, which is in the one of Lacrax.
fn place(folder: &str, path: &str) -> String {
    let home = Path::new(folder).ancestors().nth(3).unwrap_or(Path::new(""));
    let own = relative_path(&home.join("crew").to_string_lossy(), path);
    let is_own = own != relative_path("", path);
    match own.split_once('/').filter(|_| is_own) {
        Some((_, skill)) if skill.starts_with("skills/") => skill.to_owned(),
        _ => relative_path(folder, path),
    }
}

/// Claude Code does not say for which one it asks, but it says what it is.
pub(crate) fn is_about(asked: &Value, folder: &str, action: &Message) -> bool {
    let (verb, text) = describe_action(folder, as_text(&asked["tool_name"]), &asked["tool_input"]);
    action.verb == Some(verb) && action.text == text
}

fn describe_action(folder: &str, name: &str, e: &Value) -> (Verb, String) {
    let t = |k: &str| as_text(&e[k]).to_owned();
    let path = |k: &str| place(folder, &t(k));
    match name {
        "Read" => (Verb::Read, path("file_path")),
        "Edit" | "MultiEdit" => (Verb::Edit, path("file_path")),
        "NotebookEdit" => (Verb::Edit, path("notebook_path")),
        "Write" => (Verb::Write, path("file_path")),
        "Bash" | "PowerShell" => (Verb::Run, t("command")),
        "Glob" | "Grep" => (Verb::Search, t("pattern")),
        "WebFetch" => (Verb::Open, t("url")),
        "WebSearch" => (Verb::Search, t("query")),
        "Agent" | "Task" => (Verb::Delegate, t("description")),
        "Skill" => (Verb::Use, t("skill")),
        "ExitPlanMode" => (Verb::Propose, String::new()),
        _ => (Verb::Use, name.replace("mcp__", "").replace("__", " ")),
    }
}

/// In milliseconds, or 0 if it was not said.
fn moment(v: &Value) -> i64 {
    v["resetsAt"].as_i64().unwrap_or(0) * 1000
}

fn text_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        parts => said_in(parts),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ai::{MessageKind, TodoState},
        common::TestFolder,
    };
    use serde_json::json;

    fn read(events: &[Value]) -> EventReader {
        let mut r = EventReader::new(Ai::CLAUDE, "");
        on_event(&mut r, &json!({"type": "system", "subtype": "init", "model": "m"}));
        events.iter().for_each(|e| on_event(&mut r, e));
        r
    }

    #[test]
    fn how_full_it_is_comes_with_each_answer_and_is_not_known_after_summing_up() {
        let usage = |out: u64| {
            json!({"input_tokens": 2, "cache_creation_input_tokens": 6336,
                "cache_read_input_tokens": 51536, "output_tokens": out})
        };
        let answer = json!({"type": "assistant", "uuid": "a", "message": {"usage": usage(5), "content": []}});
        let ends =
            json!({"type": "stream_event", "event": {"type": "message_delta", "usage": usage(50)}});
        // The one of a helper is of another conversation.
        let mut helper = answer.clone();
        helper["parent_tool_use_id"] = json!("t1");
        helper["message"]["usage"]["input_tokens"] = json!(9);
        let result = json!({"type": "result", "subtype": "success", "usage": usage(50),
            "modelUsage": {"other": {"contextWindow": 200_000}, "m": {"contextWindow": 1_000_000}}});
        let r = read(&[answer.clone(), ends.clone(), helper, result]);
        assert_eq!((r.used, r.most), (Some(57924), 1_000_000));
        let done = json!({"type": "system", "subtype": "compact_boundary", "written_at": "2026-12-29T02:00:09.561Z"});
        assert_eq!(read(&[answer.clone(), done.clone()]).used, Some(0));
        assert_eq!(read(&[done, answer]).used, Some(57879));
        assert_eq!(read(&[]).used, None);
    }

    #[test]
    fn it_says_when_it_sums_up_and_when_it_cannot() {
        let begins = json!({"type": "system", "subtype": "status", "status": "compacting"});
        let ends = json!({"type": "system", "subtype": "compact_boundary", "written_at": "2026-12-29T02:00:09.561Z"});
        let told = |events: &[Value]| {
            let r = read(events);
            r.messages.iter().map(|m| (m.kind, m.live, m.error, m.asked_at)).collect::<Vec<_>>()
        };
        let line = |live, error, at| (MessageKind::Compacted, live, error, at);
        // It says more than once that it is on it.
        assert_eq!(told(&[begins.clone(), begins.clone()]), [line(true, false, 0)]);
        let at = 1_798_509_609_561;
        assert_eq!(told(&[begins.clone(), ends.clone()]), [line(false, false, at)]);
        // An older one only says that it did it.
        assert_eq!(
            told(&[ends.clone(), begins.clone()]),
            [line(false, false, at), line(true, false, 0)]
        );
        let cannot = json!({"type": "system", "subtype": "status", "status": null, "compact_result": "failed",
            "compact_error": "Not enough messages to compact.", "written_at": "2026-12-29T02:00:09.561Z"});
        let r = read(&[
            begins,
            cannot,
            json!({"type": "assistant", "uuid": "a", "message": {"model": "<synthetic>", "content": []}}),
        ]);
        assert_eq!(r.messages[0].text, "Not enough messages to compact.");
        assert!(r.messages[0].error && r.used.is_none());
        assert!(r.kept.is_empty(), "it is not in its history: nobody could go back to it");
    }

    #[test]
    fn a_figure_of_the_plan_is_told_once() {
        let folder = TestFolder::new();
        let file = folder.join("events.jsonl");
        let limit = r#"{"type":"rate_limit_event","rate_limit_info":{"unifiedWindows":{"five_hour":{"utilization":0.3}}}}"#;
        let mut reader = EventReader::new(Ai::CLAUDE, "");
        std::fs::write(&file, format!("{limit}\n")).unwrap();
        assert!(reader.read(&file));
        assert_eq!(reader.new_limits(), [Limit::new("session", 30.0, 0)]);
        // More of the same task, with no figure: the one before may already be old.
        std::fs::write(&file, format!("{limit}\n{{\"type\":\"system\"}}\n")).unwrap();
        assert!(reader.read(&file));
        assert!(reader.new_limits().is_empty());
    }

    #[test]
    fn an_edit_names_its_file_also_in_a_notebook() {
        for (tool, key) in [("Edit", "file_path"), ("NotebookEdit", "notebook_path")] {
            let action = describe_action("C:/copy", tool, &serde_json::json!({key: "C:/copy/a.x"}));
            assert_eq!(action, (Verb::Edit, "a.x".to_owned()), "{tool}");
        }
    }

    #[test]
    fn a_document_of_its_own_agent_is_named_as_in_the_agent() {
        let folder = "C:/home/worktrees/1/a-task";
        for (path, told) in [
            ("C:\\home\\crew\\1\\skills\\post\\how.md", "skills/post/how.md"),
            ("C:/home/crew/1/hooks/a.mjs", "C:/home/crew/1/hooks/a.mjs"),
            ("C:/home/worktrees/1/a-task/skills/a.md", "skills/a.md"),
            ("C:/skills/a.md", "C:/skills/a.md"),
        ] {
            let action = describe_action(folder, "Read", &json!({"file_path": path}));
            assert_eq!(action, (Verb::Read, told.to_owned()));
        }
    }

    /// An action of that tool, and what came back of it.
    fn done(tool: &str, input: Value, content: &str, came: Value) -> Message {
        let mut r = EventReader::new(Ai::CLAUDE, "C:/copy");
        let asks = json!([{"type": "tool_use", "id": "1", "name": tool, "input": input}]);
        let ends = json!([{"type": "tool_result", "tool_use_id": "1", "content": content}]);
        on_event(&mut r, &json!({"type": "assistant", "message": {"content": asks}}));
        let user = json!({"type": "user", "message": {"content": ends}, "tool_use_result": came});
        on_event(&mut r, &user);
        r.messages.remove(0)
    }

    #[test]
    fn its_list_is_told_apart_and_says_what_each_thing_was_for() {
        let mut r = EventReader::new(Ai::CLAUDE, "C:/copy");
        let mut asks = |id: &str, name: &str, input: Value| {
            let c = json!([{"type": "tool_use", "id": id, "name": name, "input": input}]);
            on_event(&mut r, &json!({"type": "assistant", "message": {"content": c}}));
        };
        asks("t0", "ToolSearch", json!({"query": "select:TaskCreate,TaskUpdate"}));
        asks("t1", "Read", json!({"file_path": "C:/copy/a.ts"}));
        for (id, subject) in [("t2", "Look"), ("t3", "Write"), ("t4", "Test")] {
            asks(id, "TaskCreate", json!({"subject": subject, "description": "x"}));
        }
        let came = |id: &str, text: &str, is_error: bool| json!({"type": "tool_result", "tool_use_id": id, "content": text, "is_error": is_error});
        // One says its number apart. Several at once, only in words.
        let first = json!([came("t2", "Task #1 created successfully: Look", false)]);
        on_event(
            &mut r,
            &json!({"type": "user", "message": {"content": first}, "tool_use_result": {"task": {"id": "1"}}}),
        );
        let rest = json!([
            came("t3", "Task #2 created successfully: Write", false),
            came("t4", "Error #7", true)
        ]);
        on_event(&mut r, &json!({"type": "user", "message": {"content": rest}}));
        // As it really does it: the marks and the next action, all in one message.
        let marks = |id: &str, state: &str| json!({"type": "tool_use", "id": "m", "name": "TaskUpdate", "input": {"taskId": id, "status": state}});
        let edit = json!({"type": "tool_use", "id": "t5", "name": "Edit", "input": {"file_path": "C:/copy/a.ts"}});
        let all = json!([marks("1", "completed"), marks("2", "in_progress"), edit]);
        on_event(&mut r, &json!({"type": "assistant", "message": {"content": all}}));
        r.says("Half of it");
        let told: Vec<_> =
            r.messages.iter().map(|m| (m.text.as_str(), m.todo.as_deref())).collect();
        assert_eq!(told, [("a.ts", None), ("a.ts", Some("2")), ("Half of it", Some("2"))]);
        let list = r.todos.told(&mut Vec::new());
        let list: Vec<_> = list.iter().map(|x| (x.text.as_str(), x.state)).collect();
        assert_eq!(list, [("Look", TodoState::Done), ("Write", TodoState::Now)]);
    }

    #[test]
    fn a_list_that_comes_whole_each_time_is_the_same_list() {
        let mut r = EventReader::new(Ai::CLAUDE, "");
        for state in ["pending", "in_progress"] {
            let todos = json!([{"content": "Look", "status": state, "activeForm": "Looking"}]);
            let c = json!([{"type": "tool_use", "id": "1", "name": "TodoWrite", "input": {"todos": todos}}]);
            on_event(&mut r, &json!({"type": "assistant", "message": {"content": c}}));
        }
        let list = r.todos.told(&mut Vec::new());
        assert_eq!((list.len(), list[0].state), (1, TodoState::Now));
        assert!(r.messages.is_empty() && r.doing().is_none());
    }

    #[test]
    fn a_change_says_how_many_lines_came_in_and_went() {
        let lines = |tool: &str, came: Value| {
            done(tool, json!({"file_path": "C:/copy/a.ts"}), "Updated", came).lines
        };
        let hunk = |lines: Value| json!({"oldStart": 1, "newStart": 1, "lines": lines});
        let patch =
            json!([hunk(json!([" a", "-b", "+c", "+d"])), hunk(json!(["-- e", "\\ No newline"]))]);
        let edited = Some(Lines { added: 2, removed: 2 });
        assert_eq!(lines("Edit", json!({"structuredPatch": patch})), edited);
        // A new file has nothing to be compared with: all of it came in.
        let new = json!({"type": "create", "content": "one\n\nthree\n", "structuredPatch": []});
        assert_eq!(lines("Write", new), Some(Lines { added: 3, removed: 0 }));
        // It could not be compared, or it does not say: nobody makes up a figure.
        assert_eq!(lines("Write", json!({"type": "update", "structuredPatch": []})), None);
        assert_eq!(lines("Edit", json!("Error: String to replace not found")), None);
        assert_eq!(lines("Edit", Value::Null), None);
    }

    #[test]
    fn of_a_long_output_what_is_kept_is_its_end() {
        let ran = |content: &str, came: Value| {
            let m = done("Bash", json!({"command": "npm test"}), content, came);
            (m.result, m.left_out, m.is_cut)
        };
        assert_eq!(ran("1 passed", Value::Null), ("1 passed".into(), 0, false));
        let (kept, before, is_cut) = ran(&format!("{}6 passed", "x\n".repeat(3000)), Value::Null);
        assert!(kept.ends_with("x\n6 passed") && kept.chars().count() <= 4000);
        assert_eq!((before, is_cut), (3000 - kept.matches('x').count() as u32, false));
        // Of one that is even longer it only brings the start, inside of a note of its own.
        let note = "<persisted-output>\nOutput too large (34.3KB). Preview:\nfirst\n...\n</persisted-output>";
        let came = json!({"stdout": "first\nsecond", "persistedOutputPath": "C:/x.txt"});
        assert_eq!(ran(note, came), ("first\nsecond".into(), 0, true));
        let bare = ran(note, Value::Null);
        assert!(bare.2 && !bare.0.contains("persisted-output"), "{bare:?}");
    }

    #[test]
    fn a_turn_without_limit_says_which_one_and_when_it_is_back() {
        let events = |lines: &[Value]| {
            let mut r = EventReader::new(Ai::CLAUDE, "");
            lines.iter().for_each(|e| on_event(&mut r, e));
            r.finish.unwrap()
        };
        let window = |status: &str| {
            json!({"type": "rate_limit_event", "rate_limit_info": {
            "status": status, "resetsAt": 1798000000, "unifiedWindows": {
                "five_hour": {"utilization": 1.0, "resetsAt": 1798000000},
                "seven_day": {"utilization": 0.4, "resetsAt": 1798400000}}}})
        };
        let end = |error: bool| json!({"type": "result", "subtype": "success", "is_error": error, "result": "x"});
        let spent = Limit::new("session", 100.0, 1_798_000_000_000);
        assert_eq!(events(&[window("rejected"), end(true)]).limit, Some(spent));
        // It went through anyway, or it failed because of something else.
        assert_eq!(events(&[window("rejected"), end(false)]).limit, None);
        assert_eq!(events(&[window("rejected"), window("allowed"), end(true)]).limit, None);
        assert_eq!(events(&[end(true)]).limit, None);
        let says = |text: &str| {
            json!({"type": "assistant", "error": "rate_limit",
            "message": {"content": [{"type": "text", "text": text}]}})
        };
        let unknown = events(&[says("You've hit your weekly limit"), end(true)]).limit;
        assert_eq!(unknown, Some(Limit::default()));
        let busy = says("Server is temporarily limiting requests");
        assert_eq!(events(&[busy, end(true)]).limit, None);
    }
}
