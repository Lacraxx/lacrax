//! GitHub, through its official program: it has the session of the person, that Lacrax never sees.

use crate::common::{Problem, Program, Reason, Res, as_text, find, no_window};
use serde::Serialize;
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const HOST: &str = "github.com";

const PROGRAM: Program = Program {
    missing: Reason::GithubMissing,
    // The window says the same of the three: that it is not here, and where to get it.
    moved: Reason::GithubMissing,
    not_opened: Reason::GithubMissing,
    silent: Reason::GithubSilent,
    // "gh version 2.102.0 (2026-11-05)"
    version_at: 2,
};

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum Connection {
    Ready,
    SignedOut,
    /// GitHub CLI is not on this machine.
    Missing,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Github {
    pub state: Connection,
    /// Whose account it is.
    pub login: String,
}

pub fn locate(chosen: &str) -> Res<PathBuf> {
    PROGRAM.locate(chosen, || {
        // Its own folder too: installed while Lacrax is open, the PATH does not have it yet.
        let own = std::env::var_os("ProgramFiles").map(|p| Path::new(&p).join("GitHub CLI"));
        find(&[if cfg!(windows) { "gh.exe" } else { "gh" }], own)
    })
}

pub fn version(gh: &Path) -> Res<String> {
    PROGRAM.version(no_window(&mut Command::new(gh)))
}

/// Asks GitHub for something. Opened in a folder of Lacrax: in a project it would read its git.
fn ask(gh: &Path, folder: &Path, what: &str) -> Res<Value> {
    let mut c = Command::new(gh);
    no_window(&mut c).args(["api", what, "--hostname", HOST]).current_dir(folder);
    c.env("GH_PROMPT_DISABLED", "1").env("GH_NO_UPDATE_NOTIFIER", "1").stdin(Stdio::null());
    let done = c.output().map_err(|e| Reason::GithubMissing.with(e))?;
    let answer: Value = serde_json::from_slice(&done.stdout).unwrap_or_default();
    read(done.status.code(), answer, &String::from_utf8_lossy(&done.stderr))
}

fn read(code: Option<i32>, answer: Value, stderr: &str) -> Res<Value> {
    // 4: it has no session. 401: it had one, that GitHub no longer takes.
    if code == Some(4) || answer["status"] == "401" {
        return Err(Reason::GithubSignedOut.into());
    }
    if answer.is_null() {
        return Err(Reason::GithubSilent.with(stderr.trim()));
    }
    if code == Some(0) {
        return Ok(answer);
    }
    Err(Reason::GithubFailed.with(answer["message"].as_str().unwrap_or(stderr.trim())))
}

pub fn account(gh: &Path, folder: &Path) -> Res<Github> {
    let of = |state, login: &str| Github { state, login: login.to_owned() };
    match ask(gh, folder, "user") {
        Ok(user) => Ok(of(Connection::Ready, as_text(&user["login"]))),
        Err(Problem { reason: Reason::GithubSignedOut, .. }) => Ok(of(Connection::SignedOut, "")),
        Err(e) => Err(e),
    }
}

pub fn sign_in(gh: &Path, folder: &Path) -> Res<()> {
    let mut c = Command::new(gh);
    c.args(["auth", "login", "--hostname", HOST]).current_dir(folder);
    // Otherwise it first offers to change the git of the person, which nobody needs here.
    c.env("GH_PROMPT_DISABLED", "1");
    PROGRAM.sign_in(c.args(["--git-protocol", "https", "--web"])).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn why_github_did_not_answer_is_told_apart() {
        let why = |code, answer: Value, stderr: &str| read(Some(code), answer, stderr).unwrap_err();
        // As version 2.102 of GitHub CLI says each one.
        assert_eq!(
            why(4, Value::Null, "please run: gh auth login").reason,
            Reason::GithubSignedOut
        );
        let expired = json!({"message": "Bad credentials", "status": "401"});
        assert_eq!(why(1, expired, "gh: Bad").reason, Reason::GithubSignedOut);
        let offline = why(1, Value::Null, "dial tcp: no such host\n");
        assert_eq!(offline, Reason::GithubSilent.with("dial tcp: no such host"));
        let refused = json!({"message": "API rate limit exceeded", "status": "403"});
        let refused = why(1, refused, "gh: rate limit (HTTP 403)");
        assert_eq!(refused, Reason::GithubFailed.with("API rate limit exceeded"));
    }
}
