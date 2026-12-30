//! Stands in for GitHub CLI: `gh.json`, where it is opened, says whose session it has.

use serde_json::{Value, json};
use std::{fs, process::exit};

const STATE: &str = "gh.json";

fn refuse(code: i32, said: &str) -> ! {
    eprintln!("{said}");
    exit(code)
}

pub(crate) fn run(args: &[String]) {
    let mut github: Value = fs::read_to_string(STATE)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(json!({}));
    if args[1] == "auth" {
        // The real one stops here to ask whether it can change the git of the person.
        if std::env::var_os("GH_PROMPT_DISABLED").is_none() {
            return;
        }
        github["login"] = "ana".into();
        fs::write(STATE, github.to_string()).unwrap();
        return;
    }
    if github["offline"] == true {
        refuse(1, "dial tcp: lookup api.github.com: no such host");
    }
    if !github["login"].is_string() {
        refuse(4, "To get started with GitHub CLI, please run:  gh auth login");
    }
    print!("{}", json!({"login": github["login"]}));
}
