//! Going back to before a message, and taking up again what was put aside.

use super::*;

pub(super) fn send(m: &Bench, t: &Task, text: &str) {
    m.engine.send(&t.id, Prompt { text: text.into(), ..Default::default() }).unwrap();
}

/// A task that was asked for all of this, one thing after the other.
pub(super) fn after(m: &Bench, all: &[&str]) -> Task {
    let t = m.create(all[0]);
    for text in &all[1..] {
        m.wait_for(&t.id, Status::Review);
        send(m, &t, text);
    }
    m.wait_for(&t.id, Status::Review)
}

fn turn(m: &Bench, t: &Task, n: usize) -> String {
    m.engine.db().turns(&t.id).unwrap()[n].id.clone()
}

pub(super) fn back_to(m: &Bench, t: &Task, n: usize) -> String {
    m.engine.rewind(&t.id, &turn(m, t, n)).unwrap().text
}

/// What the person asked for, as the conversation has it. What was put aside, in brackets.
fn asked_for(all: &[Message]) -> String {
    let one = |x: &Message| match (&x.kind, &x.aside) {
        (MessageKind::User, _) => Some(x.text.clone()),
        (_, Some(aside)) => Some(format!("[{}]", asked_for(&aside.messages))),
        _ => None,
    };
    all.iter().filter_map(one).collect::<Vec<_>>().join(", ")
}

fn conversation(m: &Bench, t: &Task) -> String {
    asked_for(&m.engine.conversation(&t.id).unwrap())
}

pub(super) fn recover(m: &Bench, t: &Task) -> Res<()> {
    let all = m.engine.conversation(&t.id).unwrap();
    let aside = all.into_iter().rev().find_map(|x| x.aside).unwrap();
    m.engine.recover(&t.id, &aside.id)
}

fn read(t: &Task, file: &str) -> String {
    fs::read_to_string(Path::new(&t.folder).join(file)).unwrap_or_else(|_| "nothing".into())
}

/// What its agent knows of the conversation, asked for in it.
pub(super) fn remembers(m: &Bench, t: &Task) -> String {
    send(m, t, "remember");
    let t = m.wait_for(&t.id, Status::Review);
    asked(&t)["summary"].as_str().unwrap().into()
}

#[test]
fn everything_is_again_as_it_was_before_a_message() {
    let m = bench();
    let t = after(&m, &["write a.txt one", "write a.txt two", "write b.txt two"]);
    let last = turn(&m, &t, 1);
    let check = m.engine.check_rewind(&t.id, &last).unwrap();
    assert_eq!((check.gone, check.back), (vec!["b.txt".into()], vec!["a.txt".into()]));
    assert!(check.own.is_empty(), "nobody else touched them");

    assert_eq!(back_to(&m, &t, 1), "write a.txt two");
    assert_eq!((read(&t, "a.txt"), read(&t, "b.txt")), ("one".into(), "nothing".into()));
    assert_eq!(conversation(&m, &t), "write a.txt one, [write a.txt two, write b.txt two]");
    let now = m.engine.db().task(&t.id).unwrap();
    assert_eq!((now.status, now.files, now.is_seen), (Status::Review, 1, true));
    assert_eq!(asked(&now)["summary"], "Written");
    assert_eq!(remembers(&m, &t), "write a.txt one", "its agent forgot the rest");
}

#[test]
fn what_was_put_aside_comes_back_and_what_was_in_its_place_goes_aside() {
    let m = bench();
    let t = after(&m, &["write a.txt one", "write a.txt two"]);
    back_to(&m, &t, 1);
    send(&m, &t, "write a.txt other");
    m.wait_for(&t.id, Status::Review);
    assert_eq!(conversation(&m, &t), "write a.txt one, [write a.txt two], write a.txt other");

    recover(&m, &t).unwrap();
    assert_eq!(read(&t, "a.txt"), "two");
    assert_eq!(conversation(&m, &t), "write a.txt one, [write a.txt other], write a.txt two");
    assert_eq!(remembers(&m, &t), "write a.txt one | write a.txt two");
    back_to(&m, &t, 2);
    recover(&m, &t).unwrap();
    // The last one of all is the first that is put aside: the other is still there.
    assert_eq!(
        conversation(&m, &t),
        "write a.txt one, [write a.txt other], write a.txt two, remember"
    );
}

