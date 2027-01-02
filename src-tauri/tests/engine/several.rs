//! Two accounts of the same AI: each one is somebody else, with its own plan and its own memory.
use super::*;

/// With its session, as if the person had signed in to it in the window of its program.
fn second(m: &Bench) -> Ai {
    let ai = m.engine.add_account(AiKind::Claude).unwrap();
    fs::write(folder(m, ai).join("signed-in-account"), "").unwrap();
    m.engine.refresh_account(ai).unwrap();
    ai
}

fn folder(m: &Bench, ai: Ai) -> PathBuf {
    m.dir.join("home/accounts").join(ai.to_string())
}

/// Each account, by what the person calls it, with whose it is and what is used of its plan.
fn accounts(m: &Bench) -> Vec<(String, String, String, Vec<i64>)> {
    let all = m.engine.load_state().unwrap().accounts.into_iter();
    all.map(|a| {
        let used = a.limits.iter().map(|l| l.used.round() as i64).collect();
        let account = a.account.filter(|x| x.signed_in);
        (a.ai.to_string(), a.name, account.map(|x| x.email).unwrap_or_default(), used)
    })
    .collect()
}

fn ask(m: &Bench, t: &Task, ai: Ai, text: &str) -> Task {
    m.engine.send(&t.id, Prompt { ai: Some(ai), text: text.into(), ..Default::default() }).unwrap();
    m.wait_for(&t.id, Status::Idle)
}

/// What its AI was given to read in the last turn.
fn read_by(m: &Bench, t: &Task) -> String {
    let turn = m.engine.db().last_turn(&t.id).unwrap().unwrap();
    fs::read_to_string(m.dir.join("home/runs").join(turn.id).join("instruction.txt")).unwrap()
}

#[test]
fn each_account_has_its_own_name_its_own_session_and_its_own_plan() {
    let m = bench();
    m.engine.refresh_account(Ai::CLAUDE).unwrap();
    let alone = ("claude".into(), String::new(), "someone@example.com".into(), vec![20, 5]);
    let codex = ("codex".into(), String::new(), String::new(), vec![]);
    assert_eq!(accounts(&m), [alone, codex.clone()], "the only one needs no name");
    let ai = m.engine.add_account(AiKind::Claude).unwrap();
    assert_eq!(ai.to_string(), "claude-2");
    m.engine.refresh_account(ai).unwrap();
    let first = ("claude".into(), "Example".into(), "someone@example.com".into(), vec![20, 5]);
    let of = |email: &str, used| ("claude-2".into(), "work".into(), email.into(), used);
    // Nobody has signed in to it: it has only its number, and the first one goes on as it was.
    let out = accounts(&m);
    let second = (out[1].1.as_str(), out[1].2.as_str());
    assert_eq!((&out[0], second, &out[2]), (&first, ("2", ""), &codex));
    fs::write(folder(&m, ai).join("signed-in-account"), "").unwrap();
    m.engine.refresh_account(ai).unwrap();
    assert_eq!(accounts(&m), [first, of("work@example.com", vec![8, 5]), codex]);
    m.engine.rename_account(ai, "Office").unwrap();
    m.engine.rename_account(Ai::CLAUDE, "  ").unwrap();
    let names: Vec<_> = accounts(&m).into_iter().map(|a| a.1).collect();
    assert_eq!(names, ["Example", "Office", ""]);
    // The name of the person stays, whatever its account says later.
    m.engine.refresh_account(ai).unwrap();
    assert_eq!(accounts(&m)[1].1, "Office");
}

#[test]
fn a_name_is_of_whoever_had_it_and_not_of_who_signs_in_later() {
    let m = bench();
    m.engine.refresh_account(Ai::CLAUDE).unwrap();
    let ai = second(&m);
    let name = || accounts(&m)[1].1.clone();
    m.engine.rename_account(ai, "Office").unwrap();
    m.engine.refresh_account(ai).unwrap();
    assert_eq!(name(), "Office");
    // They sign in to that same one as somebody else: "Office" would be a lie.
    let signs_in = |who: &str| {
        fs::write(folder(&m, ai).join("signed-in-account"), who).unwrap();
        m.engine.refresh_account(ai).unwrap();
    };
    signs_in("ana@home.test");
    assert_eq!(name(), "Home");
    // The other one is called like that already, and keeps it.
    signs_in("ana@example.com");
    assert_eq!((name(), accounts(&m)[0].1.as_str()), ("ana".into(), "Example"));
}

