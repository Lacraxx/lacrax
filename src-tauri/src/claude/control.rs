//! A Claude that is asked for no turn: it answers what it knows, and leaves no history.

use super::command;
use crate::{
    ai::pipe::{PATIENCE, Pipe},
    common::{Reason, Res},
};
use serde_json::Value;
use std::{path::Path, process::Stdio, time::Instant};

pub(super) struct Control {
    pipe: Pipe,
    /// For everything it is asked, and not for each thing.
    until: Instant,
}

impl Control {
    /// With none of the hooks nor the servers of the person: nothing of it runs on its own.
    pub(super) fn open(claude: &Path, folder: &Path, more: &[&str]) -> Res<Self> {
        let mut c = command(claude);
        c.args(["-p", "--input-format", "stream-json", "--output-format", "stream-json"])
            .args(["--verbose", "--no-session-persistence", "--strict-mcp-config"])
            .args(["--settings", r#"{"disableAllHooks":true}"#])
            .args(more)
            .current_dir(folder);
        let pipe =
            Pipe::open(&mut c, Stdio::null()).map_err(|e| Reason::ClaudeNotOpened.with(e))?;
        Ok(Self { pipe, until: Instant::now() + PATIENCE })
    }

    pub(super) fn say(&self, message: &Value) {
        self.pipe.input.say(message);
    }

    /// Nothing: it left, or it has been too long.
    pub(super) fn next(&self) -> Option<Value> {
        self.pipe.next_before(self.until)
    }
}

impl Drop for Control {
    fn drop(&mut self) {
        self.pipe.cut();
    }
}
