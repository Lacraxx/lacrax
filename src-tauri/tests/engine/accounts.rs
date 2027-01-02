//! The account of an AI and its plan, and what waits when its session is over.

use super::*;

#[test]
fn the_account_is_known_before_any_task_and_each_answer_brings_it_up_to_date() {
    let m = bench();
    assert!(m.engine.load_state().unwrap().accounts[0].account.is_none());
    m.engine.refresh_account(Ai::CLAUDE).unwrap();
    let mut s = m.engine.load_state().unwrap();
    let account = s.accounts.remove(0).account.unwrap();
    assert_eq!((account.email.as_str(), account.plan.as_str()), ("someone@example.com", "Max"));
    assert_eq!(account.models[0].efforts, ["low", "high"]);
    let used = |m: &Bench| -> Vec<(String, i64)> {
        let limits = m.engine.load_state().unwrap().accounts.remove(0).limits;
        limits.into_iter().map(|l| (l.kind, l.used.round() as i64)).collect()
    };
    assert_eq!(used(&m), [("session".into(), 20), ("weekly_scoped".into(), 5)]);
    m.wait_for(&m.create("fix it").id, Status::Idle);
    let known = [("session".into(), 55), ("weekly_all".into(), 29), ("weekly_scoped".into(), 5)];
    assert_eq!(used(&m), known);
}

#[test]
fn what_the_program_of_before_says_late_is_of_nobody() {
    let m = bench();
    let (hold, held) = (m.dir.join("home/hold-it"), m.dir.join("home/held"));
    fs::write(&hold, "").unwrap();
    std::thread::scope(|s| {
        let late = s.spawn(|| m.engine.refresh_account(Ai::CLAUDE));
        while !held.exists() {
            sleep(Duration::from_millis(20));
        }
        let another = m.dir.join(format!("another{}", std::env::consts::EXE_SUFFIX));
        fs::copy(env!("CARGO_BIN_EXE_fake-claude"), &another).unwrap();
        {
            let db = m.engine.db();
            let claude = another.to_string_lossy().into_owned();
            db.set_data(Key::Settings, &Settings { claude, ..db.settings() }).unwrap();
        }
        fs::remove_file(&hold).unwrap();
        late.join().unwrap().unwrap();
    });
    let account = || m.engine.load_state().unwrap().accounts.remove(0).account;
    assert!(account().is_none());
    m.engine.refresh_account(Ai::CLAUDE).unwrap();
    assert_eq!(account().unwrap().email, "someone@example.com");
}

#[test]
fn claude_code_brings_its_own_new_version_or_says_why_not() {
    let m = bench();
    m.engine.update_program(Ai::CLAUDE).unwrap();
    fs::write(m.dir.join("home/offline"), "").unwrap();
    let problem = m.engine.update_program(Ai::CLAUDE).unwrap_err();
    assert_eq!(problem.reason, Reason::ClaudeNotUpdated);
    assert_eq!(problem.detail, "Unable to fetch latest version");
}

/// A winget that only does this.
fn winget(m: &Bench, does: &str) -> PathBuf {
    let (name, first) =
        if cfg!(windows) { ("winget.cmd", "@echo off\r") } else { ("winget", "#!/bin/sh") };
    let file = m.dir.join(name);
    write_hook(&file, &format!("{first}\n{does}\n"));
    file
}

#[test]
fn the_program_of_an_ai_is_brought_and_what_counts_is_that_it_is_there() {
    let m = bench();
    let install = |does: &str| m.engine.install_with(&winget(&m, does), Ai::CODEX);
    assert_eq!(install("exit 0"), Ok(true), "it had a session already");
    assert_eq!(install("exit 1"), Ok(true), "it was here, whatever winget said");
    let db = m.engine.db();
    db.set_data(Key::Settings, &Settings { codex: "nowhere/codex".into(), ..Default::default() })
        .unwrap();
    drop(db);
    assert_eq!(
        install("echo No connection\nexit 1"),
        Err(Reason::NotInstalled.with("No connection"))
    );
    assert_eq!(install("exit 0"), Err(Reason::CodexMoved.into()), "winget said yes, and it is not");
    let gone = m.engine.install_with(&m.dir.join("gone.exe"), Ai::CODEX).unwrap_err();
    assert_eq!(gone.reason, Reason::NotInstalled, "nobody stopped it");
}