#[test]
fn a_chat_goes_from_one_account_to_the_other_and_each_one_keeps_its_own_part() {
    let m = bench();
    let ai = second(&m);
    let t = m.create("first thing");
    let session = m.wait_for(&t.id, Status::Idle).session;
    let t = ask(&m, &t, ai, "second thing");
    assert_eq!(t.ai, ai);
    let told = read_by(&m, &t);
    // It is the same one to the person, and itself to who reads this.
    assert!(told.starts_with("[You have been answering in this conversation from another session"));
    assert!(told.contains("What is under Claude is yours") && told.contains("first thing"));
    assert!(!told.contains("call it"), "nobody else has said anything: {told}");
    let kept = |ai: Ai| folder(&m, ai).join("sessions").join(&t.session).exists();
    assert!(kept(ai), "its conversation is in the folder of its account");
    assert!(!m.dir.join("home/sessions").join(&t.session).exists());
    // Who comes back goes on with its own, and reads only what it missed.
    let t = ask(&m, &t, Ai::CLAUDE, "remember");
    let told = read_by(&m, &t);
    assert!(told.starts_with("[Since your last answer here you have gone on"), "{told}");
    let first = told.split("# The person\n\n").nth(1).unwrap();
    assert!(first.starts_with("second thing"), "{told}");
    assert_ne!(t.session, session, "from the last thing that it keeps, in a session of its own");
    let who = m.engine.conversation(&t.id).unwrap();
    let who = who.iter().filter(|x| x.kind == MessageKind::Switched).map(|x| x.by.unwrap());
    assert_eq!(who.collect::<Vec<_>>(), [ai, Ai::CLAUDE]);
}

#[test]
fn with_another_ai_in_between_each_part_is_of_who_said_it() {
    let m = bench();
    let ai = second(&m);
    let t = m.create("first thing");
    m.wait_for(&t.id, Status::Idle);
    let t = ask(&m, &t, Ai::CODEX, "second thing");
    let t = ask(&m, &t, ai, "third thing");
    let told = read_by(&m, &t);
    assert!(told.starts_with("[Until now Codex has answered in this conversation"), "{told}");
    assert!(told.contains("it is you, Claude") && told.contains("call it Codex"), "{told}");
    assert!(told.contains("What is under Claude is yours"), "{told}");
}

#[test]
fn what_runs_out_in_one_account_is_still_there_in_the_other() {
    let m = bench();
    let ai = second(&m);
    let t = m.create("limit");
    m.wait_for(&t.id, Status::Limit);
    let used: Vec<_> = accounts(&m).into_iter().map(|a| a.3).collect();
    assert_eq!((&used[0][..], &used[1][..]), (&[100][..], &[8, 5][..]));
    let p = Prompt { ai: Some(ai), ..Default::default() };
    m.engine.resume(&t.id, p, "Go on from where you left off.").unwrap();
    assert_eq!(m.wait_for(&t.id, Status::Idle).ai, ai);
    // Its session ends, and only its own.
    let lost = m.engine.create(
        &m.project,
        Prompt { ai: Some(ai), text: "expired one".into(), ..Default::default() },
    );
    m.wait_for(&lost.unwrap().id, Status::Stopped);
    let whose: Vec<_> = accounts(&m).into_iter().map(|a| a.2).collect();
    assert_eq!(whose[1], "");
    m.engine.refresh_account(Ai::CLAUDE).unwrap();
    assert_eq!(accounts(&m)[0].2, "someone@example.com");
}

#[test]
fn its_session_is_closed_also_when_it_had_ended_or_its_folder_could_not_go() {
    let m = bench();
    let closed = |ai: Ai| folder(&m, ai).with_extension("closed").exists();
    let ai = second(&m);
    let expired = Prompt { ai: Some(ai), text: "expired one".into(), ..Default::default() };
    let t = m.engine.create(&m.project, expired).unwrap();
    m.wait_for(&t.id, Status::Stopped);
    assert_eq!(accounts(&m)[1].2, "", "its turn said that there is no session");
    m.engine.remove_account(ai).unwrap();
    assert!(closed(ai), "what its program keeps of it may be somewhere else");
    // What is thrown away has nowhere to go: the session is closed already, and it can be repeated.
    let ai = second(&m);
    let gone = m.dir.join("home/gone");
    let _ = fs::remove_dir_all(&gone);
    fs::write(&gone, "").unwrap();
    assert_eq!(m.engine.remove_account(ai).unwrap_err().reason, Reason::AccountNotRemoved);
    assert!(closed(ai) && folder(&m, ai).exists());
    fs::remove_file(&gone).unwrap();
    m.engine.remove_account(ai).unwrap();
    assert!(!folder(&m, ai).exists());
    // One that nobody signed in to goes too.
    let ai = m.engine.add_account(AiKind::Claude).unwrap();
    m.engine.remove_account(ai).unwrap();
    assert_eq!(accounts(&m).len(), 2);
}

