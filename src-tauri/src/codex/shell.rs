//! Codex does everything with commands, each one inside of a shell: what it really runs there.

use crate::ai::{
    Verb,
    reads::{self, Reach, is_inside},
};

/// The words of a command line, as Codex writes them: quoted for a shell of Unix.
fn split(line: &str) -> Option<Vec<String>> {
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

/// True for a command line that does nothing but look at what the task has.
pub(super) fn only_looks(line: &str, reach: &Reach, with_git: bool) -> bool {
    // A shell that the agent could have left in its folder is not the one of Windows.
    let is_of_the_system = |shell: &String| !is_inside(reach.folder, reach.from, shell);
    script(line).is_some_and(|s| reads::only_looks(&s, reach, with_git))
        && split(line).is_some_and(|words| words.first().is_some_and(is_of_the_system))
}

/// What it only looks at, by its words alone. Empty when it is a command.
pub(super) fn looked_at(line: &str, from: &str, folder: &str, agent: &str) -> Vec<(Verb, String)> {
    script(line).map_or_else(Vec::new, |s| reads::looked_at(&s, from, folder, agent))
}

#[cfg(test)]
mod tests;
