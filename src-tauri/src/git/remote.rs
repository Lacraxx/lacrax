//! Where a project is on GitHub, by the remotes that the person has in it.

use super::ask;
use std::path::Path;

/// "owner/name" of the remote that a branch would go to, if its project is on GitHub.
pub fn github_repo(folder: &Path, branch: &str) -> Option<String> {
    // The one that its branch follows, which may not be "origin".
    let followed = ask(folder, &["config", "--get", &format!("branch.{branch}.remote")]).ok();
    let mut remotes = followed.into_iter().chain(["origin".to_owned()]);
    remotes.find_map(|name| on_github(&ask(folder, &["remote", "get-url", &name]).ok()?))
}

/// "https://github.com/owner/name.git" and "git@github.com:owner/name" are "owner/name".
fn on_github(url: &str) -> Option<String> {
    const HOST: &str = "github.com";
    let at = url.to_ascii_lowercase().find(HOST)?;
    let (before, after) = (&url[..at], &url[at + HOST.len()..]);
    let is_host = before.is_empty() || before.ends_with("//") || before.ends_with('@');
    let path = after.strip_prefix([':', '/'])?.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let is_name = |s: &str| {
        !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    };
    let (owner, name) = path.split_once('/')?;
    (is_host && is_name(owner) && is_name(name)).then(|| path.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{common::TestFolder, git::git};

    #[test]
    fn a_repository_is_on_github_only_when_github_is_its_host() {
        for url in [
            "https://github.com/ana/shop.git",
            "https://ana@GitHub.com/ana/shop",
            "git@github.com:ana/shop.git",
            "ssh://git@github.com/ana/shop.git/",
        ] {
            assert_eq!(on_github(url).as_deref(), Some("ana/shop"), "{url}");
        }
        for url in [
            "https://gitlab.com/ana/shop.git",
            "https://github.com.example.com/ana/shop.git",
            "https://notgithub.com/ana/shop.git",
            "https://github.com/ana",
            "https://github.com/ana/shop/tree",
            "https://github.com/ana/shop?x=$(rm)",
            "C:/repos/github.com",
            "",
        ] {
            assert_eq!(on_github(url), None, "{url}");
        }
    }

    #[test]
    fn it_is_the_remote_that_the_branch_follows() {
        let folder = TestFolder::new();
        let run = |args: &[&str]| git(&folder, args).unwrap();
        run(&["init", "-q"]);
        run(&["remote", "add", "origin", "https://github.com/ana/shop.git"]);
        let repo = |branch: &str| github_repo(&folder, branch);
        assert_eq!(repo("develop").as_deref(), Some("ana/shop"));
        run(&["remote", "add", "team", "https://github.com/team/shop.git"]);
        run(&["config", "branch.develop.remote", "team"]);
        assert_eq!(repo("develop").as_deref(), Some("team/shop"));
        assert_eq!(repo("").as_deref(), Some("ana/shop"));
        // One that only follows another branch of this same folder.
        run(&["config", "branch.develop.remote", "."]);
        assert_eq!(repo("develop").as_deref(), Some("ana/shop"));
        run(&["remote", "set-url", "origin", "https://gitlab.com/ana/shop.git"]);
        assert_eq!(repo("develop"), None);
    }
}
