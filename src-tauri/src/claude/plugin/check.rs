//! What fits in an agent, and what is refused in it.

use super::{
    Files, HOOKS, INSTRUCTIONS, LONGEST, MANIFEST, MOST_FILES, SERVERS, invalid, is_unsafe,
};
use crate::{claude::pieces::split_header, common::Res};
use serde_json::Value;
use std::collections::HashSet;

/// What a header can say. Others would give it tools without asking, or run something.
const OF_A_SKILL: [&str; 9] = [
    "name",
    "description",
    "when_to_use",
    "argument-hint",
    "disable-model-invocation",
    "user-invocable",
    "license",
    "metadata",
    "compatibility",
];
const OF_A_HELPER: [&str; 6] =
    ["name", "description", "tools", "disallowedTools", "model", "color"];
/// None of them answers a permission: that one is only of the person.
const EVENTS: [&str; 9] = [
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "SubagentStop",
    "PreCompact",
    "Stop",
    "SessionEnd",
];
/// With these words a hook allows what Lacrax would ask, or changes it after it was read.
const ALLOWS: [&str; 5] =
    ["permissionDecision", "updatedInput", "PermissionRequest", "\"approve\"", "'approve'"];

/// A name that means the same everywhere, and that Windows does not take for a device.
fn is_name(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or_default().to_ascii_lowercase();
    let is_port = stem.len() == 4
        && (stem.starts_with("com") || stem.starts_with("lpt"))
        && stem.ends_with(|c: char| c.is_ascii_digit());
    let is_device = is_port || ["con", "prn", "aux", "nul"].contains(&&*stem);
    !is_device
        && (1..=64).contains(&part.len())
        && !part.starts_with('.')
        && !part.ends_with('.')
        && part.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

pub(super) fn has_a_place(path: &str) -> bool {
    match path.split('/').collect::<Vec<_>>().as_slice() {
        [file] => [INSTRUCTIONS, SERVERS].contains(file),
        ["agents", file] => is_name(file) && file.ends_with(".md"),
        ["hooks" | "scripts", file] => is_name(file),
        ["skills", rest @ ..] => (2..=5).contains(&rest.len()) && rest.iter().all(|p| is_name(p)),
        _ => false,
    }
}

fn is_skill(path: &str) -> bool {
    path.rsplit('/').next().is_some_and(|name| name.eq_ignore_ascii_case("SKILL.md"))
}

/// Without asking the person, only what they approve can act: its hooks and its servers.
pub fn check(files: &Files) -> Res<()> {
    let mut seen = HashSet::new();
    let how = files.get(INSTRUCTIONS).is_some_and(|text| !text.trim().is_empty());
    if !how || files.len() > MOST_FILES {
        return Err(invalid(INSTRUCTIONS));
    }
    for (path, text) in files {
        // A line that only some readers see as one could hide what comes after it.
        let is_odd =
            |c: char| (c.is_control() && c != '\n' && c != '\t') || "\u{2028}\u{2029}".contains(c);
        let is_twice = !seen.insert(path.to_ascii_lowercase());
        if !has_a_place(path) || is_twice || text.len() > LONGEST || text.contains(is_odd) {
            return Err(invalid(path));
        }
        if let Some(name) = path.strip_prefix("skills/").and_then(|rest| rest.split('/').next())
            && !files.contains_key(&format!("skills/{name}/SKILL.md"))
        {
            return Err(invalid(path));
        }
        if is_skill(path) {
            // Before anybody reads it, Claude Code would run what goes behind a "!".
            check_header(path, text, &OF_A_SKILL)?;
            if text.contains("!`") || text.contains("```!") {
                return Err(is_unsafe(path));
            }
        }
        if path.starts_with("agents/") {
            check_header(path, text, &OF_A_HELPER)?;
        }
        let is_run = path.starts_with("hooks/") || path.starts_with("scripts/");
        let allows = ALLOWS.iter().any(|word| text.contains(word));
        if is_run && (allows || runs_what_can_change(text)) {
            return Err(is_unsafe(path));
        }
    }
    let read = |path: &str| -> Res<Option<Value>> {
        let Some(text) = files.get(path) else { return Ok(None) };
        serde_json::from_str(text).map(Some).map_err(|_| invalid(path))
    };
    if let Some(hooks) = read(HOOKS)? {
        check_hooks(&hooks)?;
    }
    if let Some(servers) = read(SERVERS)? {
        check_servers(&servers)?;
    }
    Ok(())
}

fn check_header(path: &str, text: &str, known: &[&str]) -> Res<()> {
    let (keys, _) = split_header(text).map_err(|()| invalid(path))?;
    if keys.iter().any(|(key, _)| !known.contains(&&**key)) {
        return Err(is_unsafe(path));
    }
    // Without it, nobody knows when to use it.
    let is_told = keys.iter().any(|(key, value)| key == "description" && !value.is_empty());
    if is_told { Ok(()) } else { Err(invalid(path)) }
}

/// Each value of an object, only if all its keys are known.
fn only<'a>(v: &'a Value, known: &[&str]) -> Option<&'a serde_json::Map<String, Value>> {
    v.as_object().filter(|o| o.keys().all(|k| known.contains(&&**k)))
}

/// The files of a skill are its agent's to change: what runs from there was not approved.
fn runs_what_can_change(text: &str) -> bool {
    text.to_ascii_lowercase().contains("skills")
}

fn check_hooks(v: &Value) -> Res<()> {
    let shaped = || {
        let events = only(v, &["description", "hooks"])?.get("hooks")?.as_object()?;
        let mut all = Vec::new();
        for (event, groups) in events {
            for group in groups.as_array()? {
                group.get("matcher").is_none_or(Value::is_string).then_some(())?;
                let hooks = only(group, &["matcher", "hooks"])?.get("hooks")?.as_array()?;
                all.extend(hooks.iter().map(|h| (event.as_str(), h)));
            }
        }
        Some(all)
    };
    let keys = ["type", "command", "args", "timeout", "statusMessage"];
    for (event, hook) in shaped().ok_or_else(|| invalid(HOOKS))? {
        let is_command = hook["type"] == "command" && hook["command"].is_string();
        let is_known = EVENTS.contains(&event) && only(hook, &keys).is_some();
        if !is_known || !is_command || runs_what_can_change(&hook.to_string()) {
            return Err(is_unsafe(HOOKS));
        }
    }
    Ok(())
}

fn check_servers(v: &Value) -> Res<()> {
    let servers = only(v, &["mcpServers"]).and_then(|v| v.get("mcpServers")?.as_object());
    for (name, server) in servers.ok_or_else(|| invalid(SERVERS))? {
        let keys = ["type", "command", "args", "env", "url", "headers"];
        let is_plain = is_name(name) && only(server, &keys).is_some();
        if !is_plain || server["command"].is_string() == server["url"].is_string() {
            return Err(invalid(SERVERS));
        }
        if runs_what_can_change(&server.to_string()) {
            return Err(is_unsafe(SERVERS));
        }
    }
    Ok(())
}

/// It could name more files, or bring hooks of its own.
pub(super) fn check_manifest(text: &str) -> Res<()> {
    let known = [
        "$schema",
        "name",
        "displayName",
        "version",
        "description",
        "author",
        "homepage",
        "repository",
        "license",
        "keywords",
    ];
    let v: Value = serde_json::from_str(text).map_err(|_| invalid(MANIFEST))?;
    only(&v, &known).map(drop).ok_or_else(|| is_unsafe(MANIFEST))
}
