//! The hook: Claude Code runs it for each permission, and does what it writes.

use crate::{
    ai::{
        Run, diff_lines,
        permissions::{AUTO, Answer, PermissionRequest, RequestKind, ask},
        reads::{Place, Reach, only_looks},
    },
    common::{as_text, relative_path},
};
use serde_json::{Value, json};
use std::{fs, io::Read, path::Path, time::Duration};

/// Entry point of the hook. Writes the decision to stdout.
pub fn hook(run: Option<&String>, seconds: Option<&String>) {
    let decision = match (run, seconds.and_then(|s| s.parse().ok())) {
        (Some(run), Some(secs)) => wait(&Run::new(run), Duration::from_secs(secs)),
        _ => Err("its data is missing".into()),
    }
    .unwrap_or_else(
        |e| json!({"behavior": "deny", "message": format!("Lacrax could not ask for the permission: {e}")}),
    );
    println!(
        "{}",
        json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": decision}})
    );
}

fn wait(run: &Run, deadline: Duration) -> Result<Value, String> {
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text).map_err(|e| e.to_string())?;
    let asked = serde_json::from_str::<Value>(&text).map_err(|e| e.to_string())?;
    if just_looks(run, &asked).unwrap_or(false) {
        return Ok(json!({"behavior": "allow"}));
    }
    Ok(match ask(run, deadline, text.as_bytes(), || false)? {
        Answer::Allowed { always } => {
            // Never with "updatedInput": Claude would look at its rules again, and ask nobody.
            let mut yes = json!({"behavior": "allow"});
            if always {
                // Now, and not with the next message: this turn was opened to ask for everything.
                let mode = json!({"type": "setMode", "mode": AUTO, "destination": "session"});
                yes["updatedPermissions"] = json!([mode]);
            }
            yes
        }
        Answer::Denied(why) => json!({"behavior": "deny", "message": why}),
    })
}

/// Only of PowerShell: Claude Code already knows what looks in Bash. Nothing: it cannot be told.
fn just_looks(run: &Run, asked: &Value) -> Option<bool> {
    // Anywhere else it takes "..\a" as another folder, and the name of a file can have that bar.
    if !cfg!(windows) {
        return None;
    }
    let input = asked["tool_input"].as_object()?;
    let known = ["command", "description", "timeout", "run_in_background"];
    if asked["tool_name"] != "PowerShell" || !input.keys().all(|k| known.contains(&k.as_str())) {
        return None;
    }
    let place: Place = serde_json::from_slice(&fs::read(run.place()).ok()?).ok()?;
    let from = Path::new(asked["cwd"].as_str()?);
    let reach = Reach { folder: &place.folder, given: &place.given, from };
    // Alone, nobody saw what it left in the folder, and git can run it: a hook, or a filter.
    let with_git = asked["permission_mode"].as_str()? != AUTO;
    Some(only_looks(input["command"].as_str()?, &reach, with_git))
}

