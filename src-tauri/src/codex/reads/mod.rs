//! Codex reads with commands: those that plainly read the project do not wait, and any doubt does.

mod commands;
mod line;
mod places;
#[cfg(test)]
mod tests;

use crate::ai::Verb;
use commands::{Takes, reader_of};
pub(super) use line::script;
use line::{Token, split, tokens, words};
use places::name_inside;
pub(super) use places::{Reach, is_inside};

/// True for a command line that does nothing but read files that the task has.
pub(super) fn only_reads(line: &str, reach: &Reach, with_git: bool) -> bool {
    // A shell that the agent could have left in its folder is not the one of Windows.
    let is_of_the_system = |shell: &String| !is_inside(reach.folder, reach.from, shell);
    script(line).is_some_and(|s| is_plain_read(&s, reach, with_git))
        && split(line).is_some_and(|words| words.first().is_some_and(is_of_the_system))
}

fn is_plain_read(script: &str, reach: &Reach, with_git: bool) -> bool {
    if !is_inside(reach.folder, reach.from, ".") {
        return false;
    }
    let Some(all) = tokens(script) else { return false };
    let place = |takes: Takes, path: &str| reach.has(takes, path);
    all.split(|t| *t == Token::End).all(|statement| {
        let mut commands = statement.split(|t| *t == Token::Pipe).enumerate();
        commands.all(|(i, command)| {
            reader_of(command, i == 0, with_git).is_some_and(|(r, rest)| r.reads(rest, &place))
        })
    })
}

/// What it only looks at, by its words alone: its folder may be gone. Empty when it is a command.
pub(super) fn looked_at(line: &str, from: &str, folder: &str, agent: &str) -> Vec<(Verb, String)> {
    let all = script(line).and_then(|s| tokens(&s)).unwrap_or_default();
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
            "get-location" => return None,
            _ => vec![(Verb::Search, words(statement))],
        })
    };
    let looks: Option<Vec<_>> = all.split(|t| *t == Token::End).map(look).collect();
    looks.unwrap_or_default().concat()
}
