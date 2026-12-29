//! How full a conversation is, what fills it and when its AI sums it up, in tokens.

use serde::Serialize;
use std::path::Path;

/// The least that Claude Code takes. With less, there would be little to go on with.
pub const FEWEST: u64 = 100_000;

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Context {
    /// With 0, nobody knows yet: it has just been summed up.
    pub used: u64,
    /// Near this many, its AI sums it up by itself. With 0, nobody knows.
    pub limit: u64,
    /// All that its model takes. With 0, nobody knows.
    pub most: u64,
    /// Only when they are asked for, and if its AI says them.
    pub parts: Vec<ContextPart>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ContextPart {
    pub kind: ContextKind,
    pub tokens: u64,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum ContextKind {
    /// What was said and what was read.
    Talk,
    Tools,
    /// What its AI, the person and its skills tell it before anything is said.
    Rules,
}

/// A conversation as its AI keeps it, to ask about it without going on with it.
pub struct Kept<'a> {
    pub folder: &'a Path,
    /// Empty: it has not begun.
    pub session: &'a str,
    pub forks_at: &'a str,
    pub model: &'a str,
    /// Where the person wants it summed up. With 0, where its AI does it.
    pub compact_at: u64,
    /// What it is told, when it is not what every agent is.
    pub rules: Option<&'a Path>,
}
