//! What fills a conversation, asked of a Claude that does not go on with it.

use super::control::Control;
use crate::{
    ai::{Context, ContextKind, ContextPart, FEWEST, Kept, RULES},
    common::{Reason, Res, as_list, as_text},
};
use serde_json::{Value, json};
use std::path::Path;

fn kind_of(id: &str) -> ContextKind {
    match id {
        "messages" => ContextKind::Talk,
        id if id.contains("tools") => ContextKind::Tools,
        _ => ContextKind::Rules,
    }
}

fn read(answer: &Value) -> Context {
    let mut parts = [ContextKind::Talk, ContextKind::Tools, ContextKind::Rules]
        .map(|kind| ContextPart { kind, tokens: 0 });
    // The rest of them is room: free, kept apart, or for tools that are not there yet.
    for c in as_list(&answer["categories"]).filter(|c| c["kind"] == "used") {
        let kind = kind_of(as_text(&c["id"]));
        let part = parts.iter_mut().find(|p| p.kind == kind);
        part.into_iter().for_each(|p| p.tokens += c["tokens"].as_u64().unwrap_or(0));
    }
    let number = |key: &str| answer[key].as_u64().unwrap_or(0);
    let parts = parts.into_iter().filter(|p| p.tokens > 0).collect();
    Context { used: number("totalTokens"), limit: number("maxTokens"), most: 0, parts }
}

pub fn context(claude: &Path, of: &Kept) -> Res<Context> {
    let limit = of.compact_at.max(FEWEST).to_string();
    let rules = of.rules.map(|path| path.to_string_lossy());
    let mut more = match &rules {
        Some(path) => vec!["--append-system-prompt-file", path],
        None => vec!["--append-system-prompt", RULES],
    };
    if !of.session.is_empty() {
        more.extend(["--resume", of.session]);
    }
    if !of.forks_at.is_empty() {
        more.extend(["--resume-session-at", of.forks_at, "--fork-session"]);
    }
    if !of.model.is_empty() {
        more.extend(["--model", of.model]);
    }
    if of.compact_at > 0 {
        more.extend(["--autocompact", &limit]);
    }
    let control = Control::open(claude, of.folder, &more)?;
    control.say(&json!({"type": "control_request", "request_id": "context",
        "request": {"subtype": "get_context_usage"}}));
    while let Some(v) = control.next() {
        let answer = &v["response"];
        if v["type"] == "control_response" {
            let is_known = answer["subtype"] == "success";
            let why = Reason::ClaudeError.with(as_text(&answer["error"]));
            return if is_known { Ok(read(&answer["response"])) } else { Err(why) };
        }
    }
    Err(Reason::ClaudeSilent.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_fills_it_is_told_in_three_parts_that_add_up() {
        let c = read(&json!({"totalTokens": 57878, "maxTokens": 200_000, "categories": [
            {"id": "system_prompt", "tokens": 3489, "kind": "used"},
            {"id": "system_tools", "tokens": 17644, "kind": "used"},
            {"id": "mcp_tools_deferred", "tokens": 224, "kind": "deferred"},
            {"id": "memory_files", "tokens": 254, "kind": "used"},
            {"id": "skills", "tokens": 9982, "kind": "used"},
            {"id": "messages", "tokens": 26509, "kind": "used"},
            {"id": "autocompact_buffer", "tokens": 33000, "kind": "buffer"},
            {"id": "free_space", "tokens": 109_122, "kind": "free"}]}));
        let parts: Vec<_> = c.parts.iter().map(|p| (p.kind, p.tokens)).collect();
        let expected =
            [(ContextKind::Talk, 26509), (ContextKind::Tools, 17644), (ContextKind::Rules, 13725)];
        assert_eq!(parts, expected);
        assert_eq!((c.used, c.limit), (57878, 200_000));
        assert_eq!(c.used, c.parts.iter().map(|p| p.tokens).sum::<u64>());
        assert_eq!(read(&Value::Null), Context::default());
    }
}
