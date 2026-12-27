//! What the events of a turn of Claude Code mean.

use crate::{
    ai::{Ai, EventReader, Finish, Limit, Message, Verb, permissions, said_in},
    common::{as_list, as_text, relative_path, truncate_text},
};
use serde_json::Value;
use std::path::Path;

pub(crate) fn on_event(r: &mut EventReader, e: &Value) {
    // What subagents do stays out of the conversation.
    if e["parent_tool_use_id"].is_string() {
        return;
    }
    if matches!(e["type"].as_str(), Some("assistant" | "user")) && e["error"].is_null() {
        r.kept.extend(e["uuid"].as_str().map(str::to_owned));
    }
    match as_text(&e["type"]) {
        "system" if e["subtype"] == "init" => {
            r.initialized = true;
            r.model = as_text(&e["model"]).into();
            r.session = as_text(&e["session_id"]).into();
        }
        "stream_event" => {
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
            said.filter(|c| c["type"] == "tool_result").for_each(|c| end_action(r, c));
        }
        "rate_limit_event" => know_limits(r, &e["rate_limit_info"]),
        "result" => finish(r, e),
        _ => {}
    }
}

/// Its words, and the actions that it begins.
fn hear(r: &mut EventReader, e: &Value) {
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
            "tool_use" => {
                let (verb, what) = describe_action(&r.folder, as_text(&c["name"]), &c["input"]);
                r.messages.push(Message::begins(as_text(&c["id"]), verb, what));
            }
            _ => {}
        }
    }
}

/// How one of them went, or who did not allow it.
fn end_action(r: &mut EventReader, c: &Value) {
    // Without one it is of no action: a text has none either, and is not taken for it.
    let id = &c["tool_use_id"];
    let Some(m) = r.messages.iter_mut().rfind(|m| *id == *m.id) else { return };
    m.live = false;
    m.error = c["is_error"] == true;
    let result = text_of(&c["content"]);
    let denial = permissions::denial(&result).filter(|_| m.error);
    m.denied = denial.map(|(who, _)| who);
    m.result = truncate_text(denial.map_or(result.as_str(), |(_, asked)| asked), 4000);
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
    r.partial.clear();
    let errors: Vec<_> = as_list(&e["errors"]).filter_map(Value::as_str).collect();
    let text = e["result"].as_str().map_or_else(|| errors.join("\n"), str::to_owned);
    let error = e["is_error"] == true || e["subtype"] != "success";
    let limit = r.spent.take().filter(|_| error);
    let reason = (error && r.signed_out).then(|| Ai::Claude.signed_out());
    r.finish = Some(Finish { error, text, limit, reason });
}

/// In its copy, or in the skills of its own agent, which is next to the copies.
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
    use crate::common::TestFolder;
    use serde_json::json;

    #[test]
    fn a_figure_of_the_plan_is_told_once() {
        let folder = TestFolder::new();
        let file = folder.join("events.jsonl");
        let limit = r#"{"type":"rate_limit_event","rate_limit_info":{"unifiedWindows":{"five_hour":{"utilization":0.3}}}}"#;
        let mut reader = EventReader::new(Ai::Claude, "");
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

    #[test]
    fn a_turn_without_limit_says_which_one_and_when_it_is_back() {
        let events = |lines: &[Value]| {
            let mut r = EventReader::new(Ai::Claude, "");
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
