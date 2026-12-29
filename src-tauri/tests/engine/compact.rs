//! Summing up a conversation, and how full it is.

use super::{
    rewind::{after, back_to, recover, remembers, send},
    *,
};

fn put(t: &Task, file: &str) {
    fs::write(Path::new(&t.folder).join(file), "").unwrap();
}

fn task(m: &Bench, t: &Task) -> Task {
    m.engine.db().task(&t.id).unwrap()
}

/// Until its AI has summed it up, or could not.
fn summed(m: &Bench, t: &Task) -> Task {
    let t0 = Instant::now();
    while task(m, t).is_compacting {
        assert!(t0.elapsed() < Duration::from_secs(20), "it never ended");
        m.engine.tick();
        sleep(Duration::from_millis(50));
    }
    task(m, t)
}

/// The lines that say it, wherever they are.
fn lines(m: &Bench, t: &Task) -> Vec<Message> {
    let mut all = m.engine.conversation(&t.id).unwrap();
    all.retain(|x| x.kind == MessageKind::Compacted);
    all
}

/// What there is, and what was said last.
fn kinds(m: &Bench, t: &Task) -> Vec<MessageKind> {
    m.engine.conversation(&t.id).unwrap().iter().map(|x| x.kind).collect()
}

fn context(m: &Bench, t: &Task, whole: bool) -> Context {
    m.engine.context(&t.id, whole).unwrap().unwrap()
}

#[test]
fn it_is_summed_up_with_the_task_as_it_was() {
    let m = bench();
    let before = after(&m, &["write a.txt one"]);
    m.engine.see(&before.id).unwrap();
    put(&before, "hold");
    let told = m.events.lock().unwrap().len();
    m.engine.compact(&before.id, true).unwrap();
    // Asked for twice, it is the same one.
    m.engine.compact(&before.id, true).unwrap();
    m.engine.tick();
    let now = task(&m, &before);
    assert!(now.is_compacting && now.is_seen);
    assert_eq!(
        (now.status, now.since, asked(&now)),
        (Status::Review, before.since, asked(&before))
    );
    assert_eq!(m.engine.active(), 1, "quitting asks first");
    let [line] = &lines(&m, &before)[..] else { panic!("one line") };
    assert!(line.live && line.between_turns && line.asked_at > 0);

    put(&before, "go");
    let now = summed(&m, &before);
    assert_eq!((now.status, now.since, now.is_seen), (Status::Review, before.since, true));
    assert_eq!(m.engine.active(), 0);
    let [line] = &lines(&m, &before)[..] else { panic!("one line") };
    assert!(!line.live && !line.error && !line.unfinished && line.text.is_empty());
    assert_eq!(line.asked_at, 1_798_509_609_561, "when it did it");
    assert_eq!(kinds(&m, &before), [MessageKind::User, MessageKind::Text, MessageKind::Compacted]);
    let events = m.events.lock().unwrap();
    assert!(!events[told..].iter().any(|e| matches!(e, Event::Notice(_))), "it is no news");
    drop(events);
    assert_eq!(remembers(&m, &before), "write a.txt one", "it is the same conversation");
}

#[test]
fn what_is_sent_meanwhile_goes_once_it_is_summed_up() {
    let m = bench();
    let t = after(&m, &["write a.txt one"]);
    put(&t, "hold");
    m.engine.compact(&t.id, true).unwrap();
    send(&m, &t, "write b.txt two");
    for _ in 0..5 {
        m.engine.tick();
        sleep(Duration::from_millis(50));
    }
    assert_eq!(task(&m, &t).status, Status::Queued, "two of them would write the same session");
    put(&t, "go");
    m.wait_for(&t.id, Status::Review);
    let expected = [
        MessageKind::User,
        MessageKind::Text,
        MessageKind::Compacted,
        MessageKind::User,
        MessageKind::Text,
    ];
    assert_eq!(kinds(&m, &t), expected);
}

#[test]
fn asked_for_at_work_it_comes_when_its_agent_ends() {
    let m = bench();
    let t = m.create("waits");
    m.wait_for(&t.id, Status::Running);
    m.engine.compact(&t.id, true).unwrap();
    assert!(task(&m, &t).compacts_next && lines(&m, &t).is_empty());
    // The person thinks twice, and then again.
    m.engine.compact(&t.id, false).unwrap();
    assert!(!task(&m, &t).compacts_next);
    m.engine.compact(&t.id, true).unwrap();
    put(&t, "go");
    m.wait_for(&t.id, Status::Review);
    let now = summed(&m, &t);
    assert!(!now.compacts_next && now.status == Status::Review);
    assert_eq!(lines(&m, &t).len(), 1);
    send(&m, &t, "write a.txt one");
    m.wait_for(&t.id, Status::Review);
    assert_eq!(lines(&m, &t).len(), 1, "only that once");
}

