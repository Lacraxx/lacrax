//! The line of a command, word by word: what is not plain has no words here.

/// The words of a command line, as Codex writes them: quoted for a shell of Unix.
pub(super) fn split(line: &str) -> Option<Vec<String>> {
    let (mut words, mut word, mut quote) = (Vec::new(), None::<String>, None);
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some('"'), '\\') => {
                let next = chars.next()?;
                let word = word.get_or_insert_default();
                if !matches!(next, '"' | '\\' | '$' | '`') {
                    word.push('\\');
                }
                word.push(next);
            }
            (None, '\\') => word.get_or_insert_default().push(chars.next()?),
            (None, '\'' | '"') => {
                word.get_or_insert_default();
                quote = Some(c);
            }
            (None, c) if c.is_whitespace() => words.extend(word.take()),
            (_, c) => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    quote.is_none().then_some(words)
}

/// What PowerShell runs, without the program that runs it. It is what the person reads.
pub(crate) fn script(line: &str) -> Option<String> {
    let words = split(line)?;
    let (program, script) = match words.as_slice() {
        [program, flag, script] if flag == "-Command" => (program, script),
        [program, profile, flag, script] if profile == "-NoProfile" && flag == "-Command" => {
            (program, script)
        }
        _ => return None,
    };
    is_of_windows(program).then(|| script.clone())
}

/// The model can choose its shell: any other one is shown, whatever it is called.
fn is_of_windows(program: &str) -> bool {
    // Anywhere else, that path is a file that the folder of the agent can have.
    if !cfg!(windows) {
        return false;
    }
    let plain = |p: &str| p.replace('/', "\\").to_lowercase();
    let folder = |name: &str, usual: &str| plain(&std::env::var(name).unwrap_or(usual.into()));
    let program = plain(program);
    let own = format!(r"{}\system32\windowspowershell\v1.0\", folder("SystemRoot", r"C:\Windows"));
    let new = format!(r"{}\powershell\", folder("ProgramFiles", r"C:\Program Files"));
    let is_new = program.starts_with(&new) && program.ends_with(r"\pwsh.exe");
    !program.contains("..") && (program == own + "powershell.exe" || is_new)
}

#[derive(Debug, PartialEq)]
pub(super) enum Token {
    Word { text: String, quoted: bool },
    Pipe,
    End,
}

/// Only what means the same everywhere: no variables, no calls, no blocks and no redirections.
pub(super) fn tokens(script: &str) -> Option<Vec<Token>> {
    let mut all = Vec::new();
    let mut chars = script.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            ' ' | ',' => {}
            '|' => all.push(Token::Pipe),
            ';' => all.push(Token::End),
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
                let is_apart = chars.peek().is_none_or(|x| " ,|;".contains(*x));
                if !is_apart || text.ends_with('\\') {
                    return None;
                }
                all.push(Token::Word { text, quoted: true });
            }
            c if is_plain(c) => {
                let mut text = c.to_string();
                while let Some(x) = chars.next_if(|x| is_plain(*x)) {
                    text.push(x);
                }
                if chars.peek().is_some_and(|x| !" ,|;".contains(*x)) {
                    return None;
                }
                all.push(Token::Word { text, quoted: false });
            }
            _ => return None,
        }
    }
    Some(all)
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
    };
    command.iter().map(word).collect::<Vec<_>>().join(" ")
}