#[test]
fn before_the_first_message_there_is_only_a_task_that_waits_for_one() {
    let m = bench();
    let t = after(&m, &["write a.txt one", "write README.md two"]);
    back_to(&m, &t, 0);
    let now = m.engine.db().task(&t.id).unwrap();
    assert_eq!((now.status, now.files, read(&t, "a.txt")), (Status::Idle, 0, "nothing".into()));
    assert_eq!(conversation(&m, &t), "[write a.txt one, write README.md two]");
    assert_eq!(remembers(&m, &t), "", "it is another conversation");
    recover(&m, &t).unwrap();
    assert_eq!((read(&t, "a.txt"), read(&t, "README.md")), ("one".into(), "two".into()));
    assert_eq!(remembers(&m, &t), "write a.txt one | write README.md two");
}

#[test]
fn an_agent_at_work_stops_and_the_file_that_it_left_goes_away() {
    let m = bench();
    let t = after(&m, &["write a.txt one"]);
    send(&m, &t, "draft npm test");
    m.wait_for(&t.id, Status::Permission);
    assert_eq!(read(&t, "new.txt"), "one\ntwo\n");
    let working = m.engine.db().last_turn(&t.id).unwrap().unwrap();
    back_to(&m, &t, 1);
    assert!(!lacrax_lib::ai::is_alive(working.pid, working.started_at));
    let now = m.engine.db().task(&t.id).unwrap();
    assert_eq!((now.status, read(&t, "new.txt")), (Status::Review, "nothing".into()));
}

#[test]
fn what_the_person_changed_in_the_copy_is_told_and_comes_back() {
    let m = bench();
    let t = after(&m, &["write a.txt one", "write b.txt two"]);
    sleep(Duration::from_millis(50));
    fs::write(Path::new(&t.folder).join("b.txt"), "of the person").unwrap();
    let check = m.engine.check_rewind(&t.id, &turn(&m, &t, 1)).unwrap();
    assert_eq!(check.own, ["b.txt"]);
    back_to(&m, &t, 1);
    // And what they do afterwards, before taking it up again.
    fs::write(Path::new(&t.folder).join("c.txt"), "later").unwrap();
    recover(&m, &t).unwrap();
    assert_eq!((read(&t, "b.txt"), read(&t, "c.txt")), ("of the person".into(), "nothing".into()));
    recover(&m, &t).unwrap();
    assert_eq!((read(&t, "b.txt"), read(&t, "c.txt")), ("nothing".into(), "later".into()));
    let check = m.engine.check_rewind(&t.id, &turn(&m, &t, 0)).unwrap();
    assert!(check.own.is_empty(), "Lacrax wrote them: {check:?}");
}

#[test]
fn a_stopped_agent_goes_on_from_the_last_thing_it_kept() {
    let m = bench();
    let stopped_after = |text: &str| {
        let t = after(&m, &["write a.txt one"]);
        send(&m, &t, text);
        let t0 = Instant::now();
        while !told(&m, &t.id).iter().any(|(_, text)| text == "Lost") {
            assert!(t0.elapsed() < Duration::from_secs(20));
            m.engine.tick();
            sleep(Duration::from_millis(50));
        }
        m.engine.stop(&t.id).unwrap();
        send(&m, &t, "write a.txt two");
        m.wait_for(&t.id, Status::Review);
        back_to(&m, &t, 2);
        let now = m.engine.db().task(&t.id).unwrap();
        assert_eq!(
            (now.status, asked(&now)["reason"].clone()),
            (Status::Stopped, json!("stopped_by_person"))
        );
        t
    };
    let t = stopped_after("loses its end");
    assert_eq!(remembers(&m, &t), "write a.txt one | loses its end");
    // It kept nothing of it: it is told again, and the person reads it only once.
    let t = stopped_after("vanishes");
    send(&m, &t, "write b.txt two");
    m.wait_for(&t.id, Status::Review);
    let turn = m.engine.db().last_turn(&t.id).unwrap().unwrap();
    let got = fs::read_to_string(m.dir.join("home/runs").join(&turn.id).join("instruction.txt"));
    let got = got.unwrap();
    assert!(got.contains("vanishes") && got.ends_with("write b.txt two"), "{got}");
    assert!(!got.contains("write a.txt one"), "that one it remembers");
    assert_eq!(turn.instruction, "write b.txt two");
}

