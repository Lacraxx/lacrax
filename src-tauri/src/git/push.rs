//! Uploads the branch of a task to GitHub, and says before what would go with it.

use super::{command, git, is_env, is_ignored};
use crate::common::{Reason, Res};
use std::{collections::BTreeSet, path::Path};

/// A remote of the person that is on GitHub.
pub struct GithubRemote {
    /// "origin", or how the person calls it.
    pub name: String,
    /// "owner/name".
    pub repo: String,
}

/// The one that a branch would go to, if its project is on GitHub.
pub fn github_remote(repo: &Path, branch: &str) -> Option<GithubRemote> {
    let ask = |args: &[&str]| git(repo, args).ok().map(|s| s.trim().to_owned());
    // The one that its branch follows, which may not be "origin".
    let followed = ask(&["config", "--get", &format!("branch.{branch}.remote")]);
    let mut remotes = followed.into_iter().chain(["origin".to_owned()]);
    remotes.find_map(|name| {
        let repo = on_github(&ask(&["remote", "get-url", &name])?)?;
        Some(GithubRemote { name, repo })
    })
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

/// The last commit of a branch.
pub fn tip(repo: &Path, branch: &str) -> Res<String> {
    let name = format!("refs/heads/{branch}");
    let found = git(repo, &["rev-parse", "--verify", "--quiet", &name]);
    found.map(|s| s.trim().to_owned()).map_err(|_| Reason::BranchMissing.with(branch))
}

/// Those of one remote: what is on another server of the person is still new for this one.
fn branches_of(remote: &str) -> String {
    format!("--remotes={remote}")
}

/// How many commits up to this one the remote does not have, as far as this folder knows.
pub fn commits_missing(repo: &Path, remote: &str, commit: &str) -> Res<u32> {
    let n = git(repo, &["rev-list", "--count", commit, "--not", &branches_of(remote)])?;
    Ok(n.trim().parse().unwrap_or(0))
}

/// The .env files that git ignores in the folder of the person, but some commit to upload has.
pub fn keys_to_upload(repo: &Path, remote: &str, commit: &str) -> Res<Vec<String>> {
    // Commit by commit: one that a later commit deletes would be published all the same.
    let names = ["log", "--format=", "--name-only", "--no-renames", "--diff-filter=d", "-m", "-z"];
    let all = git(repo, &[&names[..], &[commit, "--not", &branches_of(remote)]].concat())?;
    let all: BTreeSet<&str> = all.split('\0').map(str::trim).filter(|p| is_env(p)).collect();
    Ok(all.into_iter().filter(|p| is_ignored(repo, p)).map(str::to_owned).collect())
}

/// Whether the project checks something before each push, which Lacrax does not run.
pub fn has_push_hook(repo: &Path) -> bool {
    let ask = |args: &[&str]| git(repo, args).unwrap_or_default().trim().to_owned();
    let folders = ask(&["config", "--type=path", "--get-all", "core.hooksPath"]);
    // The last one is ours: NO_HOOKS.
    let folder = match folders.lines().rev().nth(1) {
        Some(folder) => folder.to_owned(),
        None => format!("{}/hooks", ask(&["rev-parse", "--git-common-dir"])),
    };
    // Husky fills a folder of its own with every hook, and leaves those of the project outside.
    let folder = folder.strip_suffix("/_").unwrap_or(&folder);
    repo.join(folder).join("pre-push").is_file()
}

/// Git takes the longest rule: with this one, none of the configuration changes the address.
fn exactly(url: &str) -> [String; 2] {
    ["insteadOf", "pushInsteadOf"].map(|rule| format!("url.{url}.{rule}={url}"))
}

/// Uploads one commit as a branch and nothing else, never over what is already there.
pub fn push(repo: &Path, gh: &Path, to: &str, commit: &str, branch: &str) -> Res<()> {
    let url = format!("https://github.com/{to}.git");
    let [fetch, push] = exactly(&url);
    let gh = gh.to_string_lossy().replace('\\', "/").replace('\'', r"'\''");
    let done = command(repo)
        .args(["-c", &fetch, "-c", &push])
        // Git asks GitHub CLI for the session by itself: it does not go through here.
        .args(["-c", "credential.helper="])
        .args(["-c", &format!("credential.helper=!'{gh}' auth git-credential")])
        // Without it, a failure: nobody would see the question.
        .args(["-c", "core.askPass="])
        .env_remove("GIT_ASKPASS")
        .env_remove("SSH_ASKPASS")
        .env("GIT_TERMINAL_PROMPT", "0")
        // Two minutes with nothing going through: the connection is gone.
        .args(["-c", "http.lowSpeedLimit=1", "-c", "http.lowSpeedTime=120"])
        .env("LC_ALL", "C")
        // Whatever the person has configured, only what they were shown.
        .args(["push", "--porcelain", "--no-follow-tags", "--no-signed"])
        .arg("--recurse-submodules=no")
        .arg(url)
        .arg(format!("{commit}:refs/heads/{branch}"))
        .output()
        .map_err(|e| Reason::GitMissing.with(e))?;
    if done.status.success() {
        return Ok(());
    }
    // "!	<commit>:refs/heads/x	[rejected] (non-fast-forward)"
    if String::from_utf8_lossy(&done.stdout).contains("[rejected]") {
        return Err(Reason::BranchTaken.with(branch));
    }
    Err(Reason::PushFailed.with(what_it_said(&String::from_utf8_lossy(&done.stderr))))
}

/// GitHub explains why it refuses, among what git says of its own.
fn what_it_said(stderr: &str) -> String {
    let of_github = stderr.lines().filter_map(|l| l.strip_prefix("remote:")).map(str::trim);
    let of_github: Vec<_> = of_github.filter(|l| !l.is_empty()).collect();
    if of_github.is_empty() { stderr.trim().to_owned() } else { of_github.join(" ") }
}

#[cfg(test)]
mod tests;
