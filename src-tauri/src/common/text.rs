//! What only looks at a text: a path as the person reads it, a cut, and what fills a blank.

/// Path inside the worktree. Those outside are shown whole.
pub(crate) fn relative_path(folder: &str, path: &str) -> String {
    let normalize = |s: &str| s.replace('\\', "/").trim_end_matches('/').to_owned();
    let (c, r) = (normalize(folder), normalize(path));
    match r.get(..c.len()) {
        Some(p) if !c.is_empty() && p.eq_ignore_ascii_case(&c) => {
            match r[c.len()..].strip_prefix('/') {
                Some(x) => x.to_owned(),
                None if r.len() == c.len() => ".".into(),
                None => r,
            }
        }
        _ => r,
    }
}

pub(crate) fn truncate_text(s: &str, max: usize) -> String {
    match s.char_indices().nth(max) {
        Some((i, _)) => format!("{}…", &s[..i]),
        None => s.to_owned(),
    }
}

/// What is new or, if nothing was written there, what there was.
pub(crate) fn unless_blank<'a>(new: &'a str, old: &'a str) -> &'a str {
    if new.trim().is_empty() { old } else { new.trim() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths() {
        assert_eq!(relative_path("C:\\x\\copy", "c:/X/copy/src/a.rs"), "src/a.rs");
        assert_eq!(relative_path("C:/x/copy", "C:/x/copy2/a.rs"), "C:/x/copy2/a.rs");
        assert_eq!(relative_path("C:/x/copy", "C:\\x\\copy"), ".");
        assert_eq!(relative_path("", "C:/a"), "C:/a");
    }
}
