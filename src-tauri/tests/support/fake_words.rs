//! What an AI writes for the person: by what they had asked for in the task, and with what it saw.

use serde_json::json;
use std::{process::exit, thread::sleep, time::Duration};

pub(crate) fn answer(rules: &str, prompt: &str) -> Option<String> {
    let is = |start: &str| rules.contains(start);
    let (commit, pull) = (is("You write the message of one"), is("You write the title and the"));
    if !commit && !pull && !is("A person asked a coding agent") {
        return None;
    }
    let asked = prompt.split("</given>").next().unwrap_or_default();
    if asked.contains("unclear") {
        return Some("I would call it a fix.".into());
    } else if asked.contains("falls") {
        exit(1);
    } else if asked.contains("slowly") {
        sleep(Duration::from_secs(60));
    }
    // All that it was shown, for the test to look for what should be there and what should not.
    let all = if commit {
        json!({"title": "[Fix]: Keep the dates\n\nMore of it"})
    } else if pull {
        json!({"title": "Keep the dates", "text": prompt})
    } else {
        json!({"avoid": [{"did": prompt.replace('\n', "|"), "without": "without it"}]})
    };
    Some(format!("```json\n{all}\n```"))
}
