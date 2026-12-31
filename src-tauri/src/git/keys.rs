//! The keys of the person: the `.env` files that git does not keep. Nobody else has a copy of them.

use super::git;
use crate::common::{Reason, Res};
use std::path::Path;

/// How far down they are looked for when there is no Git to ask.
const DEEP: u32 = 4;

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
    match keys_of_git(folder) {
        // All of them: nobody says which ones are kept.
        Err(e) if e.reason == Reason::GitMissing => Ok(keys_by_name(folder, "", DEEP)),
        keys => keys,
    }
}

fn keys_by_name(folder: &Path, inside: &str, deep: u32) -> Vec<String> {
    let mut keys = Vec::new();
    for x in std::fs::read_dir(folder.join(inside)).into_iter().flatten().flatten() {
        let path = format!("{inside}{}", x.file_name().to_string_lossy());
        // What a link leads to is not in the folder.
        let is_folder = x.file_type().is_ok_and(|t| t.is_dir());
        if has_keys(&path) && !is_folder {
            keys.push(path);
        } else if is_folder && deep > 1 && !path.ends_with("node_modules") {
            keys.extend(keys_by_name(folder, &format!("{path}/"), deep - 1));
        }
    }
    keys
}

fn keys_of_git(folder: &Path) -> Res<Vec<String>> {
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

    #[test]
    fn without_git_all_of_them_are_found_by_their_name() {
        let folder = TestFolder::new();
        fs::create_dir_all(folder.join("api/deep")).unwrap();
        fs::create_dir_all(folder.join("node_modules/x")).unwrap();
        for path in [".env", ".env.example", "api/deep/.env.local", "node_modules/x/.env"] {
            fs::write(folder.join(path), "KEY=1\n").unwrap();
        }
        let mut keys = keys_by_name(&folder, "", DEEP);
        keys.sort();
        assert_eq!(keys, [".env", "api/deep/.env.local"]);
    }
}
