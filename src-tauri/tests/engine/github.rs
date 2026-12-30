//! The session of the person on GitHub.

use super::*;

#[test]
fn github_says_whose_session_it_has_or_what_is_missing() {
    let m = bench();
    let engine = &m.engine;
    // What GitHub CLI answers. The false one is the same program as the false Claude.
    let is_there = |state: Value| fs::write(m.dir.join("home/gh.json"), state.to_string()).unwrap();
    is_there(json!({"login": "ana"}));
    let gh = Settings { gh: env!("CARGO_BIN_EXE_fake-claude").into(), ..engine.db().settings() };
    engine.db().set_data(Key::Settings, &gh).unwrap();
    let url = "https://github.com/ana/shop.git";
    git_in(&m.dir.join("shop"), &["remote", "add", "origin", url]);
    let is = |state, login: &str| Github { state, login: login.into() };
    assert_eq!(engine.github().unwrap(), is(Connection::Ready, "ana"));
    let repos = engine.project_repos().unwrap();
    assert_eq!(repos.iter().map(|p| p.repo.as_str()).collect::<Vec<_>>(), ["ana/shop"]);
    is_there(json!({ "login": null }));
    assert_eq!(engine.github().unwrap(), is(Connection::SignedOut, ""));
    // It signs in without asking anything first. Out of Windows it takes a terminal, and a screen.
    #[cfg(windows)]
    engine.sign_in_github().unwrap();
    #[cfg(unix)]
    is_there(json!({"login": "ana"}));
    let t0 = Instant::now();
    while engine.github().unwrap().state != Connection::Ready {
        assert!(t0.elapsed() < Duration::from_secs(20), "it never signed in");
        sleep(Duration::from_millis(100));
    }
    is_there(json!({"login": "ana", "offline": true}));
    assert_eq!(engine.github().unwrap_err().reason, Reason::GithubSilent);
    let gone = Settings { gh: "C:/nowhere/gh.exe".into(), ..engine.db().settings() };
    engine.db().set_data(Key::Settings, &gone).unwrap();
    assert_eq!(engine.github().unwrap(), is(Connection::Missing, ""));
}
