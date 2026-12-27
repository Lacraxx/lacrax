//! What a command really runs: the scripts of a package.json, and the files that it names.

use serde_json::Value;
use std::collections::BTreeSet;

const RUNNERS: [&str; 4] = ["npm", "pnpm", "yarn", "bun"];
/// With one of these, the script is of another folder, or it may not be there.
const ELSEWHERE: [&str; 9] = [
    "-C",
    "--dir",
    "--prefix",
    "--cwd",
    "--filter",
    "-w",
    "--workspace",
    "--workspaces",
    "--if-present",
];

/// These run scripts too, by their names or in their own way.
const OTHERS: [&str; 9] = [
    "npm-run-all",
    "npm-run-all2",
    "run-p",
    "run-s",
    "concurrently",
    "turbo",
    "nx",
    "lerna",
    "wireit",
];

/// A script that a command names, and the folder of its package.json: "" or "web/".
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Clone)]
pub(super) struct Script {
    folder: String,
    pub(super) name: String,
    /// It is a script, and not something else that happens to be called like that.
    is_sure: bool,
}

impl Script {
    pub(super) fn file(&self) -> String {
        format!("{}package.json", self.folder)
    }
}

/// A path inside of the project, with no "./" and no way out of it.
pub(super) fn inside(folder: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    let path = path.replace('\\', "/");
    if path.starts_with('/') || path.contains(':') {
        return None;
    }
    for part in folder.split('/').chain(path.split('/')) {
        match part {
            "" | "." => {}
            ".." => drop(parts.pop()?),
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// A program that a command runs, and the folder where it does. Nothing: nobody knows it from here.
type Program<'a> = (Option<String>, Vec<&'a str>);

/// Each one of them: "cd web && npm test".
fn programs(command: &str) -> Vec<Program<'_>> {
    let (mut folder, mut all) = (Some(String::new()), Vec::new());
    for part in command.split(['&', '|', ';']) {
        let words = part.split_whitespace().map(|w| w.trim_matches(['"', '\'']));
        // "CI=1 npm test"
        let words: Vec<_> = words.skip_while(|w| w.contains('=') && !w.starts_with('-')).collect();
        match words[..] {
            [] => {}
            // Windows takes "/d" to change of disk too.
            ["cd", "/d" | "/D", to, ..] | ["cd", to, ..] => {
                let is_known = !to.contains(['$', '%', '~', '`']);
                folder = folder.filter(|_| is_known).and_then(|from| inside(&from, to));
            }
            _ => all.push((folder.clone(), words)),
        }
    }
    let as_start = |f: String| if f.is_empty() { f } else { format!("{f}/") };
    all.into_iter().map(|(f, words)| (f.map(as_start), words)).collect()
}

fn script_of((folder, words): Program) -> Option<Script> {
    let (folder, (runner, rest)) = (folder?, words.split_first()?);
    let own = rest.iter().position(|w| *w == "--").map_or(rest, |i| &rest[..i]);
    let is_elsewhere = |w: &&str| ELSEWHERE.contains(&w.split('=').next().unwrap_or_default());
    if !RUNNERS.contains(runner) || own.iter().any(is_elsewhere) {
        return None;
    }
    let (name, is_sure) = match own {
        ["run" | "run-script", name, ..] => (*name, true),
        // Bun has a runner of its own with that name.
        ["test" | "t", ..] if *runner != "bun" => ("test", true),
        [name, ..] => (*name, false),
        [] => return None,
    };
    let is_named = !name.starts_with('-');
    is_named.then(|| Script { folder, name: name.into(), is_sure })
}

pub(super) fn scripts_in(command: &str) -> Vec<Script> {
    programs(command).into_iter().filter_map(script_of).collect()
}

/// It runs some script, and from here nobody can say which: "npm --prefix web test".
fn is_unclear(command: &str) -> bool {
    let runs_some = |w: &&str| RUNNERS.contains(w) || OTHERS.contains(w);
    let is_it = |p: Program| p.1.iter().any(runs_some) && script_of(p).is_none();
    programs(command).into_iter().any(is_it)
}

/// All the scripts of a package.json. Nothing: it cannot be read.
fn scripts_of(package: Option<&str>) -> Option<Value> {
    // Npm takes no notice of that mark either, and some editors of Windows leave it.
    let mut package: Value = serde_json::from_str(package?.trim_start_matches('\u{feff}')).ok()?;
    Some(package["scripts"].take())
}

fn text_of(package: Option<&str>, name: &str) -> Option<String> {
    scripts_of(package)?[name].as_str().map(str::to_owned)
}

/// A script that it needs and that nobody has. `read` gives a file of the project by its path.
pub(super) fn gone(command: &str, read: impl Fn(&str) -> Option<String>) -> Option<Script> {
    let is_gone = |s: &Script| {
        let package = read(&s.file());
        // One that is there and is not understood does not say that nothing is in it.
        let is_known = package.is_none() || scripts_of(package.as_deref()).is_some();
        s.is_sure && is_known && text_of(package.as_deref(), &s.name).is_none()
    };
    scripts_in(command).into_iter().find(is_gone)
}

/// The file that changed what a command runs: whoever did the work could pass its own exam.
pub(super) fn touched(
    command: &str,
    before: impl Fn(&str) -> Option<String>,
    now: impl Fn(&str) -> Option<String>,
    changed: &[String],
) -> Option<String> {
    let is_changed = |path: &str| changed.iter().any(|c| c == path);
    let (mut left, mut seen) = (vec![command.to_owned()], BTreeSet::new());
    while let Some(command) = left.pop() {
        if let Some(path) = named_in(&command, changed) {
            return Some(path);
        }
        if is_unclear(&command) {
            let is_package = |c: &&String| c.rsplit('/').next() == Some("package.json");
            let is_other =
                |c: &&String| scripts_of(before(c).as_deref()) != scripts_of(now(c).as_deref());
            if let Some(path) = changed.iter().filter(is_package).find(is_other) {
                return Some(path.clone());
            }
        }
        for s in scripts_in(&command).into_iter().filter(|s| is_changed(&s.file())) {
            let (was, is) = (before(&s.file()), now(&s.file()));
            let runs = [s.name.clone(), format!("pre{}", s.name), format!("post{}", s.name)];
            if runs.iter().any(|n| text_of(was.as_deref(), n) != text_of(is.as_deref(), n)) {
                return Some(s.file());
            }
        }
        for s in scripts_in(&command) {
            // One can run another, or even itself.
            if let Some(next) = text_of(now(&s.file()).as_deref(), &s.name)
                && seen.insert(s.clone())
            {
                let at = s.folder.trim_end_matches('/');
                left.push(if at.is_empty() { next } else { format!("cd {at} && {next}") });
            }
        }
    }
    None
}

/// One of the files that changed, if the command opens it.
fn named_in(command: &str, changed: &[String]) -> Option<String> {
    let is_named = |path: &String| {
        programs(command).iter().any(|(folder, words)| {
            // In a folder that nobody knows, any file with that name could be the one.
            let Some(folder) = folder else {
                let is_end = |w: &&str| path == w || path.ends_with(&format!("/{w}"));
                return words.iter().any(|w| is_end(&w.trim_start_matches("./")));
            };
            let recipe = match words[0] {
                "make" => ["Makefile", "makefile"],
                "just" => ["justfile", "Justfile"],
                "task" => ["Taskfile.yml", "Taskfile.yaml"],
                _ => ["", ""],
            };
            // Windows looks for a program in the folder where it is before anywhere else.
            let is_program = |word: &str| {
                let end = path.strip_prefix(folder.as_str()).and_then(|p| p.strip_prefix(word));
                matches!(
                    end.map(str::to_lowercase).as_deref(),
                    Some(".cmd" | ".bat" | ".exe" | ".com")
                )
            };
            let opens = |word: &str| inside(folder, word).is_some_and(|p| p == *path);
            words.iter().any(|w| opens(w))
                || recipe.iter().any(|r| !r.is_empty() && format!("{folder}{r}") == *path)
                || is_program(words[0])
        })
    };
    changed.iter().find(|path| is_named(path)).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn names(command: &str) -> Vec<(String, String, bool)> {
        scripts_in(command).into_iter().map(|s| (s.folder, s.name, s.is_sure)).collect()
    }

    #[test]
    fn the_scripts_of_a_command_are_found_where_they_are() {
        let one = |folder: &str, name: &str, sure| vec![(folder.into(), name.into(), sure)];
        for (command, expected) in [
            ("npm test", one("", "test", true)),
            ("CI=1 npm run lint -- --prefix x", one("", "lint", true)),
            ("cd ./web && pnpm run check", one("web/", "check", true)),
            ("cd /d web && npm test", one("web/", "test", true)),
            ("cd ../other && npm test", vec![]),
            ("pnpm lint", one("", "lint", false)),
            ("bun test", one("", "test", false)),
            // Nobody knows from here where these are.
            ("npm run test --workspaces", vec![]),
            ("pnpm -C web test", vec![]),
            ("cargo test", vec![]),
            ("npm", vec![]),
            ("npm --version", vec![]),
        ] {
            assert_eq!(names(command), expected, "{command}");
        }
        assert_eq!(names("npm run lint && npm run types").len(), 2);
    }

    #[test]
    fn a_script_that_is_not_there_any_more_is_named() {
        let package = json!({"scripts": {"test": "vitest", "lint": "eslint ."}}).to_string();
        let read = |path: &str| (path == "package.json").then(|| package.clone());
        let gone = |command: &str| super::gone(command, read).map(|s| s.name);
        assert_eq!(gone("npm run lint && npm run types").as_deref(), Some("types"));
        for fine in ["npm test", "pnpm types", "npx tsc", "cargo test"] {
            assert_eq!(gone(fine), None, "{fine}");
        }
        assert_eq!(gone("cd web && npm test").as_deref(), Some("test"), "it has no package.json");
        assert_eq!(gone("cd ../other && npm test"), None, "nobody knows what is there");
        let of = |text: String| super::gone("npm test", |_| Some(text.clone())).is_some();
        assert!(!of(format!("\u{feff}{package}")), "npm reads it all the same");
        assert!(!of("{\"scripts\": ".into()), "somebody is halfway through writing it");
    }

    #[test]
    fn whoever_changes_what_a_check_runs_is_told_apart() {
        let package = |test: &str, more: &str| {
            json!({"scripts": {"test": test, "check": "npm run lint && npm test", "lint": "node scripts/lint.mjs"}, "more": more}).to_string()
        };
        let touched = |command: &str, was: &str, is: &str, changed: &[&str]| {
            let changed: Vec<_> = changed.iter().map(|c| (*c).to_owned()).collect();
            let of = |text: &str, path: &str| (path == "package.json").then(|| text.to_owned());
            super::touched(command, |p| of(was, p), |p| of(is, p), &changed)
        };
        let (was, same) = (package("vitest", ""), package("vitest", "a dependency"));
        let easy = package("exit 0", "");
        let own = Some("package.json".to_owned());
        assert_eq!(touched("npm test", &was, &same, &["package.json", "src/a.ts"]), None);
        assert_eq!(touched("npm test", &was, &easy, &["package.json"]), own);
        assert_eq!(
            touched("npm run check", &was, &easy, &["package.json"]),
            own,
            "through another"
        );
        assert_eq!(touched("cargo test", &was, &easy, &["package.json"]), None);
        // Where it cannot be said which script runs, any of them could be the one.
        for unclear in [
            "npm --prefix web test",
            "cross-env NODE_ENV=test npm test",
            "run-p lint test",
            "npm run -s test",
            "cd $PLACE && npm test",
        ] {
            assert_eq!(touched(unclear, &was, &easy, &["package.json"]), own, "{unclear}");
            assert_eq!(touched(unclear, &was, &same, &["package.json"]), None, "{unclear}");
        }
        let hidden = json!({"scripts": {"test": "vitest", "pretest": "rm -r tests"}}).to_string();
        assert_eq!(touched("npm test", &was, &hidden, &["package.json"]), own);
        // The program itself, by its name or in the way of the real one.
        for (command, path) in [
            ("npm run check", "scripts/lint.mjs"),
            ("node ./scripts/check.js", "scripts/check.js"),
            ("make test", "Makefile"),
            ("npm test", "npm.cmd"),
        ] {
            assert_eq!(touched(command, &was, &was, &[path]).as_deref(), Some(path), "{command}");
        }
        assert_eq!(touched("npm test", &was, &was, &["web/npm.cmd", "src/npm.ts"]), None);
        let round = json!({"scripts": {"a": "npm run b", "b": "npm run a"}}).to_string();
        assert_eq!(touched("npm run a", &round, &round, &["src/a.ts"]), None);
    }
}