#[test]
fn a_closed_task_opens_again_and_its_branch_does_not_move() {
    let m = bench();
    let t = after(&m, &["write a.txt one", "write a.txt two"]);
    m.engine.close(&t.id, true).unwrap();
    m.engine.release_copies();
    assert!(!Path::new(&t.folder).exists());
    let repo = m.dir.join("shop");
    let tip = git_says(&repo, &["rev-parse", &t.branch]);
    let check = m.engine.check_rewind(&t.id, &turn(&m, &t, 1)).unwrap();
    assert_eq!((check.gone.len(), check.back), (0, vec!["a.txt".into()]));
    back_to(&m, &t, 1);
    let now = m.engine.db().task(&t.id).unwrap();
    assert_eq!((now.status, read(&t, "a.txt")), (Status::Review, "one".into()));
    assert_eq!(git_says(&repo, &["rev-parse", &t.branch]), tip);
    // Closed again, its branch says what it has now.
    m.engine.close(&t.id, true).unwrap();
    assert_eq!(git_says(&repo, &["show", &format!("{}:a.txt", t.branch)]), "one");
}

#[test]
fn it_goes_back_after_a_merge_of_its_work_but_not_past_what_others_did() {
    let m = bench();
    let repo = m.dir.join("shop");
    let main = git_says(&repo, &["symbolic-ref", "--short", "HEAD"]);
    let t = after(&m, &["write a.txt one", "write a.txt two"]);
    m.engine.close(&t.id, true).unwrap();
    git_in(&repo, &["merge", "-q", "--no-ff", "-m", "of the task", &t.branch]);
    back_to(&m, &t, 1);
    assert_eq!(read(&t, "a.txt"), "one");
    send(&m, &t, "write a.txt three");
    m.wait_for(&t.id, Status::Review);

    fill(&repo, &[("others.txt", "others")], &[]);
    send(&m, &t, "git add --all");
    m.wait_for(&t.id, Status::Review);
    send(&m, &t, "git commit -qm mine");
    m.wait_for(&t.id, Status::Review);
    send(&m, &t, &format!("git merge -q {main}"));
    m.wait_for(&t.id, Status::Review);
    send(&m, &t, "write a.txt four");
    m.wait_for(&t.id, Status::Review);
    let turns = m.engine.db().turns(&t.id).unwrap();
    let past = |n: usize| m.engine.rewind(&t.id, &turns[n].id).unwrap_err().reason;
    assert_eq!([past(1), past(4)], [Reason::BranchMovedOn; 2]);
    assert_eq!((read(&t, "a.txt"), read(&t, "others.txt")), ("four".into(), "others".into()));
    back_to(&m, &t, turns.len() - 1);
    assert_eq!((read(&t, "a.txt"), read(&t, "others.txt")), ("three".into(), "others".into()));
}

#[test]
fn closing_lacrax_halfway_leaves_everything_as_it_was() {
    let m = bench();
    let t = after(&m, &["write a.txt one", "write a.txt two"]);
    let history = cut_before(&m, "update of aside on turns");
    let e = m.engine.rewind(&t.id, &turn(&m, &t, 1)).err().unwrap();
    assert_eq!((e.reason, read(&t, "a.txt")), (Reason::HistoryError, "two".into()));
    // Now with nobody there to put them back: the files moved, and the history does not know.
    history
        .execute_batch(
            "create trigger stuck before delete on rewinds begin select raise(abort, 'cut'); end",
        )
        .unwrap();
    m.engine.rewind(&t.id, &turn(&m, &t, 1)).err().unwrap();
    fs::write(Path::new(&t.folder).join("a.txt"), "halfway").unwrap();
    history.execute_batch("drop trigger cut; drop trigger stuck;").unwrap();
    assert_eq!(conversation(&m, &t), "write a.txt one, write a.txt two", "nothing is told yet");
    let again = open_engine(&m.dir, &m.events);
    again.release_copies();
    assert_eq!(read(&t, "a.txt"), "two");
    assert!(again.db().halfway().unwrap().is_empty());
    drop(again);
    // What nobody but the person could have written there is not lost either.
    assert_eq!(conversation(&m, &t), "write a.txt one, write a.txt two, []");
    recover(&m, &t).unwrap();
    assert_eq!(read(&t, "a.txt"), "halfway");
    back_to(&m, &t, 1);
    assert_eq!(read(&t, "a.txt"), "one");
}

