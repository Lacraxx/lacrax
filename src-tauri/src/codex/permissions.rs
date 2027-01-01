//! What a request of Codex asks for, in the words that the window shows.

use super::shell;
use crate::{
    ai::permissions::{PermissionRequest, RequestKind},
    common::{as_list, as_text, relative_path, unless_blank},
};
use serde_json::Value;
use std::path::Path;

pub(super) const CHANGE: &str = "item/fileChange/requestApproval";

fn pretty(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap_or_default()
}

/// Only if it is nothing else: it can also write to a running one, or open the network.
pub(super) fn plain_command(p: &Value) -> Option<&str> {
    let is_plain = p["kind"].is_null() || p["kind"] == "command";
    p["command"].as_str().filter(|_| is_plain && p["networkApprovalContext"].is_null())
}

/// `asked` is what `bridge/` leaves on disk: the request, its mode and, for an edit, its changes.
pub fn describe(id: String, asked: &Value, folder: &Path) -> PermissionRequest {
    let p = &asked["params"];
    let folder = folder.to_string_lossy();
    let request = match as_text(&asked["method"]) {
        CHANGE => describe_changes(id, &asked["changes"], &folder),
        "mcpServer/elicitation/request" => {
            let tool =
                format!("{} {}", as_text(&p["serverName"]), as_text(&p["_meta"]["tool_name"]));
            PermissionRequest::new(id, RequestKind::Tool, pretty(&p["_meta"]["tool_params"]), tool)
        }
        "item/commandExecution/requestApproval" if let Some(line) = plain_command(p) => {
            let code = shell::script(line).unwrap_or_else(|| line.into());
            // Why its reviewer did not let it go on is worth more than why it wants to.
            let doubt = as_text(&asked["doubt"]);
            let why = unless_blank(doubt, as_text(&p["reason"])).to_owned();
            let mut r = PermissionRequest::new(id, RequestKind::Command, code, why);
            let from = relative_path(&folder, as_text(&p["cwd"]));
            if p["cwd"].is_string() && from != "." {
                // Elsewhere the same words do something else: it is said, and not remembered.
                (r.outside, r.command) = (from, None);
            }
            r
        }
        method => PermissionRequest::new(id, RequestKind::Tool, pretty(p), method.to_owned()),
    };
    // An agent of before an update goes on with the program that opened it, which says no mode.
    match asked["mode"].as_str() {
        Some(mode) => request.asked_in(mode),
        None => request,
    }
}

fn describe_changes(id: String, changes: &Value, folder: &str) -> PermissionRequest {
    let read = |c: &Value| {
        let path = relative_path(folder, as_text(&c["path"]));
        let diff = as_text(&c["diff"]);
        let marked =
            |sign: &str| -> Vec<String> { diff.lines().map(|l| format!("{sign} {l}")).collect() };
        let (kind, lines) = match c["kind"]["type"].as_str() {
            Some("add") => (RequestKind::Write, marked("+")),
            Some("delete") => (RequestKind::Delete, marked("-")),
            _ => (RequestKind::Edit, diff.lines().map(spaced).collect()),
        };
        let name = match c["kind"]["move_path"].as_str() {
            Some(to) => format!("{path} → {}", relative_path(folder, to)),
            None => path,
        };
        (kind, name, lines.join("\n"))
    };
    let mut all: Vec<_> = as_list(changes).map(read).collect();
    if all.len() == 1 {
        let (kind, name, code) = all.remove(0);
        return PermissionRequest::new(id, kind, code, name);
    }
    let names: Vec<_> = all.iter().map(|(_, name, _)| name.as_str()).collect();
    let code: Vec<_> = all.iter().map(|(_, name, code)| format!("{name}\n{code}")).collect();
    let code = code.join("\n\n");
    PermissionRequest::new(id, RequestKind::Changes, code, names.join(", "))
}

