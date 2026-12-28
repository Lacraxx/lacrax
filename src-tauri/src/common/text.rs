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

/// The end of a long text, from the start of a line, and how many lines came before it.
pub(crate) fn end_of(s: &str, max: usize) -> (String, u32) {
    let first = s.char_indices().rev().nth(max.saturating_sub(1)).map_or(0, |(i, _)| i);
    let lines = |to: usize| s[..to].matches('\n').count() as u32;
    if first == 0 || s[..first].ends_with('\n') {
        return (s[first..].to_owned(), lines(first));
    }
    match s[first..].trim_end().find('\n') {
        Some(i) => (s[first + i + 1..].to_owned(), lines(first + i + 1)),
        None => (format!("…{}", &s[first..]), lines(first)),
    }
}

/// What a program said, as it is seen in a terminal: without its colors, nor what it wrote over.
pub(crate) fn plain_text(said: &str) -> String {
    let mut all = String::with_capacity(said.len());
    let mut chars = said.chars();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => match chars.next() {
                // "ESC [ 3 1 m", up to its letter.
                Some('[') => drop(chars.by_ref().find(|c| ('@'..='~').contains(c))),
                // "ESC ] 0 ; a title BEL"
                Some(']') => drop(chars.by_ref().find(|c| matches!(c, '\u{7}' | '\u{1b}'))),
                _ => {}
            },
            '\n' | '\t' | '\r' => all.push(c),
            c if c.is_control() => {}
            c => all.push(c),
        }
    }
    let line =
        |l: &str| l.trim_end_matches('\r').rsplit('\r').next().unwrap_or_default().to_owned();
    all.split('\n').map(line).collect::<Vec<_>>().join("\n")
}

/// A line break, or a letter that is not seen when it is read.
pub(crate) fn is_hidden(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

/// What is new or, if nothing was written there, what there was.
pub(crate) fn unless_blank<'a>(new: &'a str, old: &'a str) -> &'a str {
    if new.trim().is_empty() { old } else { new.trim() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_program_says_is_read_without_its_colors() {
        let said =
            "\u{1b}[31mFAIL\u{1b}[0m a.ts\r\n10%\r100%\r\n\u{1b}]0;title\u{7}\u{1b}[2Kdone\u{8}";
        assert_eq!(plain_text(said), "FAIL a.ts\n100%\ndone");
        assert_eq!(plain_text("año\n\tone\n"), "año\n\tone\n");
        assert_eq!(plain_text("cut \u{1b}[3"), "cut ");
    }

    #[test]
    fn of_a_long_text_its_end_is_kept_from_the_start_of_a_line() {
        assert_eq!(end_of("a\nb", 10), ("a\nb".into(), 0));
        assert_eq!(end_of("one\ntwo\nthree\nfour", 10), ("three\nfour".into(), 2));
        // The cut falls right after a line, and it is not lost.
        assert_eq!(end_of("one\ntwo\nsix", 7), ("two\nsix".into(), 1));
        // A line that does not fit by itself says that something of it is missing.
        assert_eq!(end_of("one\nabcdefgh", 4), ("…efgh".into(), 1));
        assert_eq!(end_of("one\nabcdefgh\n", 4), ("…fgh\n".into(), 1));
        assert_eq!(end_of("áéíóú", 2), ("…óú".into(), 0));
    }

    #[test]
    fn paths() {
        assert_eq!(relative_path("C:\\x\\copy", "c:/X/copy/src/a.rs"), "src/a.rs");
        assert_eq!(relative_path("C:/x/copy", "C:/x/copy2/a.rs"), "C:/x/copy2/a.rs");
        assert_eq!(relative_path("C:/x/copy", "C:\\x\\copy"), ".");
        assert_eq!(relative_path("", "C:/a"), "C:/a");
    }
}
