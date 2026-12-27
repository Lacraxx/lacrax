//! The work of a task on GitHub: a pull request, and what never leaves.

use super::*;

/// The GitHub of the person: what GitHub CLI answers, and a folder that gets what is uploaded.
struct OnGithub(Bench);

impl OnGithub {
    fn new() -> Self {
        let g = Self(bench());
        let mut settings = g.0.engine.db().settings();
        settings.gh = settings.claude.clone();
        g.0.engine.db().set_data(Key::Settings, &settings).unwrap();
        fs::create_dir(g.remote()).unwrap();
        git_in(&g.remote(), &["init", "-q", "--bare"]);
        let instead = format!("url.{}.pushInsteadOf", g.remote().display());
        git_in(&g.repo(), &["config", &instead, "https://github.com/ana/shop.git"]);
        git_in(&g.repo(), &["remote", "add", "origin", "https://github.com/ana/shop.git"]);
        g.is(json!({"login": "ana", "permission": "WRITE", "visibility": "PRIVATE",
            "branches": [g.base()]}));
        g
    }
    fn repo(&self) -> PathBuf {
        self.0.dir.join("shop")
    }
    fn remote(&self) -> PathBuf {
        self.0.dir.join("github")
    }
    fn base(&self) -> String {
        git_says(&self.repo(), &["symbolic-ref", "--short", "HEAD"])
    }
    fn is(&self, state: Value) {
        fs::write(self.0.dir.join("home/gh.json"), state.to_string()).unwrap();
    }
    fn change(&self, key: &str, value: Value) {
        let mut state = self.state();
        state[key] = value;
        self.is(state);
    }
    fn state(&self) -> Value {
        let text = fs::read_to_string(self.0.dir.join("home/gh.json")).unwrap();
        serde_json::from_str(&text).unwrap()
    }
    fn uploaded(&self) -> String {
        git_says(&self.remote(), &["for-each-ref", "--format=%(refname:short) %(objectname)"])
    }
    fn tip(&self, t: &Task) -> String {
        git_says(&self.repo(), &["rev-parse", &t.branch])
    }
    /// A task whose agent has ended, and that the person has closed.
    fn closed(&self, text: &str) -> Task {
        let t = self.0.wait_for(&self.0.create(text).id, Status::Review);
        self.0.engine.close(&t.id, true).unwrap();
        self.0.engine.db().task(&t.id).unwrap()
    }
    fn seen(&self, t: &Task) -> PullTarget {
        self.0.engine.check_pull(&t.id).unwrap().target
    }
    fn publish(&self, t: &Task, seen: &PullTarget) -> Res<()> {
        self.0.engine.publish(&t.id, seen, "A title", "A text")
    }
    fn task(&self, t: &Task) -> Task {
        self.0.engine.db().task(&t.id).unwrap()
    }
}

#[test]
fn a_pull_request_takes_only_its_branch_to_github_and_only_when_the_person_says() {
    let g = OnGithub::new();
    let engine = &g.0.engine;
    let t = g.0.wait_for(&g.0.create("fix it").id, Status::Review);
    // Its last work is only in the copy, and would be left behind.
    assert_eq!(engine.check_pull(&t.id).unwrap_err().reason, Reason::TaskOpen);
    engine.close(&t.id, true).unwrap();
    let offer = engine.pull_offer(&t.id).unwrap();
    assert_eq!((offer.repo.as_str(), offer.is_behind), ("ana/shop", false));

    let check = engine.check_pull(&t.id).unwrap();
    let there = PullTarget {
        login: "ana".into(),
        repo: "ana/shop".into(),
        is_public: false,
        base: g.base(),
        url: String::new(),
    };
    assert_eq!(check.target, there);
    // The first commit of the person was never uploaded either.
    assert_eq!((check.text.as_str(), check.own_commits), ("Got: fix it", 1));
    assert_eq!(g.uploaded(), "", "looking uploaded something");

    let before = git_says(&g.repo(), &["status", "--porcelain", "--branch"]);
    g.publish(&t, &there).unwrap();
    assert_eq!(g.uploaded(), format!("{} {}", t.branch, g.tip(&t)));
    assert_eq!(git_says(&g.repo(), &["status", "--porcelain", "--branch"]), before);
    let pull = &g.state()["pulls"][0];
    assert_eq!(
        (&pull["title"], &pull["body"], &pull["head"], &pull["base"]),
        (&json!("A title"), &json!("A text"), &json!(t.branch), &json!(g.base()))
    );
    assert_eq!(g.task(&t).pull_request, "https://github.com/ana/shop/pull/1");
    assert!(!engine.pull_offer(&t.id).unwrap().is_behind);
}

