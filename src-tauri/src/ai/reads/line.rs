//! The line of a command, word by word: what is not plain has no words here.

#[derive(Debug, PartialEq)]
pub(super) enum Token {
    Word {
        text: String,
        quoted: bool,
    },
    Pipe,
    End,
    /// Around a whole command, to take something of what it says: "(Get-Date).Year".
    Open,
    Close,
}

/// The only variable that is known: what PowerShell says of its own version.
pub(super) const VERSIONS: &str = "$PSVersionTable";

/// Only what means the same everywhere: no variables, no calls, no blocks and no redirections.
pub(super) fn tokens(script: &str) -> Option<Vec<Token>> {
    let mut all = Vec::new();
    let mut is_open = false;
    let mut chars = script.chars().peekable();
    while let Some(c) = chars.next() {
        // What a word is stuck to changes what it says.
        let is_apart = |next: Option<&char>, is_open: bool| {
            next.is_none_or(|x| " ,|;".contains(*x) || (is_open && *x == ')'))
        };
        match c {
            ' ' | ',' => {}
            '|' => all.push(Token::Pipe),
            ';' if !is_open => all.push(Token::End),
            '(' if matches!(all.last(), None | Some(Token::End)) => {
                is_open = true;
                all.push(Token::Open);
            }
            ')' if is_open => {
                is_open = false;
                let mut name = String::new();
                while let Some(x) = chars.next_if(|x| x.is_ascii_alphanumeric() || *x == '.') {
                    name.push(x);
                }
                if !is_property(&name) || !is_apart(chars.peek(), false) {
                    return None;
                }
                all.push(Token::Close);
            }
            // By itself: given to a command, it is whatever its value says.
            '$' if matches!(all.last(), None | Some(Token::End | Token::Open)) => {
                let mut name = c.to_string();
                while let Some(x) = chars.next_if(|x| x.is_ascii_alphanumeric() || *x == '.') {
                    name.push(x);
                }
                let (start, rest) = name.split_at_checked(VERSIONS.len())?;
                let is_it = start.eq_ignore_ascii_case(VERSIONS) && is_property(rest);
                if !is_it || !is_apart(chars.peek(), is_open) {
                    return None;
                }
                all.push(Token::Word { text: VERSIONS.into(), quoted: false });
            }
            '\'' | '"' => {
                let mut text = String::new();
                loop {
                    match chars.next()? {
                        x if x == c => break,
                        // Quotes inside, or what double ones expand, change where a word ends.
                        '"' | '\'' => return None,
                        '$' | '`' if c == '"' => return None,
                        x if x.is_alphanumeric() || x == ' ' || x.is_ascii_punctuation() => {
                            text.push(x)
                        }
                        _ => return None,
                    }
                }
                // Glued to another word, or with a "\" that would take the closing quote with it.
                if !is_apart(chars.peek(), is_open) || text.ends_with('\\') {
                    return None;
                }
                all.push(Token::Word { text, quoted: true });
            }
            c if is_plain(c) => {
                let mut text = c.to_string();
                while let Some(x) = chars.next_if(|x| is_plain(*x)) {
                    text.push(x);
                }
                if !is_apart(chars.peek(), is_open) {
                    return None;
                }
                all.push(Token::Word { text, quoted: false });
            }
            _ => return None,
        }
    }
    (!is_open).then_some(all)
}

/// ".PSVersion.Major", or nothing. With a "(" after it, it would be a call.
fn is_property(text: &str) -> bool {
    text.is_empty() || text.strip_prefix('.').is_some_and(|t| t.split('.').all(|x| !x.is_empty()))
}

fn is_plain(c: char) -> bool {
    c.is_alphanumeric() || r"_./\:-*?".contains(c)
}

/// The words of a command, one after another.
pub(super) fn words(command: &[Token]) -> String {
    let word = |t: &Token| match t {
        Token::Word { text, quoted: true } => format!("'{text}'"),
        Token::Word { text, .. } => text.clone(),
        Token::Pipe => "|".into(),
        Token::End => ";".into(),
        Token::Open => "(".into(),
        Token::Close => ")".into(),
    };
    command.iter().map(word).collect::<Vec<_>>().join(" ")
}
