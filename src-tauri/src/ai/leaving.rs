//! What takes work out of this computer. It is asked for each time, also by one that works alone.

/// A program and what it is told. Lacrax cannot take back any of these.
const LEAVES: &[(&str, &[&str])] = &[
    ("git", &["push"]),
    ("gh", &["pr", "create"]),
    ("gh", &["pr", "merge"]),
    ("gh", &["release", "create"]),
    ("npm", &["publish"]),
    ("pnpm", &["publish"]),
    ("yarn", &["publish"]),
    ("yarn", &["npm", "publish"]),
    ("bun", &["publish"]),
    ("cargo", &["publish"]),
    ("docker", &["push"]),
];

/// The same, with its options before or after, as the rules of Claude Code match a command.
pub fn patterns() -> impl Iterator<Item = String> {
    LEAVES.iter().flat_map(|(program, told)| {
        let told = told.join(" ");
        // With another "*" in it, the last one no longer takes in the command with nothing after.
        [
            format!("{program} {told} *"),
            format!("{program} -* {told}"),
            format!("{program} -* {told} *"),
        ]
    })
}

/// "C:\Git\git.exe" is git.
fn name_of(word: &str) -> &str {
    let name = word.rsplit(['/', '\\']).next().unwrap_or(word);
    [".exe", ".cmd"].iter().find_map(|end| name.strip_suffix(end)).unwrap_or(name)
}

/// After an option, anywhere: its value can have spaces, or be another command. As in `patterns`.
fn is_told(words: &[&str], told: &[&str]) -> bool {
    let has_options = words.first().is_some_and(|word| word.starts_with('-'));
    words.starts_with(told) || (has_options && words.windows(told.len()).any(|w| w == told))
}

/// By its words alone: what a script does inside is not seen here.
pub fn leaves(command: &str) -> bool {
    let command = command.to_lowercase();
    command.split([';', '|', '&', '\n']).any(|part| {
        let words = part.split(|c: char| c.is_whitespace() || "(){}`".contains(c));
        let words = words.map(|word| word.trim_matches(['"', '\''])).filter(|w| !w.is_empty());
        let words: Vec<_> = words.collect();
        let is_one = |(program, told): &(&str, &[&str])| {
            let mut all = words.iter().enumerate();
            all.any(|(at, word)| name_of(word) == *program && is_told(&words[at + 1..], told))
        };
        LEAVES.iter().any(is_one)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_goes_out_of_this_computer_is_known_however_it_is_written() {
        for command in [
            "git push",
            "git push --force origin main",
            "cd web && git add . && git push",
            "git -C web push origin main",
            "git --no-pager -c user.name=a push",
            r#"& "C:\Program Files (x86)\Git\bin\git.exe" push"#,
            "bash -lc 'git push'",
            "npm test; npm publish --access public",
            "pnpm --filter web publish",
            "yarn npm publish",
            "GH_TOKEN=x gh pr create --fill",
            "gh -R o/r release create v1",
            "echo $(git push)",
            r#"git -C "C:/my shop/web" push origin main"#,
            "git -C $(pwd) push",
            r#"git -C "$(git rev-parse --show-toplevel)" push"#,
            "git -C ${here} -c push.default=current push",
        ] {
            assert!(leaves(command), "{command}");
        }
    }

    #[test]
    fn what_only_looks_like_it_stays() {
        for command in [
            "",
            "git",
            "git status",
            "git commit -m \"push it\"",
            "git stash push",
            "git log --oneline; push",
            "git --version; push",
            "npm test",
            "npm run publish-docs",
            "gh pr list",
            "echo git-push",
            "docker build . -t shop push",
        ] {
            assert!(!leaves(command), "{command}");
        }
    }

    #[test]
    fn each_one_is_told_to_claude_in_its_three_ways() {
        let all: Vec<_> = patterns().collect();
        assert_eq!(all[..3], ["git push *", "git -* push", "git -* push *"]);
        assert_eq!(all.len(), LEAVES.len() * 3);
    }
}
