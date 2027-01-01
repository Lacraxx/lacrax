//! The commands that only look: they do not wait for the person, in any mode, and any doubt does.

mod commands;
mod line;
mod places;
#[cfg(test)]
mod tests;

use crate::ai::Verb;
use commands::{Takes, reader_of};
use line::{Token, tokens, words};
use places::name_inside;
pub(crate) use places::{Place, Reach, is_inside};

/// True for one of PowerShell that does nothing but look at what the task has.
pub(crate) fn only_looks(script: &str, reach: &Reach, with_git: bool) -> bool {
    is_inside(reach.folder, reach.from, ".")
        && is_plain(script, with_git, &|takes, path| reach.has(takes, path))
}

/// The same by its words alone, wherever it looks: to tell it, and never to let it through.
pub(crate) fn says_it_looks(script: &str) -> bool {
    is_plain(script, true, &|_, _| true)
}

fn is_plain(script: &str, with_git: bool, place: &dyn Fn(Takes, &str) -> bool) -> bool {
    let Some(mut all) = tokens(script) else { return false };
    // Of what is between them only a property is taken, and that does nothing.
    all.retain(|t| !matches!(t, Token::Open | Token::Close));
    all.split(|t| *t == Token::End).all(|statement| {
        let mut commands = statement.split(|t| *t == Token::Pipe).enumerate();
        commands.all(|(i, command)| {
            reader_of(command, i == 0, with_git).is_some_and(|(r, rest)| r.reads(rest, place))
        })
    })
}

/// What it only looks at, by its words alone: its folder may be gone. Empty when it is a command.
pub(crate) fn looked_at(
    script: &str,
    from: &str,
    folder: &str,
    agent: &str,
) -> Vec<(Verb, String)> {
    let all = tokens(script).unwrap_or_default();
    let of_a_skill = |path: &str| {
        name_inside(agent, from, path).filter(|n| !agent.is_empty() && n.starts_with("skills/"))
    };
    let name = |path: &str| name_inside(folder, from, path).or_else(|| of_a_skill(path));
    let place = |_: Takes, path: &str| name(path).is_some();
    let look = |statement: &[Token]| {
        let mut commands = statement.split(|t| *t == Token::Pipe);
        let (reader, rest) = reader_of(commands.next()?, true, false)?;
        let given = reader.asked(rest).filter(|_| reader.reads(rest, &place))?;
        let is_plain = commands
            .all(|c| reader_of(c, false, false).is_some_and(|(r, rest)| r.reads(rest, &place)));
        let places =
            || given.iter().filter(|(takes, _)| *takes == Takes::Path).map(|(_, path)| *path);
        Some(match reader.names[0] {
            _ if !is_plain => return None,
            // Between two files, it only says which one comes next.
            "write-output" => Vec::new(),
            "get-content" if !places().any(|path| path.contains(['*', '?'])) => {
                places().filter_map(name).map(|name| (Verb::Read, name)).collect()
            }
            "get-content" | "get-childitem" | "select-string" | "test-path" | "rg" => {
                vec![(Verb::Search, words(statement))]
            }
            // It is not of the files: it is told as the command that it is.
            _ => return None,
        })
    };
    let looks: Option<Vec<_>> = all.split(|t| *t == Token::End).map(look).collect();
    looks.unwrap_or_default().concat()
}