#[test]
fn what_is_done_after_the_pull_request_goes_to_the_same_one() {
    let g = OnGithub::new();
    let t = g.closed("fix it");
    g.publish(&t, &g.seen(&t)).unwrap();
    g.0.engine.send(&t.id, Prompt { text: "permission ls".into(), ..Default::default() }).unwrap();
    let asks = g.0.wait_for(&t.id, Status::Permission);
    g.0.engine.answer(&t.id, &Bench::id(&asks), true, None, false).unwrap();
    g.0.wait_for(&t.id, Status::Review);
    g.0.engine.close(&t.id, true).unwrap();
    assert!(g.0.engine.pull_offer(&t.id).unwrap().is_behind);
    let seen = g.seen(&t);
    assert_eq!(seen.url, "https://github.com/ana/shop/pull/1");
    g.publish(&t, &seen).unwrap();
    assert_eq!(g.uploaded(), format!("{} {}", t.branch, g.tip(&t)));
    assert_eq!(g.state()["pulls"].as_array().unwrap().len(), 1);
    assert!(!g.0.engine.pull_offer(&t.id).unwrap().is_behind);
}

#[test]
fn a_pull_request_closed_on_github_leaves_room_for_another() {
    let g = OnGithub::new();
    let t = g.closed("fix it");
    let is = || g.0.engine.pull_state(&t.id).unwrap();
    assert_eq!(is(), None);
    g.publish(&t, &g.seen(&t)).unwrap();
    assert_eq!(is(), Some(PullState::Open));
    let turn = |key: &str, value: Value| {
        let mut state = g.state();
        state["pulls"][0][key] = value;
        g.is(state);
    };
    turn("state", json!("closed"));
    assert_eq!(is(), Some(PullState::Closed));
    let seen = g.seen(&t);
    assert_eq!(seen.url, "", "that one takes nothing else");
    g.publish(&t, &seen).unwrap();
    assert_eq!(g.task(&t).pull_request, "https://github.com/ana/shop/pull/2");
    assert_eq!(is(), Some(PullState::Open));
    // GitHub calls a merged one closed too.
    let mut state = g.state();
    state["pulls"][1]["state"] = json!("closed");
    state["pulls"][1]["merged"] = json!(true);
    g.is(state);
    assert_eq!(is(), Some(PullState::Merged));
    g.change("offline", json!(true));
    assert_eq!(g.0.engine.pull_state(&t.id).unwrap_err().reason, Reason::GithubSilent);
}

#[test]
fn a_pull_request_that_was_left_halfway_is_found_and_not_made_twice() {
    let g = OnGithub::new();
    let t = g.closed("fix it");
    let seen = g.seen(&t);
    // The branch goes up, and GitHub does not want the rest.
    g.change("refuses", json!("No commits between them"));
    let e = g.publish(&t, &seen).unwrap_err();
    assert_eq!(e, Reason::PullFailed.with("No commits between them"));
    assert_eq!(g.task(&t).pull_request, "");
    g.change("refuses", Value::Null);
    g.publish(&t, &seen).unwrap();

    // As if Lacrax had closed with it made, before writing it down.
    g.0.engine.db().set_pull(&t.id, "", "").unwrap();
    // It is no longer what the person saw: a second one would be made.
    assert_eq!(g.publish(&t, &seen).unwrap_err().reason, Reason::PullChanged);
    let seen = g.seen(&t);
    assert_eq!(g.task(&t).pull_request, seen.url);
    assert_eq!(g.state()["pulls"].as_array().unwrap().len(), 1);
}

#[test]
fn two_presses_at_once_make_one_pull_request() {
    let g = OnGithub::new();
    let t = g.closed("fix it");
    let seen = g.seen(&t);
    // Long enough for the second one to ask before the first one ends.
    g.change("slow", json!(1500));
    assert_eq!(at_once(|| g.publish(&t, &seen).is_ok()), 1);
    assert_eq!(g.state()["pulls"].as_array().unwrap().len(), 1);
}