#[test]
fn an_account_goes_with_its_session_and_its_conversations_go_on_with_another() {
    let m = bench();
    let ai = second(&m);
    let of = |text: &str| Prompt { ai: Some(ai), text: text.into(), ..Default::default() };
    let t = m.engine.create(&m.project, of("first thing")).unwrap();
    m.wait_for(&t.id, Status::Idle);
    let busy = m.engine.create(&m.project, of("waits All set")).unwrap();
    m.wait_for(&busy.id, Status::Running);
    assert_eq!(m.engine.remove_account(ai), Err(Reason::AccountInUse.into()));
    fs::write(m.dir.join("shop/go"), "").unwrap();
    m.wait_for(&busy.id, Status::Idle);
    {
        let db = m.engine.db();
        db.set_data(Key::Settings, &Settings { ai, ..db.settings() }).unwrap();
    }
    // One that cannot close its session stays whole.
    fs::write(folder(&m, ai).join("stuck"), "").unwrap();
    let problem = m.engine.remove_account(ai).unwrap_err();
    assert_eq!(
        (problem.reason, problem.detail.as_str()),
        (Reason::AccountNotRemoved, "Could not sign out")
    );
    assert_eq!(accounts(&m).len(), 3);
    fs::remove_file(folder(&m, ai).join("stuck")).unwrap();
    m.engine.remove_account(ai).unwrap();
    assert!(!folder(&m, ai).exists());
    let left: Vec<_> = accounts(&m).into_iter().map(|a| (a.0, a.1)).collect();
    assert_eq!(left, [("claude".into(), String::new()), ("codex".into(), String::new())]);
    assert_eq!(m.engine.db().settings().ai, Ai::CLAUDE, "the new ones are for the first one");
    // Nothing goes by mistake to somebody else, and who comes reads it all.
    assert_eq!(m.engine.refresh_account(ai), Err(Reason::AccountGone.into()));
    let t = ask(&m, &t, Ai::CLAUDE, "second thing");
    assert!(read_by(&m, &t).contains("first thing"));
    // Back to when it was of that account, what it kept is not there any more.
    let turn = m.engine.db().turns(&t.id).unwrap()[1].id.clone();
    m.engine.rewind(&t.id, &turn).unwrap();
    let t = ask(&m, &t, Ai::CLAUDE, "another thing");
    assert!(read_by(&m, &t).contains("first thing"));
    // Its number is never of another one: those conversations still name it.
    let third = m.engine.add_account(AiKind::Claude).unwrap();
    assert_eq!(third.to_string(), "claude-3");
    assert_eq!(m.engine.remove_account(Ai::CLAUDE), Err(Reason::AccountInUse.into()));
}

#[test]
fn codex_has_as_many_accounts_as_the_person_and_each_one_works_as_itself() {
    let m = bench();
    let claude = second(&m);
    let ai = m.engine.add_account(AiKind::Codex).unwrap();
    assert_eq!(ai.to_string(), "codex-2", "each AI counts its own");
    m.engine.refresh_account(ai).unwrap();
    assert_eq!(accounts(&m)[3].2, "", "nobody has signed in to it");
    fs::write(folder(&m, ai).join("signed-in-account"), "").unwrap();
    for ai in [Ai::CODEX, ai] {
        m.engine.refresh_account(ai).unwrap();
    }
    let all: Vec<_> = accounts(&m).into_iter().map(|a| (a.0, a.1, a.2, a.3)).collect();
    let of = |ai: &str, name: &str, email: &str, used| {
        (ai.to_owned(), name.to_owned(), email.to_owned(), vec![used])
    };
    assert_eq!(all[2], of("codex", "Example", "other@example.com", 82));
    assert_eq!(all[3], of("codex-2", "work", "work@example.com", 8));
    // A chat goes from the first one to the other, and each conversation stays with its account.
    let codex = Prompt { ai: Some(Ai::CODEX), text: "first thing".into(), ..Default::default() };
    let t = m.engine.create("", codex).unwrap();
    m.wait_for(&t.id, Status::Idle);
    let t = ask(&m, &t, ai, "second thing");
    assert!(read_by(&m, &t).contains("What is under Codex is yours"), "{}", read_by(&m, &t));
    assert!(folder(&m, ai).join("sessions").join(&t.session).exists());
    // What its turn needs from then on is asked to that same account.
    let t = ask(&m, &t, claude, "third thing");
    assert_eq!(t.ai, claude);
    m.engine.remove_account(ai).unwrap();
    assert!(folder(&m, ai).with_extension("closed").exists() && !folder(&m, ai).exists());
    assert_eq!(accounts(&m).len(), 3);
    assert_eq!(accounts(&m)[2].1, "", "alone again, it needs no name");
}

/// Out of Windows nobody knows when that window closes, nor can close it.
#[cfg(windows)]
#[test]
fn an_account_taken_out_while_its_window_is_open_leaves_no_session_behind() {
    let m = bench();
    for kind in [AiKind::Claude, AiKind::Codex] {
        let ai = m.engine.add_account(kind).unwrap();
        std::thread::scope(|s| {
            let window = s.spawn(|| m.engine.sign_in(ai).unwrap());
            while !folder(&m, ai).join("signing-in").exists() {
                sleep(Duration::from_millis(20));
            }
            m.engine.remove_account(ai).unwrap();
            assert!(!window.join().unwrap(), "nobody has to ask whose it is now");
        });
        // By now, whoever had gone on would have signed in.
        sleep(Duration::from_secs(3));
        assert!(!folder(&m, ai).exists(), "{kind:?}");
    }
}