/// "+a" is read as "+ a", like the rest of the edits.
fn spaced(line: &str) -> String {
    match line.split_at_checked(1) {
        Some((sign @ ("+" | "-" | " "), rest)) => format!("{sign} {rest}"),
        _ => line.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn of(asked: Value) -> PermissionRequest {
        describe("id".into(), &asked, Path::new(r"C:\copy"))
    }

    #[test]
    fn a_command_is_shown_without_its_shell_and_with_its_folder_if_it_is_another() {
        let line =
            r"'C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe' -Command 'node --test'";
        // Out of Windows that shell can be anything, and it is shown.
        let shown = if cfg!(windows) { "node --test" } else { line };
        let command = |cwd: &str| {
            of(json!({"method": "item/commandExecution/requestApproval", "params": {
                "kind": "command", "cwd": cwd, "reason": "To check it", "command": line}}))
        };
        let r = command(r"C:\copy");
        assert_eq!(
            (r.kind, r.code.as_str(), r.detail.as_str()),
            (RequestKind::Command, shown, "To check it")
        );
        assert_eq!((r.outside.as_str(), r.command.as_deref()), ("", Some(shown)));
        let elsewhere = command(r"C:\Users\ana");
        assert_eq!((elsewhere.outside.as_str(), elsewhere.command), ("C:/Users/ana", None));
        assert_eq!(command(r"C:\copy\web").outside, "web");
    }

    #[test]
    fn what_waited_since_before_the_modes_is_told_as_it_was() {
        let once = |mode: Value| {
            let p = json!({"kind": "command", "command": "npm test"});
            of(json!({"method": "item/commandExecution/requestApproval", "params": p, "mode": mode}))
                .once
        };
        // The program that asked for it said none: another card would be another notice.
        assert!(!once(Value::Null) && !once(json!("default")));
        assert!(once(json!("auto")) && once(json!("plan")));
    }

    #[test]
    fn what_is_more_than_a_command_is_shown_whole() {
        let more = |change: Value| {
            let mut asked = json!({"method": "item/commandExecution/requestApproval", "params": {"command": "x"}});
            asked["params"].as_object_mut().unwrap().extend(change.as_object().unwrap().clone());
            of(asked)
        };
        let network = more(json!({"networkApprovalContext": {"host": "example.com"}}));
        assert!(network.kind == RequestKind::Tool && network.code.contains("example.com"));
        let written = more(json!({"kind": "writeStdin", "stdin": "yes"}));
        assert!(written.kind == RequestKind::Tool && written.code.contains("yes"));
        assert!(written.command.is_none(), "it cannot be remembered as that command");
    }

    #[test]
    fn an_edit_says_its_file_and_what_changes() {
        let change =
            |changes: Value| of(json!({"method": CHANGE, "params": {}, "changes": changes}));
        let edit = json!({"path": r"C:\copy\src\a.ts", "kind": {"type": "update"}, "diff": "@@ -1 +1 @@\n-a\n+b\n c\n"});
        let r = change(json!([edit]));
        assert_eq!(
            (r.kind, r.detail.as_str(), r.subject.as_str()),
            (RequestKind::Edit, "src/a.ts", "src/a.ts")
        );
        assert_eq!(r.code, "@@ -1 +1 @@\n- a\n+ b\n  c");
        let new = json!({"path": r"C:\copy\b.ts", "kind": {"type": "add"}, "diff": "x\n\ny\n"});
        assert_eq!(change(json!([new])).code, "+ x\n+ \n+ y");
        let gone = json!({"path": r"C:\other\c.ts", "kind": {"type": "delete"}, "diff": "z\n"});
        let r = change(json!([gone]));
        assert_eq!(
            (r.kind, r.code.as_str(), r.detail.as_str()),
            (RequestKind::Delete, "- z", "C:/other/c.ts")
        );
        let moved = json!({"path": r"C:\copy\a.ts", "kind": {"type": "update", "move_path": r"C:\copy\d.ts"}, "diff": ""});
        assert_eq!(change(json!([moved])).detail, "a.ts → d.ts");
        let all = change(json!([edit, new]));
        assert_eq!((all.kind, all.detail.as_str()), (RequestKind::Changes, "src/a.ts, b.ts"));
        assert!(all.code.starts_with("src/a.ts\n@@") && all.code.contains("\n\nb.ts\n+ x"));
    }
}