#[test]
fn bringing_a_program_can_be_stopped_with_all_it_opened() {
    let m = bench();
    let slow = winget(&m, LONG);
    let t0 = Instant::now();
    let said = std::thread::scope(|s| {
        let coming = s.spawn(|| m.engine.install_with(&slow, Ai::CODEX));
        while !coming.is_finished() {
            // Only its own: the other one goes on.
            m.engine.stop_installing(Ai::CLAUDE);
            sleep(Duration::from_millis(300));
            assert!(t0.elapsed() < Duration::from_secs(20), "it did not stop");
            m.engine.stop_installing(Ai::CODEX);
        }
        coming.join().unwrap()
    });
    assert_eq!(said, Err(Reason::StoppedByPerson.into()));
}

#[test]
fn a_stop_counts_also_when_winget_had_already_ended() {
    let m = bench();
    // It is pressed at the last moment: winget ends well all the same.
    let ended = m.dir.join("ended");
    let quick = winget(&m, &format!("echo yes > \"{}\"", ended.display()));
    let said = std::thread::scope(|s| {
        // Once winget ends it has to read the history: here it waits for it until the stop.
        let history = m.engine.db();
        let coming = s.spawn(|| m.engine.install_with(&quick, Ai::CLAUDE));
        while !ended.exists() {
            sleep(Duration::from_millis(1));
        }
        sleep(Duration::from_millis(200));
        m.engine.stop_installing(Ai::CLAUDE);
        drop(history);
        coming.join().unwrap()
    });
    assert_eq!(said, Err(Reason::StoppedByPerson.into()));
}

#[test]
fn what_is_left_of_the_plan_is_learned_also_if_the_window_reads_it_first() {
    let m = bench();
    let t = m.create("fix it");
    m.read_to_the_end(&t.id);
    m.wait_for(&t.id, Status::Idle);
    let limits = m.engine.load_state().unwrap().accounts.remove(0).limits;
    assert_eq!(limits.iter().map(|l| l.used.round()).collect::<Vec<_>>(), [55.0, 29.0]);
}

/// What was said in a task, without what its agent did.
fn said(m: &Bench, id: &str) -> Vec<(MessageKind, String)> {
    told(m, id).into_iter().filter(|(kind, _)| *kind != MessageKind::Action).collect()
}

fn signed_in(m: &Bench) -> bool {
    m.engine.load_state().unwrap().accounts.remove(0).account.unwrap().signed_in
}

#[test]
fn without_a_session_it_says_so_and_nothing_of_that_stays_in_the_conversation() {
    let m = bench();
    m.engine.refresh_account(Ai::CLAUDE).unwrap();
    let t = m.create("expired one");
    let session = t.session.clone();
    let stopped = m.wait_for(&t.id, Status::Stopped);
    assert_eq!(asked(&stopped)["reason"], "claude_signed_out");
    assert!(!signed_in(&m), "the sidebar asks to sign in");
    assert_eq!(told(&m, &t.id), [(MessageKind::User, "expired one".into())]);
    // Pressing again without signing in: neither it nor "go on" pile up.
    m.engine.resume(&t.id, Prompt::default(), "Go on").unwrap();
    m.wait_for(&t.id, Status::Stopped);
    fs::write(Path::new(&t.folder).join("signed-in"), "").unwrap();
    m.engine
        .resume(&t.id, Prompt { text: "and be brief".into(), ..Default::default() }, "Go on")
        .unwrap();
    let t = m.wait_for(&t.id, Status::Idle);
    let asked = "expired one\n\nand be brief".to_owned();
    let answer = (MessageKind::Text, format!("Got: {asked}"));
    assert_eq!(said(&m, &t.id), [(MessageKind::User, asked), answer]);
    assert_ne!(t.session, session, "a conversation with nothing before it");
    assert!(signed_in(&m), "it worked: there is a session");
}

#[test]
fn a_message_that_failed_after_others_goes_again_as_it_was() {
    let m = bench();
    let t = m.wait_for(&m.create("fix it").id, Status::Idle);
    let first = said(&m, &t.id);
    m.engine.send(&t.id, Prompt { text: "expired and more".into(), ..Default::default() }).unwrap();
    m.wait_for(&t.id, Status::Stopped);
    fs::write(Path::new(&t.folder).join("signed-in"), "").unwrap();
    m.engine.resume(&t.id, Prompt::default(), "Go on").unwrap();
    let after = m.wait_for(&t.id, Status::Idle);
    assert_eq!(after.session, t.session, "what was said before is still there");
    let new = [
        (MessageKind::User, "expired and more".into()),
        (MessageKind::Text, "Got: expired and more".into()),
    ];
    assert_eq!(said(&m, &t.id), [first, new.into()].concat());
}

