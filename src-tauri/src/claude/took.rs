//! One more hook: how long a command took, without what the person took to allow it.

use crate::ai::{Run, took};
use serde_json::Value;
use std::io::Read;

/// Entry point of the hook. It never says anything: whatever fails here, the agent goes on.
pub fn hook(run: Option<&String>) {
    let mut input = String::new();
    let read = std::io::stdin().read_to_string(&mut input);
    if let Some(run) = run.filter(|_| read.is_ok()) {
        note(&Run::new(run), &input);
    }
}

fn note(run: &Run, input: &str) -> Option<()> {
    let ended: Value = serde_json::from_str(input).ok()?;
    took::note(run, ended["tool_use_id"].as_str()?, ended["duration_ms"].as_u64()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::TestFolder;

    #[test]
    fn an_older_claude_that_does_not_say_it_leaves_nothing() {
        let folder = TestFolder::new();
        let run = Run::new(&*folder);
        for input in ["", "{}", r#"{"tool_use_id": "1"}"#, r#"{"duration_ms": 5}"#] {
            assert_eq!(note(&run, input), None, "{input}");
        }
        assert!(!run.took().exists());
        assert!(note(&run, r#"{"tool_use_id": "1", "duration_ms": 5}"#).is_some());
        assert!(run.took().exists());
    }
}
