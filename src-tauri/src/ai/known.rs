//! What a command is, when its words say it: the window has better ones for the person.

use super::reads;
use serde::{Deserialize, Serialize};

/// What the person knows a command by, whatever program does it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum Chore {
    Test,
    Install,
    Commit,
    /// The last ones are what is worth telling of a line that does several.
    Push,
    PullRequest,
}

/// Each command of a line, by its words. Nothing for one that does more than what they say.
fn commands(line: &str) -> Option<Vec<Vec<String>>> {
    let (mut all, mut words, mut word) = (Vec::new(), Vec::new(), None::<String>);
    let mut quote = None;
    for c in line.trim().chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some('"'), '$' | '`') => return None,
            (Some(_), c) => word.get_or_insert_default().push(c),
            (None, '\'' | '"') => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            // Where what it says goes: "2>&1" is still the same command.
            (None, '&') if word.as_deref() == Some("2>") => {
                word.get_or_insert_default().push(c);
            }
            (None, ';' | '|' | '&' | '\n') => {
                words.extend(word.take());
                all.push(std::mem::take(&mut words));
            }
            (None, c) if c.is_whitespace() => words.extend(word.take()),
            // It goes to nobody, and anything else with that sign is a file.
            (None, '>') if word.as_deref() != Some("2") => return None,
            (None, '`' | '$' | '(' | ')' | '{' | '}' | '<') => return None,
            (None, c) => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    all.push(words);
    all.retain(|words| !words.is_empty());
    for words in &mut all {
        words.retain(|w| !["2>&1", "2>/dev/null"].contains(&w.as_str()));
        if words.iter().any(|w| w.starts_with("2>")) {
            return None;
        }
    }
    quote.is_none().then_some(all)
}

/// "npm.cmd" is npm, and so is the one of a folder of programs.
fn name_of(word: &str) -> &str {
    let name = word.rsplit(['/', '\\']).next().unwrap_or(word);
    [".exe", ".cmd"].iter().find_map(|end| name.strip_suffix(end)).unwrap_or(name)
}

/// What is told of this one, and nothing for one that nobody knows.
fn chore_of(words: &[&str]) -> Option<Chore> {
    const RUNNERS: [&str; 5] = ["vitest", "jest", "pytest", "mocha", "ava"];
    let (program, rest) = words.split_first()?;
    match (name_of(program), rest) {
        // Any of their options goes before: "git -C web push".
        ("git", ["-C" | "-c", _, rest @ ..]) => chore_of(&[&["git"], rest].concat()),
        ("git", ["commit", ..]) => Some(Chore::Commit),
        ("git", ["push", ..]) => Some(Chore::Push),
        ("gh", ["pr", "create", ..]) => Some(Chore::PullRequest),
        ("npx" | "bunx", rest) | ("pnpm" | "yarn", ["exec" | "dlx", rest @ ..]) => {
            chore_of(rest).filter(|c| *c == Chore::Test)
        }
        ("npm" | "pnpm" | "yarn" | "bun", ["run", script, ..]) => {
            (script.split(':').next() == Some("test")).then_some(Chore::Test)
        }
        ("npm" | "pnpm" | "yarn" | "bun", [what, ..]) => match *what {
            "test" | "t" => Some(Chore::Test),
            "install" | "i" | "add" | "ci" => Some(Chore::Install),
            _ => None,
        },
        ("cargo" | "go" | "dotnet" | "deno", ["test", ..]) => Some(Chore::Test),
        ("pip" | "pip3", ["install", ..]) => Some(Chore::Install),
        ("node", ["--test", ..]) | ("python" | "python3" | "py", ["-m", "pytest", ..]) => {
            Some(Chore::Test)
        }
        (name, _) => RUNNERS.contains(&name).then_some(Chore::Test),
    }
}

/// Said of a whole line only if all that it does is that, or nothing that matters next to it.
pub(crate) fn chore(line: &str) -> Option<Chore> {
    let all = commands(line)?;
    let mut found = None;
    for words in &all {
        let words: Vec<_> = words.iter().map(String::as_str).collect();
        match chore_of(&words) {
            Some(chore) => found = found.max(Some(chore)),
            None if is_look(&words) || words.starts_with(&["git", "add"]) => {}
            None => return None,
        }
    }
    found
}

/// Programs that only look, and the options with which one of them would do something else.
const LOOKS: &[(&str, &[&str])] = &[
    ("ls", &[]),
    ("cat", &[]),
    ("head", &[]),
    ("tail", &[]),
    ("wc", &[]),
    ("grep", &[]),
    ("egrep", &[]),
    ("rg", &["--pre"]),
    ("find", &["-exec", "-execdir", "-ok", "-okdir", "-delete", "-fprint", "-fprintf", "-fls"]),
    ("sort", &["-o", "--output"]),
    ("cut", &[]),
    ("tr", &[]),
    ("diff", &["--output"]),
    ("stat", &[]),
    ("file", &[]),
    ("du", &[]),
    ("df", &[]),
    ("tree", &["-o"]),
    ("jq", &[]),
    ("which", &[]),
    ("pwd", &[]),
    ("echo", &[]),
    ("whoami", &[]),
    ("uname", &[]),
    ("ps", &[]),
];
const GIT_LOOKS: &[&str] =
    &["status", "diff", "log", "show", "ls-files", "rev-parse", "blame", "describe", "grep"];

