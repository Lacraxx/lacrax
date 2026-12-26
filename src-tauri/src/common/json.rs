//! What a program says in JSON. What it left out, or is of another kind, reads as nothing.

use serde_json::Value;

pub(crate) fn as_text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

pub(crate) fn as_list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}