/// What it asks for, from what Claude Code gave to the hook.
pub fn describe(id: String, asked: &Value, folder: &Path) -> PermissionRequest {
    let (tool, e) = (asked["tool_name"].as_str().unwrap_or("tool"), &asked["tool_input"]);
    let t = |k: &str| as_text(&e[k]).to_owned();
    let path = || relative_path(&folder.to_string_lossy(), &t("file_path"));
    let (kind, code, detail) = match tool {
        "Bash" | "PowerShell" => (RequestKind::Command, t("command"), t("description")),
        "Edit" => (RequestKind::Edit, diff_lines(&t("old_string"), &t("new_string")), path()),
        "Write" => (RequestKind::Write, diff_lines("", &t("content")), path()),
        "Read" => (RequestKind::Read, path(), String::new()),
        "WebFetch" => (RequestKind::WebPage, t("url"), t("prompt")),
        "WebSearch" => (RequestKind::WebSearch, t("query"), String::new()),
        "ExitPlanMode" => (RequestKind::Plan, t("plan"), String::new()),
        _ => (
            RequestKind::Tool,
            serde_json::to_string_pretty(e).unwrap_or_default(),
            tool.to_owned(),
        ),
    };
    // Claude may take a "true" written as text: when in doubt, the person is told.
    let one = matches!(&e["replace_all"], Value::Null | Value::Bool(false))
        || e["replace_all"] == "false";
    let everywhere = kind == RequestKind::Edit && !one;
    let request = PermissionRequest::new(id, kind, code, detail);
    PermissionRequest { everywhere, ..request }.asked_in(as_text(&asked["permission_mode"]))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    use crate::common::TestFolder;

    fn asked(tool: &str, input: Value) -> Value {
        json!({"tool_name": tool, "tool_input": input})
    }

    #[test]
    #[cfg(windows)]
    fn only_what_plainly_looks_goes_on_and_only_if_it_is_known_where_it_can() {
        let all = TestFolder::new();
        let (folder, run) = (all.join("shop"), Run::new(all.join("run")));
        let brand = all.join("brand");
        for made in [&folder, &brand, run.folder()] {
            fs::create_dir_all(made).unwrap();
        }
        let ask = |mode: &str, tool: &str, input: Value| {
            let mut asked = asked(tool, input);
            (asked["cwd"], asked["permission_mode"]) = (json!(folder), json!(mode));
            just_looks(&run, &asked).unwrap_or(false)
        };
        let line = |command: &str| json!({"command": command, "description": "Look"});
        let looks = |command: &str| ask("default", "PowerShell", line(command));
        // One that began before an update did not leave it written.
        assert!(!looks("Get-Date"));
        let place = Place::new(&folder, [brand.clone()].iter());
        fs::write(run.place(), json!(place).to_string()).unwrap();
        let inside = format!("Get-Content '{}'", brand.join("a.md").display());
        assert!(looks("Get-Date") && looks("git status") && looks(&inside));
        assert!(!looks("Get-Content ../run/place.json") && !looks("Get-Date; npm test"));
        // In Auto git is not of this list, and it is not of any other tool.
        assert!(ask("auto", "PowerShell", line("Get-Date")));
        assert!(!ask("auto", "PowerShell", line("git status")));
        assert!(!ask("default", "Bash", line("Get-Date")));
        assert!(!ask("default", "Write", line("Get-Date")));
        // What nobody knows could change what it does.
        assert!(!ask("default", "PowerShell", json!({"command": "Get-Date", "new": true})));
        let mut nowhere = asked("PowerShell", line("Get-Date"));
        nowhere["permission_mode"] = json!("default");
        assert_eq!(just_looks(&run, &nowhere), None);
    }

    #[test]
    fn a_notice_of_an_edit_names_the_file_and_not_its_code() {
        let subject = |tool: &str, e: serde_json::Value| {
            describe("id".into(), &asked(tool, e), std::path::Path::new("C:/copy")).subject
        };
        let edit = serde_json::json!({"file_path": "C:/copy/src/a.rs", "old_string": "a", "new_string": "b", "content": "b"});
        assert_eq!(subject("Edit", edit.clone()), "src/a.rs");
        assert_eq!(subject("Write", edit), "src/a.rs");
        let run = serde_json::json!({"command": "npm test", "description": "Run tests"});
        assert_eq!(subject("Bash", run), "npm test");
    }

    #[test]
    fn it_can_be_left_alone_only_from_where_it_asks_for_everything() {
        let always = |mode: &str, tool: &str, input: Value| {
            let mut asked = asked(tool, input);
            asked["permission_mode"] = json!(mode);
            !describe("id".into(), &asked, Path::new("C:/copy")).once
        };
        let command = |mode: &str, line: &str| always(mode, "Bash", json!({"command": line}));
        assert!(command("default", "npm test"));
        assert!(always("default", "Write", json!({"file_path": "a.rs", "content": "a"})));
        assert!(!command("default", "npm test && git push"), "each time");
        assert!(!always("default", "ExitPlanMode", json!({"plan": "1. Look"})));
        for mode in ["", "plan", "auto", "bypassPermissions"] {
            assert!(!command(mode, "npm test"), "{mode}");
        }
    }

    #[test]
    fn an_edit_of_every_match_is_told_apart() {
        let everywhere = |tool: &str, all: serde_json::Value| {
            let e = serde_json::json!({"file_path": "a.rs", "old_string": "a", "new_string": "b", "replace_all": all});
            describe("id".into(), &asked(tool, e), std::path::Path::new("C:/copy")).everywhere
        };
        assert!(everywhere("Edit", true.into()));
        assert!(everywhere("Edit", "true".into()), "a model may write it as text");
        assert!(!everywhere("Edit", false.into()));
        assert!(!everywhere("Edit", "false".into()));
        assert!(!everywhere("Edit", serde_json::Value::Null));
        assert!(!everywhere("Write", true.into()));
    }
}