#[test]
fn one_that_stopped_halfway_still_waits_for_its_end() {
    let m = bench();
    let t = m.create("slow");
    m.wait_for(&t.id, Status::Running);
    m.engine.compact(&t.id, true).unwrap();
    m.engine.stop(&t.id).unwrap();
    m.engine.tick();
    let now = task(&m, &t);
    assert!(now.compacts_next && !now.is_compacting && lines(&m, &t).is_empty());
}

#[test]
fn one_that_cannot_be_summed_up_says_why() {
    let m = bench();
    let t = after(&m, &["write a.txt one"]);
    put(&t, "too-short");
    m.engine.compact(&t.id, true).unwrap();
    assert_eq!(summed(&m, &t).status, Status::Review);
    let [line] = &lines(&m, &t)[..] else { panic!("one line") };
    assert!(line.error && !line.live);
    assert_eq!(line.text, "Not enough messages to compact.");
    // Nor can it be opened: whoever asked for it is told, and nothing is left of it.
    let mut settings = m.engine.db().settings();
    settings.claude = "nowhere".into();
    m.engine.db().set_data(Key::Settings, &settings).unwrap();
    let runs = || fs::read_dir(m.dir.join("home/runs")).unwrap().count();
    let before = runs();
    m.engine.compact(&t.id, true).unwrap_err();
    assert!(!task(&m, &t).is_compacting);
    assert_eq!((lines(&m, &t).len(), runs()), (1, before));
}

#[test]
fn it_outlives_the_window_and_only_stopping_it_leaves_it_undone() {
    let m = bench();
    let t = after(&m, &["write a.txt one"]);
    put(&t, "hold");
    m.engine.compact(&t.id, true).unwrap();
    let again = open_engine(&m.dir, &m.events);
    again.tick();
    assert!(again.db().task(&t.id).unwrap().is_compacting);
    again.stop(&t.id).unwrap();
    let now = task(&m, &t);
    assert_eq!((now.status, now.is_compacting), (Status::Review, false));
    let [line] = &lines(&m, &t)[..] else { panic!("one line") };
    assert!(line.unfinished && !line.live && !line.error);

    m.engine.compact(&t.id, true).unwrap();
    m.engine.stop_all();
    assert!(!task(&m, &t).is_compacting && m.engine.active() == 0);
    assert_eq!(remembers(&open(&m), &t), "write a.txt one");
}

/// The same Lacrax, opened again.
fn open(m: &Bench) -> Bench {
    let engine = open_engine(&m.dir, &m.events);
    let dir = TempFolder(m.dir.join("nothing-of-its-own"));
    Bench { engine, project: m.project.clone(), events: m.events.clone(), dir }
}

#[test]
fn closing_or_deleting_it_does_not_leave_its_ai_at_work() {
    let m = bench();
    let t = after(&m, &["write a.txt one"]);
    put(&t, "hold");
    m.engine.compact(&t.id, true).unwrap();
    m.engine.close(&t.id, true).unwrap();
    assert!(!task(&m, &t).is_compacting && m.engine.active() == 0);
    m.engine.compact(&t.id, true).unwrap_err();

    let chat = Prompt { text: "hello".into(), ..Default::default() };
    let chat = m.engine.create("", chat).unwrap();
    m.wait_for(&chat.id, Status::Idle);
    put(&chat, "hold");
    m.engine.compact(&chat.id, true).unwrap();
    m.engine.delete(&chat.id).unwrap();
    assert_eq!(m.engine.active(), 0);
}

