//! How long each command took, when only a hook of its AI knows it.

use super::Run;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io::{self, Write},
};

/// Several can end at once: each one adds its line whole.
pub(crate) fn note(run: &Run, action: &str, ms: u64) -> io::Result<()> {
    let line = format!("{}\n", json!({"action": action, "ms": ms}));
    OpenOptions::new().create(true).append(true).open(run.took())?.write_all(line.as_bytes())
}

/// By the name that its AI gave to each action, in milliseconds.
pub(super) fn noted(run: &Run) -> HashMap<String, u32> {
    let all = fs::read_to_string(run.took()).unwrap_or_default();
    let read = |line: &str| {
        let one: Value = serde_json::from_str(line).ok()?;
        Some((one["action"].as_str()?.to_owned(), one["ms"].as_u64()?.try_into().ok()?))
    };
    all.lines().filter_map(read).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::TestFolder;

    #[test]
    fn a_line_that_cannot_be_read_leaves_the_others() {
        let folder = TestFolder::new();
        let run = Run::new(&*folder);
        assert!(noted(&run).is_empty(), "no command has ended");
        note(&run, "a", 61_500).unwrap();
        fs::write(run.took(), format!("{}{{\"act\n", fs::read_to_string(run.took()).unwrap()))
            .unwrap();
        note(&run, "b", 7).unwrap();
        note(&run, "c", u64::MAX).unwrap();
        assert_eq!(noted(&run), HashMap::from([("a".into(), 61_500), ("b".into(), 7)]));
    }
}
