//! What a program says in JSON. What it left out, or is of another kind, reads as nothing.

use serde_json::Value;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

pub(crate) fn as_text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

/// "2026-12-24T01:00:00Z", in milliseconds.
pub(crate) fn as_moment(v: &Value) -> Option<i64> {
    let at = OffsetDateTime::parse(v.as_str()?, &Rfc3339).ok()?;
    i64::try_from(at.unix_timestamp_nanos() / 1_000_000).ok()
}

pub(crate) fn as_list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}