#[test]
fn going_back_past_it_puts_it_aside_and_going_back_after_it_does_not() {
    let m = bench();
    let t = after(&m, &["write a.txt one", "write a.txt two"]);
    m.engine.compact(&t.id, true).unwrap();
    summed(&m, &t);
    send(&m, &t, "write a.txt three");
    m.wait_for(&t.id, Status::Review);
    // To before the third: it goes on from what was summed up, and not from all of it.
    back_to(&m, &t, 2);
    assert_eq!(lines(&m, &t).len(), 1);
    assert_eq!(context(&m, &t, true).used, 29000);
    assert_eq!(remembers(&m, &t), "write a.txt one | write a.txt two");
    // To before the second: with it goes the line that came after it.
    back_to(&m, &t, 1);
    assert!(lines(&m, &t).is_empty());
    recover(&m, &t).unwrap();
    assert_eq!(lines(&m, &t).len(), 1);
}

#[test]
fn what_its_ai_does_not_remember_is_told_before_summing_up() {
    let m = bench();
    let t = after(&m, &["write a.txt one"]);
    send(&m, &t, "vanishes now");
    m.wait_for(&t.id, Status::Running);
    let t0 = Instant::now();
    while !told(&m, &t.id).iter().any(|(_, text)| text == "Lost") {
        assert!(t0.elapsed() < Duration::from_secs(20));
        sleep(Duration::from_millis(50));
    }
    m.engine.stop(&t.id).unwrap();
    send(&m, &t, "write a.txt two");
    m.wait_for(&t.id, Status::Review);
    back_to(&m, &t, 2);
    // Summed up now, nobody would ever tell it what it was asked for and lost.
    m.engine.compact(&t.id, true).unwrap();
    let now = task(&m, &t);
    assert!(now.compacts_next && !now.is_compacting);
    send(&m, &t, "write a.txt two");
    m.wait_for(&t.id, Status::Review);
    let turn = m.engine.db().last_turn(&t.id).unwrap().unwrap().id;
    let got = m.dir.join("home/runs").join(turn).join("instruction.txt");
    assert!(fs::read_to_string(got).unwrap().contains("vanishes now"));
    assert_eq!(summed(&m, &t).status, Status::Review);
    assert_eq!(lines(&m, &t).len(), 1);
}

#[test]
fn how_full_it_is_and_near_where_it_is_summed_up() {
    let m = bench();
    let t = after(&m, &["write a.txt one"]);
    // What it said as it worked. Its limit nobody chose, and only its AI knows it.
    let now = context(&m, &t, false);
    assert_eq!((now.used, now.limit, now.most), (58000, 400_000, 1_000_000));
    assert!(context(&m, &t, false).parts.is_empty(), "that one was already known");
    let whole = context(&m, &t, true);
    let parts: Vec<_> = whole.parts.iter().map(|p| (p.kind, p.tokens)).collect();
    let expected =
        [(ContextKind::Talk, 38000), (ContextKind::Tools, 12000), (ContextKind::Rules, 8000)];
    assert_eq!((parts, whole.used), (expected.to_vec(), 58000));

    // For all of them, and only for this one: that wins. It is told to its AI each time.
    let mut settings = m.engine.db().settings();
    settings.compact_at = 600_000;
    m.engine.db().set_data(Key::Settings, &settings).unwrap();
    assert_eq!(context(&m, &t, false).limit, 600_000);
    m.engine.set_compact_at(&t.id, 200_000).unwrap();
    assert_eq!(context(&m, &t, false).limit, 200_000);
    send(&m, &t, "room");
    let said = asked(&m.wait_for(&t.id, Status::Review))["summary"].clone();
    assert_eq!(said, "200000");
    m.engine.set_compact_at(&t.id, 0).unwrap();
    send(&m, &t, "room");
    assert_eq!(asked(&m.wait_for(&t.id, Status::Review))["summary"], "600000");
    // Never more than what its model takes.
    m.engine.set_compact_at(&t.id, 2_000_000).unwrap();
    assert_eq!(context(&m, &t, false).limit, 1_000_000);

    // Summed up, only its AI knows how much is left.
    m.engine.compact(&t.id, true).unwrap();
    summed(&m, &t);
    assert_eq!(context(&m, &t, false).used, 29000);
}

#[test]
fn it_also_sums_up_by_itself_between_two_steps() {
    let m = bench();
    let t = m.create("fills");
    m.wait_for(&t.id, Status::Review);
    let told = m.engine.conversation(&t.id).unwrap();
    let kinds: Vec<_> = told.iter().map(|x| x.kind).collect();
    let expected =
        [MessageKind::User, MessageKind::Text, MessageKind::Compacted, MessageKind::Text];
    assert_eq!(kinds, expected);
    assert!(!told[2].between_turns && !told[2].live && told[2].asked_at > 0);
}
