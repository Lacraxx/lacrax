//! The keys of the person: the `.env` files that git does not keep. Nobody else has a copy of them.

use super::git;
use crate::common::Res;
use std::path::Path;

/// "app/.env.local". One with an example of the keys, for others to fill in, has none.
pub(super) fn has_keys(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or_default().to_lowercase();
    let is_example =
        [".example", ".sample", ".template", ".dist"].iter().any(|e| name.ends_with(e));
    name.starts_with(".env") && !is_example
}

/// Any of them, also one that git keeps: no AI is shown what it says.
pub(crate) fn is_env(path: &str) -> bool {
    path.rsplit('/').next().is_some_and(|name| name.starts_with(".env"))
}

/// Lacrax makes no copy of these in git.
pub fn are_keys(folder: &Path, path: &str) -> bool {
    has_keys(path) && git(folder, &["ls-files", "--error-unmatch", "--", path]).is_err()
}

/// Those that there are, by their path in the folder.
pub fn keys_in(folder: &Path) -> Res<Vec<String>> {
    let others = |more: &[&str]| {
        git(folder, &[&["ls-files", "--others", "--exclude-standard", "-z"], more].concat())
    };
    // With --directory, a whole ignored folder such as node_modules is not walked.
    let all = [others(&["--ignored", "--directory"])?, others(&[])?].concat();
    let mut keys = Vec::new();
    for path in all.split('\0').filter(|p| !p.is_empty()) {
        if has_keys(path) {
            keys.push(path.to_owned());
        } else if path.ends_with('/') {
            // Only what is right in it: they are where a program looks for them, never deep inside.
            let inside = std::fs::read_dir(folder.join(path)).into_iter().flatten().flatten();
            let names = inside.map(|x| x.file_name().to_string_lossy().into_owned());
            keys.extend(names.filter(|name| has_keys(name)).map(|name| format!("{path}{name}")));
        }
    }
    Ok(keys)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::TestFolder;
    use std::fs;

    #[test]
    fn the_keys_are_the_env_files_that_git_does_not_keep() {
        let folder = TestFolder::new();
        let run = |args: &[&str]| git(&folder, args).unwrap();
        run(&["init", "-q"]);
        fs::create_dir_all(folder.join("api")).unwrap();
        fs::write(folder.join(".gitignore"), ".env\nconfig/\n").unwrap();
        fs::create_dir_all(folder.join("config/deep")).unwrap();
        let all =
            [".env", ".env.shared", ".env.example", "api/.env", "api/.env.local", "config/.env"];
        for path in all {
            fs::write(folder.join(path), "KEY=1\n").unwrap();
        }
        run(&["add", ".gitignore", ".env.shared"]);
        let mut keys = keys_in(&folder).unwrap();
        keys.sort();
        assert_eq!(keys, [".env", "api/.env", "api/.env.local", "config/.env"]);
        assert!(are_keys(&folder, "api/.env.local"));
        for path in [".env.shared", ".env.example", "src/env.ts"] {
            assert!(!are_keys(&folder, path), "{path}");
        }
    }
}