#[test]
fn what_is_halfway_is_put_right_before_anything_new() {
    let m = bench();
    let t = after(&m, &["write a.txt one", "write a.txt two"]);
    let history = cut_before(&m, "update of aside on turns");
    history
        .execute_batch(
            "create trigger stuck before delete on rewinds begin select raise(abort, 'cut'); end",
        )
        .unwrap();
    m.engine.rewind(&t.id, &turn(&m, &t, 1)).err().unwrap();
    // It went to the other files, and what put them back could not say so.
    fs::write(Path::new(&t.folder).join("a.txt"), "one").unwrap();
    history.execute_batch("drop trigger cut; drop trigger stuck;").unwrap();
    send(&m, &t, "write b.txt new");
    m.wait_for(&t.id, Status::Review);
    m.engine.release_copies();
    assert_eq!((read(&t, "a.txt"), read(&t, "b.txt")), ("two".into(), "new".into()));
    assert_eq!(conversation(&m, &t), "write a.txt one, write a.txt two, write b.txt new");
}

#[test]
fn a_first_message_stopped_at_once_goes_again_in_another_session() {
    let m = bench();
    let t = m.create("slow one");
    // The window reads it before the watcher does.
    let t0 = Instant::now();
    while !told(&m, &t.id).iter().any(|(_, text)| text == "Half wa") {
        assert!(t0.elapsed() < Duration::from_secs(20));
        sleep(Duration::from_millis(20));
    }
    assert!(!m.engine.db().task(&t.id).unwrap().session_started);
    m.engine.stop(&t.id).unwrap();
    send(&m, &t, "and quickly");
    m.wait_for(&t.id, Status::Running);
    let now = m.engine.db().task(&t.id).unwrap();
    assert_ne!(now.session, t.session);
    m.engine.stop(&t.id).unwrap();
}

#[test]
fn what_nobody_read_is_still_told_so_once_put_aside() {
    let m = bench();
    let t = after(&m, &["write a.txt one"]);
    send(&m, &t, "slow one");
    m.wait_for(&t.id, Status::Running);
    let more = Prompt { text: "And hurry".into(), ..Default::default() };
    m.engine.send_at_work(&t.id, more).unwrap();
    back_to(&m, &t, 1);
    let all = m.engine.conversation(&t.id).unwrap();
    let aside = all.into_iter().find_map(|x| x.aside).unwrap();
    let last = aside.messages.last().unwrap();
    assert_eq!((last.text.as_str(), last.waiting.is_some()), ("And hurry", true));
    assert_eq!(m.engine.loss(&t.id).unwrap().aside, 1);
}

#[test]
fn what_is_thrown_away_or_has_no_copy_has_no_way_back() {
    let m = bench();
    let repo = m.dir.join("shop");
    let points = || git_says(&repo, &["for-each-ref", "refs/lacrax"]).lines().count();
    let t = after(&m, &["write a.txt one", "write a.txt two"]);
    let first = turn(&m, &t, 0);
    back_to(&m, &t, 1);
    assert_eq!(points(), 3, "one for each message, and what was put aside");
    let old = "update turns set point = ''";
    rusqlite::Connection::open(m.dir.join("home/lacrax.db")).unwrap().execute(old, []).unwrap();
    let e = m.engine.check_rewind(&t.id, &first).unwrap_err();
    assert_eq!(e.reason, Reason::PointMissing, "of before Lacrax kept them");
    m.engine.discard(&t.id).unwrap();
    assert_eq!(points(), 0);
    assert_eq!(recover(&m, &t).unwrap_err().reason, Reason::WorkDiscarded);
    let has_way_back =
        |id: &str| m.engine.conversation(id).unwrap().iter().any(|x| x.turn.is_some());
    assert!(!has_way_back(&t.id));
    let chat = Prompt { text: "write a.txt one".into(), ..Default::default() };
    let chat = m.engine.create("", chat).unwrap();
    m.wait_for(&chat.id, Status::Idle);
    assert!(!has_way_back(&chat.id));

    let t = after(&m, &["write a.txt one", "write a.txt two"]);
    back_to(&m, &t, 1);
    m.engine.close(&t.id, false).unwrap();
    m.engine.delete(&t.id).unwrap();
    assert_eq!(points(), 0);
    assert!(fs::read_dir(m.dir.join("home/runs")).unwrap().count() <= 3, "only of the others");
}
