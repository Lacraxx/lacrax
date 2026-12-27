//! What an AI answers when it is asked how a project is checked: by what the person asks to change.

use serde_json::{Value, json};
use std::{process::exit, thread::sleep, time::Duration};

pub(crate) fn answer(prompt: &str) -> String {
    let asked = prompt.split_once("What the person asks to change:\n").map_or("", |x| x.1);
    let asked = asked.lines().next().unwrap_or_default();
    // A key of the person never gets here.
    assert!(!prompt.contains("SECRET") && !prompt.contains(".env"), "{prompt}");
    let test = json!({"name": "Tests", "command": "echo tested", "when": "paths", "paths": ["src/**"], "why": "They are next to each file."});
    let mut checks = vec![
        json!({"name": "Get the copy ready", "command": "echo ready", "when": "once", "why": "A new copy is empty."}),
        test,
    ];
    match asked {
        "broken" => return "I would run the tests.".into(),
        "wait" => sleep(Duration::from_secs(60)),
        "falls" => exit(1),
        "none" => {
            return json!({"checks": [], "has_tests": false, "note": "Nothing checks it."})
                .to_string();
        }
        "never the tests" => {
            // It has to know how it was to change only that.
            let now = prompt.split_once("How it is checked now:\n").unwrap().1;
            let now: Vec<Value> = serde_json::from_str(now.lines().next().unwrap()).unwrap();
            checks = now;
            checks[1]["when"] = json!("asked");
        }
        // Says what it was shown.
        "tell" => {
            let shown = prompt.matches("<given name=").count();
            checks[0]["why"] = json!(format!(
                "{shown} files, in {}",
                prompt.trim_end().rsplit_once(" in ").unwrap().1
            ));
        }
        _ => {}
    }
    format!("```json\n{}\n```", json!({"checks": checks, "has_tests": true, "note": ""}))
}