#[test]
fn looking_while_it_uploads_does_not_forget_what_was_uploaded() {
    let g = OnGithub::new();
    let t = g.closed("fix it");
    g.publish(&t, &g.seen(&t)).unwrap();
    let url = g.task(&t).pull_request;
    g.0.engine.db().set_pull(&t.id, "", "").unwrap();
    g.change("slow_look", json!(1500));
    std::thread::scope(|s| {
        let look = s.spawn(|| g.seen(&t));
        sleep(Duration::from_millis(1000));
        // The upload ends while GitHub is still answering.
        g.0.engine.db().set_pull(&t.id, "", "its commit").unwrap();
        assert_eq!(look.join().unwrap().url, url);
    });
    assert_eq!(g.task(&t).uploaded, "its commit");
}

#[test]
fn nothing_is_uploaded_when_it_is_not_what_the_person_saw() {
    let g = OnGithub::new();
    let t = g.closed("fix it");
    let seen = g.seen(&t);
    let changes = [
        ("visibility", json!("PUBLIC"), Reason::PullChanged),
        ("login", json!("another"), Reason::PullChanged),
        ("branches", json!([]), Reason::PullChanged),
        ("permission", json!("READ"), Reason::RepoReadOnly),
        ("offline", json!(true), Reason::GithubSilent),
        ("login", Value::Null, Reason::GithubSignedOut),
    ];
    for (key, value, reason) in changes {
        let before = g.state();
        g.change(key, value);
        assert_eq!(g.publish(&t, &seen).unwrap_err().reason, reason, "{key}");
        g.is(before);
    }
    git_in(&g.repo(), &["remote", "set-url", "origin", "https://github.com/other/shop.git"]);
    assert_eq!(g.publish(&t, &seen).unwrap_err().reason, Reason::PullChanged);
    git_in(&g.repo(), &["remote", "set-url", "origin", "https://gitlab.com/ana/shop.git"]);
    assert_eq!(g.publish(&t, &seen).unwrap_err().reason, Reason::NotOnGithub);
    assert_eq!(g.0.engine.pull_offer(&t.id).unwrap().repo, "");
    assert_eq!((g.uploaded().as_str(), &g.state()["pulls"]), ("", &Value::Null));
}

#[test]
fn a_key_that_the_agent_put_in_a_commit_never_leaves() {
    let g = OnGithub::new();
    fill(&g.repo(), &[(".gitignore", ".env\n")], &[(".env", "KEY=1")]);
    let t = g.0.wait_for(&g.0.create("fix it").id, Status::Review);
    let copy = Path::new(&t.folder);
    git_in(copy, &["add", "--force", ".env"]);
    git_in(copy, &["commit", "-qm", "by mistake"]);
    git_in(copy, &["rm", "-q", "--cached", ".env"]);
    git_in(copy, &["commit", "-qm", "take it out"]);
    g.0.engine.close(&t.id, true).unwrap();
    let e = g.0.engine.check_pull(&t.id).unwrap_err();
    assert_eq!(e, Reason::KeysInBranch.with(".env"));
    let seen = PullTarget {
        login: "ana".into(),
        repo: "ana/shop".into(),
        is_public: false,
        base: g.base(),
        url: String::new(),
    };
    assert_eq!(g.publish(&t, &seen).unwrap_err().reason, Reason::KeysInBranch);
    assert_eq!(g.uploaded(), "");
}

#[test]
fn github_says_whose_session_it_has_or_what_is_missing() {
    let g = OnGithub::new();
    let engine = &g.0.engine;
    let is = |state, login: &str| Github { state, login: login.into() };
    assert_eq!(engine.github().unwrap(), is(Connection::Ready, "ana"));
    let repos = engine.project_repos().unwrap();
    assert_eq!(repos.iter().map(|p| p.repo.as_str()).collect::<Vec<_>>(), ["ana/shop"]);
    g.change("login", Value::Null);
    assert_eq!(engine.github().unwrap(), is(Connection::SignedOut, ""));
    // It signs in without asking anything first. Out of Windows it takes a terminal, and a screen.
    #[cfg(windows)]
    engine.sign_in_github().unwrap();
    #[cfg(unix)]
    g.change("login", json!("ana"));
    let t0 = Instant::now();
    while engine.github().unwrap().state != Connection::Ready {
        assert!(t0.elapsed() < Duration::from_secs(20), "it never signed in");
        sleep(Duration::from_millis(100));
    }
    g.change("offline", json!(true));
    assert_eq!(engine.github().unwrap_err().reason, Reason::GithubSilent);
    let gone = Settings { gh: "C:/nowhere/gh.exe".into(), ..engine.db().settings() };
    engine.db().set_data(Key::Settings, &gone).unwrap();
    assert_eq!(engine.github().unwrap(), is(Connection::Missing, ""));
}