#[test]
fn signing_in_sends_again_what_was_left_waiting_and_only_that() {
    let m = bench();
    m.engine.refresh_account(Ai::CLAUDE).unwrap();
    let (waits, other) = (m.create("expired one"), m.create("error"));
    let waits = m.wait_for(&waits.id, Status::Stopped);
    m.wait_for(&other.id, Status::Stopped);
    // It still says whose account it is: that proves nothing.
    let expired = m.dir.join("home/expired");
    fs::write(&expired, "").unwrap();
    m.engine.refresh_account(Ai::CLAUDE).unwrap();
    assert!(!signed_in(&m));
    assert_eq!(m.engine.db().task(&waits.id).unwrap().status, Status::Stopped);
    fs::remove_file(&expired).unwrap();
    fs::write(Path::new(&waits.folder).join("signed-in"), "").unwrap();
    m.engine.refresh_account(Ai::CLAUDE).unwrap();
    assert!(signed_in(&m));
    m.wait_for(&waits.id, Status::Idle);
    assert_eq!(said(&m, &waits.id).len(), 2);
    assert_eq!(m.engine.db().task(&other.id).unwrap().status, Status::Stopped);
    // Once: what is opened later finds nothing left to send.
    m.engine.refresh_account(Ai::CLAUDE).unwrap();
    assert_eq!(m.engine.db().task(&waits.id).unwrap().status, Status::Idle);
}

#[test]
fn what_is_sent_again_goes_as_the_person_chose_for_it() {
    let m = bench();
    m.engine.refresh_account(Ai::CLAUDE).unwrap();
    let t = m.wait_for(&m.create("expired one").id, Status::Stopped);
    let plan =
        Prompt { text: "only a plan".into(), permissions: "plan".into(), ..Prompt::default() };
    m.engine.send_at_work(&t.id, plan).unwrap();
    fs::write(Path::new(&t.folder).join("signed-in"), "").unwrap();
    m.engine.refresh_account(Ai::CLAUDE).unwrap();
    assert_eq!(m.wait_for(&t.id, Status::Idle).permissions, "plan");
}

#[test]
fn a_message_changes_its_turn_whole_or_not_at_all() {
    let m = bench();
    let (t, other) = (m.create("expired one"), m.create("expired two"));
    m.wait_for(&t.id, Status::Stopped);
    m.wait_for(&other.id, Status::Stopped);
    let db = m.engine.db();
    let ids = |task: &str| db.turns(task).unwrap().into_iter().map(|t| t.id).collect::<Vec<_>>();
    let before = ids(&t.id);
    // It cannot go in: that turn is already of another task.
    let taken = db.turns(&other.id).unwrap().remove(0);
    assert!(db.replace_turn(&t.id, &before[0], &taken, "another").is_err());
    assert_eq!(ids(&t.id), before, "what was asked for is still there");
    assert_eq!(db.task(&t.id).unwrap().session, t.session);
}

#[test]
fn one_that_was_halfway_does_not_keep_the_others_from_being_sent_again() {
    let m = bench();
    m.engine.refresh_account(Ai::CLAUDE).unwrap();
    let all = ["expires one", "expired one", "expires two"].map(|text| m.create(text));
    let [half, waits, _] = all.map(|t| m.wait_for(&t.id, Status::Stopped));
    fs::write(Path::new(&waits.folder).join("signed-in"), "").unwrap();
    m.engine.refresh_account(Ai::CLAUDE).unwrap();
    m.wait_for(&waits.id, Status::Idle);
    // What to do with it is up to the person: its AI did read it.
    assert_eq!(m.engine.db().task(&half.id).unwrap().status, Status::Stopped);
    assert_eq!(told(&m, &half.id).len(), 2);
}

#[test]
fn git_is_brought_for_this_person_alone_and_what_counts_is_that_it_is_there() {
    let m = bench();
    let install = |does: &str| m.engine.install_git_with(&winget(&m, does));
    let asked = m.dir.join("asked");
    let all = if cfg!(windows) { "%*" } else { "$*" };
    let says = format!("echo {all} > \"{}\"\nexit 1", asked.display());
    assert_eq!(install(&says), Ok(()), "it was here, whatever winget said");
    let asked = fs::read_to_string(asked).unwrap();
    assert!(asked.contains("--id Git.Git") && asked.contains("--scope user"), "{asked}");
    let slow = winget(&m, LONG);
    let said = std::thread::scope(|s| {
        let coming = s.spawn(|| m.engine.install_git_with(&slow));
        while !coming.is_finished() {
            sleep(Duration::from_millis(200));
            m.engine.stop_installing_git();
        }
        coming.join().unwrap()
    });
    assert_eq!(said, Err(Reason::StoppedByPerson.into()));
}
