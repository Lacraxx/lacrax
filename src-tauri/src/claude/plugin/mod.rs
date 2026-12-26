//! An agent is a plugin of Claude Code. Here, its files, and how it is called there.

mod check;
mod disk;
mod shown;
#[cfg(test)]
mod tests;

use crate::common::{Problem, Reason};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

pub use check::check;
pub use disk::{load, manifest, recover, save};
pub use shown::{acts_alone, pieces, without};

/// Its files by their path, always with "/".
pub type Files = BTreeMap<String, String>;

pub const INSTRUCTIONS: &str = "instructions.md";
pub const HOOKS: &str = "hooks/hooks.json";
pub const SERVERS: &str = ".mcp.json";
const MANIFEST: &str = ".claude-plugin/plugin.json";

const MOST_FILES: usize = 100;
const LONGEST: usize = 300_000;

fn invalid(path: &str) -> Problem {
    Reason::AgentInvalid.with(path)
}

fn is_unsafe(path: &str) -> Problem {
    Reason::AgentUnsafe.with(path)
}

/// The list of its hooks, and the programs that they open.
fn is_of_its_hooks(path: &str) -> bool {
    path.starts_with("hooks/") || path.starts_with("scripts/")
}

/// Where its skills are, if it has any.
pub(crate) fn skills(folder: &Path) -> Option<PathBuf> {
    Some(folder.join("skills")).filter(|skills| skills.exists())
}

/// How Claude Code calls it: its skills go behind this name.
pub fn name_of(name: &str) -> String {
    // Those that start like this are of Anthropic, and Claude Code does not take them.
    let is_taken = ["claude", "anthropic", "cc-plugin"].iter().any(|own| name.starts_with(own));
    let name = if is_taken || name.is_empty() { format!("agent-{name}") } else { name.into() };
    name.trim_end_matches('-').to_owned()
}

/// How an agent is told what it knows to do, by the names that Claude Code gives to its skills.
pub fn about_skills(plugin: &str, own: &[&str], place: &str) -> String {
    let own: Vec<_> = own.iter().map(|skill| format!("{plugin}:{skill}")).collect();
    format!(
        " Your own skills are {}: when one fits what is asked, use it before you begin. \
         Their documents are in {place}, also those named below without saying where.",
        own.join(", ")
    )
}