fn is_look(words: &[&str]) -> bool {
    let Some((program, rest)) = words.split_first() else { return true };
    let has = |bad: &str| rest.iter().any(|w| *w == bad || w.starts_with(&format!("{bad}=")));
    match (name_of(program), rest) {
        ("cd", [_]) => true,
        // With a day behind it, it changes the clock.
        ("date", rest) => rest.iter().all(|w| w.starts_with('+') || ["-u", "-R"].contains(w)),
        ("sed", ["-n", lines, ..]) => lines
            .strip_suffix('p')
            .is_some_and(|l| l.chars().all(|c| c.is_ascii_digit() || ",$".contains(c))),
        ("git", ["-C", _, rest @ ..] | ["--no-pager", rest @ ..]) => {
            is_look(&[&["git"], rest].concat())
        }
        ("git", ["branch"] | ["branch", "--show-current" | "-a" | "-v" | "-vv" | "--list"]) => true,
        ("git", ["remote"] | ["remote", "-v"] | ["stash" | "worktree", "list"]) => true,
        ("git", [what, ..]) if GIT_LOOKS.contains(what) => !has("--output"),
        (_, ["--version"]) => true,
        (name, _) => LOOKS.iter().any(|(own, bad)| *own == name && !bad.iter().any(|b| has(b))),
    }
}

/// By its words alone, and only to tell it: what does not wait for the person is in `reads/`.
pub(crate) fn only_looks(line: &str) -> bool {
    let by_words = |all: Vec<Vec<String>>| {
        let mut all = all.iter().map(|w| w.iter().map(String::as_str).collect::<Vec<_>>());
        all.all(|words| is_look(&words))
    };
    !line.trim().is_empty() && (reads::says_it_looks(line) || commands(line).is_some_and(by_words))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_everybody_knows_has_its_name_whatever_does_it() {
        for (line, expected) in [
            ("npm test", Chore::Test),
            ("npm test -- --run src/home 2>&1 | tail -20", Chore::Test),
            ("cd web && pnpm run test:unit", Chore::Test),
            ("pnpm exec vitest run", Chore::Test),
            ("npx jest", Chore::Test),
            ("cargo test --locked", Chore::Test),
            ("python -m pytest -q", Chore::Test),
            ("node --test", Chore::Test),
            ("npm install zod", Chore::Install),
            (r#"git commit -m "Fix: a; b > c""#, Chore::Commit),
            ("git add . && git commit -m 'One'", Chore::Commit),
            ("git add -A; git commit -m One; git push origin develop", Chore::Push),
            ("git -C web push", Chore::Push),
            ("gh pr create --fill", Chore::PullRequest),
        ] {
            assert_eq!(chore(line), Some(expected), "{line}");
        }
    }

    #[test]
    fn one_that_does_something_else_too_is_told_by_its_own_words() {
        for line in [
            "",
            "npm run build",
            "npm test; rm -rf dist",
            "npm test > out.txt",
            "npm test 2> out.txt",
            "npm test $(cat x)",
            "npm test `x`",
            "git commit -m \"$(rm a)\"",
            "git status",
            "npx create-app",
            "npx npm install",
            "echo npm test",
            "git commit -m \"open",
            "npm",
        ] {
            assert_eq!(chore(line), None, "{line}");
        }
    }

    #[test]
    fn what_only_looks_is_known_in_either_shell() {
        for line in [
            "ls -la",
            "cat a.ts | head -5",
            "grep -rn \"total\" src --include=*.ts | wc -l",
            "sed -n '1,50p' src/a.ts",
            "find . -name '*.ts' -not -path './node_modules/*' 2>/dev/null",
            "cd web && git status --short && git log --oneline -15",
            "git -C web --no-pager diff",
            "git branch --show-current",
            "date '+%H:%M'",
            "node --version",
            "Get-Date -Format 'HH:mm'; (Get-TimeZone).DisplayName",
            "Get-ChildItem -Recurse -File | Select-Object -First 5",
        ] {
            assert!(only_looks(line), "{line}");
        }
        for line in [
            "",
            "npm test",
            "cat a > b",
            "cat a; rm a",
            "find . -name x -delete",
            "find . -exec rm {} +",
            "sort -o a a",
            "sed -i s/a/b/ x",
            "sed -n 's/a/b/w x' y",
            "date 12312359",
            "git branch new",
            "git stash",
            "git diff --output=a",
            "rg --pre=x y",
            "echo $(rm a)",
            "node --version && x",
            "node a.js",
        ] {
            assert!(!only_looks(line), "{line}");
        }
    }
}
