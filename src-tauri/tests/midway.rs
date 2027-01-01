//! What the person writes while an agent works, with real processes and fake AIs.
#![cfg(feature = "test-support")]

#[path = "support/bench.rs"]
mod bench;

use bench::*;
use lacrax_lib::{
    ai::{Ai, MessageKind},
    common::Reason,
    db::{Status, Task},
    engine::{Delivery, Event, ImageAttachment, Prompt, look_at},
};
use std::{
    fs,
    path::Path,
    thread::sleep,
    time::{Duration, Instant},
};

fn says(text: &str) -> Prompt {
    Prompt { text: text.into(), ..Default::default() }
}

/// What was said in it, and whether it still waits to be read.
fn told(m: &Bench, id: &str) -> Vec<(MessageKind, String, bool)> {
    let all = m.engine.conversation(id).unwrap();
    all.into_iter().map(|x| (x.kind, x.text, x.waiting.is_some())).collect()
}

fn told_as(all: &[(MessageKind, &str, bool)]) -> Vec<(MessageKind, String, bool)> {
    all.iter().map(|(kind, text, waits)| (*kind, (*text).to_owned(), *waits)).collect()
}

/// The agent of that task goes on with what it was waiting for.
fn let_go(t: &Task) {
    fs::write(Path::new(&t.folder).join("go"), "").unwrap();
}

#[test]
fn what_the_person_writes_while_it_works_is_read_between_two_steps() {
    use MessageKind::{Action, Said, Text, User};
    let m = bench();
    let t = m.wait_for(&m.create("steps").id, Status::Running);
    let acts = |id: &str| told(&m, id).iter().any(|x| x.0 == Action);
    while !acts(&t.id) {
        sleep(Duration::from_millis(20));
    }
    m.engine.send_at_work(&t.id, says("In blue")).unwrap();
    let start = [(User, "steps", false), (Action, "README.md", false)];
    assert_eq!(told(&m, &t.id), told_as(&[start[0], start[1], (Said, "In blue", true)]));
    let_go(&t);
    let t = m.wait_for(&t.id, Status::Idle);
    // In its place: after the step in which it came, and before what it answered.
    let whole = [start[0], start[1], (Said, "In blue", false), (Text, "Heard: In blue", false)];
    assert_eq!(told(&m, &t.id), told_as(&whole));
    assert_eq!(m.engine.db().turns(&t.id).unwrap().len(), 1, "it was the same turn");
    // The same when the history is read again from the beginning.
    let again = open_engine(&m.dir, &m.events);
    let all = again.conversation(&t.id).unwrap();
    assert_eq!(all.into_iter().map(|x| x.text).collect::<Vec<_>>(), whole.map(|x| x.1));
}

#[test]
fn another_model_is_for_the_message_it_was_chosen_for() {
    let m = bench();
    let t = m.wait_for(&m.create("waits").id, Status::Running);
    let other = |text: &str| Prompt { model: "opus".into(), effort: "high".into(), ..says(text) };
    let options = |t: &Task| [&t.model, &t.effort, &t.permissions].map(Clone::clone);
    let before = options(&t);
    m.engine.send_at_work(&t.id, says("In blue")).unwrap();
    m.engine.send_at_work(&t.id, other("Think it over")).unwrap();
    // The one at work cannot change: the window says that this one is for later.
    let all = m.engine.conversation(&t.id).unwrap();
    let later: Vec<_> = all.iter().filter(|x| x.waiting.is_some()).map(|x| x.goes_next).collect();
    assert_eq!(later, [false, true]);
    assert_eq!(options(&m.engine.db().task(&t.id).unwrap()), before);
    let_go(&t);
    let t = m.wait_for(&t.id, Status::Idle);
    assert_eq!(options(&t), ["opus", "high", "default"]);
    assert_eq!(m.engine.db().turns(&t.id).unwrap().len(), 2);
    // One that makes no sense is refused at once, and not when nobody looks.
    let t = m.wait_for(&m.create("waits").id, Status::Running);
    let wrong = Prompt { permissions: "anything".into(), ..says("In blue") };
    assert_eq!(m.engine.send_at_work(&t.id, wrong).unwrap_err().reason, Reason::PermissionMode);
    let_go(&t);
}

/// Written while it works, to go on in that mode.
fn in_mode(mode: &str) -> Prompt {
    Prompt { permissions: mode.into(), ..says("And the docs") }
}

#[test]
fn the_last_mode_that_was_chosen_is_the_one_that_counts() {
    let m = bench();
    let t = m.wait_for(&m.create("waits").id, Status::Running);
    for mode in ["bypassPermissions", "default"] {
        m.engine.send_at_work(&t.id, in_mode(mode)).unwrap();
    }
    let_go(&t);
    let t = m.wait_for(&t.id, Status::Idle);
    assert_eq!((t.permissions.as_str(), m.engine.db().turns(&t.id).unwrap().len()), ("default", 2));
    // What the person says to a permission came later than what waits.
    for mode in ["bypassPermissions", "plan"] {
        let t = m.wait_for(&m.create("later npm test").id, Status::Running);
        m.engine.send_at_work(&t.id, Prompt { model: "opus".into(), ..in_mode(mode) }).unwrap();
        let_go(&t);
        let asks = m.wait_for(&t.id, Status::Permission);
        m.engine.answer(&t.id, &Bench::id(&asks), true, None, true).unwrap();
        let t = m.wait_for(&t.id, Status::Idle);
        assert_eq!((t.permissions.as_str(), t.model.as_str()), ("auto", "opus"), "{mode}");
    }
}

#[test]
fn one_that_ended_before_anybody_looked_still_remembers_what_it_was_asked() {
    let m = bench();
    // With no round in between: its first word and its last one are read at once.
    let t = m.create("waits");
    m.engine.send_at_work(&t.id, says("In blue")).unwrap();
    let_go(&t);
    let turn = m.engine.db().last_turn(&t.id).unwrap().unwrap();
    let start = Instant::now();
    while lacrax_lib::ai::is_alive(turn.pid, turn.started_at) {
        assert!(start.elapsed() < Duration::from_secs(20), "it never ended");
        sleep(Duration::from_millis(20));
    }
    m.wait_for(&t.id, Status::Idle);
    let all = told(&m, &t.id);
    assert_eq!(all.last().unwrap().1, "Got: In blue", "{all:#?}");
}

#[test]
fn what_it_did_not_get_to_read_goes_next_by_itself() {
    use MessageKind::{Text, User};
    let m = bench();
    let t = m.wait_for(&m.create("waits").id, Status::Running);
    let notes = m.dir.join("notes.txt");
    fs::write(&notes, "as it was").unwrap();
    let mut second = says("and look at this");
    second.attached = look_at(std::slice::from_ref(&notes)).unwrap().attached;
    m.engine.send_at_work(&t.id, says("In blue")).unwrap();
    m.engine.send_at_work(&t.id, second).unwrap();
    // It goes as it was when the person gave it.
    fs::remove_file(&notes).unwrap();
    m.events.lock().unwrap().clear();
    let_go(&t);
    let t = m.wait_for(&t.id, Status::Idle);
    let all = told(&m, &t.id);
    let asked = "In blue\n\nand look at this";
    let start = [(User, "waits", false), (Text, "All set", false), (User, asked, false)];
    assert_eq!(all[..3], told_as(&start));
    let last = &all.last().unwrap().1;
    let is_all = last.starts_with(&format!("Got: {asked}")) && last.contains("notes.txt");
    assert!(is_all, "{all:#?}");
    let kept = m.engine.conversation(&t.id).unwrap().remove(2).attached;
    assert_eq!((kept.len(), kept[0].name.as_str()), (1, "notes.txt"));
    // One notice, when all of it was done.
    let events = m.events.lock().unwrap();
    assert_eq!(events.iter().filter(|e| matches!(e, Event::Notice(_))).count(), 1);
}

#[test]
fn a_comment_waits_until_nothing_moves_any_more() {
    let m = bench();
    let t = m.wait_for(&m.create("waits").id, Status::Running);
    let write = |text: &str| fs::write(Path::new(&t.folder).join("new.txt"), text).unwrap();
    write("one\ntwo\n");
    let comment = || m.engine.comment(&t.id, "new.txt", 2, "two", "Better three").unwrap();
    let chosen = || {
        let all = m.engine.db().comments(&t.id).unwrap();
        Prompt { comments: all.into_iter().map(|c| c.id).collect(), ..Default::default() }
    };
    let delivery = || m.engine.review(&t.id).unwrap().comments[0].delivery;
    comment();
    m.engine.send_at_work(&t.id, chosen()).unwrap();
    assert_eq!(delivery(), Delivery::Waiting);
    // Taken back, it is to be sent again. With nothing else said, it goes just the same.
    let waiting = || m.engine.conversation(&t.id).unwrap().into_iter().find_map(|x| x.waiting);
    assert!(m.engine.take_back(&t.id, &waiting().unwrap()).unwrap().unwrap().text.is_empty());
    assert_eq!((delivery(), waiting()), (Delivery::Unsent, None));
    m.engine.send_at_work(&t.id, chosen()).unwrap();
    // Its agent goes on writing, and only at the end it is told which line it is.
    write("zero\none\ntwo\n");
    let_go(&t);
    let t = m.wait_for(&t.id, Status::Idle);
    let all = m.engine.conversation(&t.id).unwrap();
    assert!(all.last().unwrap().text.contains("- new.txt, line 3: `two`\n  Better three"));
    assert_eq!((delivery(), all[2].comments.len()), (Delivery::Sent, 1));
    assert!(m.engine.db().comments(&t.id).unwrap().is_empty());
}

#[test]
fn what_could_not_go_by_itself_goes_with_the_next_one_and_only_once() {
    let m = bench();
    let t = m.wait_for(&m.create("waits").id, Status::Running);
    m.engine.send_at_work(&t.id, says("In blue")).unwrap();
    let turns = || m.engine.db().turns(&t.id).unwrap();
    let history = cut_before(&m, "update of status on tasks when new.status = 'queued'");
    let_go(&t);
    m.wait_for(&t.id, Status::Idle);
    assert_eq!(turns().len(), 1, "a message that nobody would send");
    history.execute_batch("drop trigger cut").unwrap();
    m.engine.send(&t.id, says("and bigger")).unwrap();
    m.wait_for(&t.id, Status::Idle);
    assert_eq!((turns().len(), turns()[1].instruction.as_str()), (2, "In blue\n\nand bigger"));
}

#[test]
fn what_waits_goes_with_the_answer_if_it_stopped_to_ask() {
    let m = bench();
    let question = "waits QUESTION: {\"question\": \"Which?\", \"options\": [\"A\", \"B\"]}";
    let t = m.wait_for(&m.create(question).id, Status::Running);
    m.engine.send_at_work(&t.id, says("In blue")).unwrap();
    let_go(&t);
    m.wait_for(&t.id, Status::Question);
    assert_eq!(told(&m, &t.id).pop(), told_as(&[(MessageKind::Said, "In blue", true)]).pop());
    m.engine.send(&t.id, says("A")).unwrap();
    m.wait_for(&t.id, Status::Idle);
    let all = told(&m, &t.id);
    assert_eq!(all.last().unwrap().1, "Got: In blue\n\nA");
    assert!(!all.iter().any(|x| x.0 == MessageKind::Said), "it is told once: {all:?}");
}

#[test]
fn the_person_takes_back_what_nobody_read() {
    let m = bench();
    let t = m.wait_for(&m.create("waits").id, Status::Running);
    let image = ImageAttachment { mime: "image/png".into(), data: "aGk=".into() };
    m.engine.send_at_work(&t.id, Prompt { images: vec![image], ..says("In blue") }).unwrap();
    m.engine.send_at_work(&t.id, says("In green")).unwrap();
    let waiting = m.engine.conversation(&t.id).unwrap();
    let id = waiting[waiting.len() - 2].waiting.clone().unwrap();
    let back = m.engine.take_back(&t.id, &id).unwrap().unwrap();
    assert_eq!((back.text.as_str(), back.images[0].data.as_str()), ("In blue", "aGk="));
    assert!(m.engine.take_back(&t.id, &id).unwrap().is_none(), "only once");
    assert_eq!(
        m.engine.send_at_work(&t.id, says("  ")).unwrap_err().reason,
        Reason::PromptEmpty,
        "nothing to say"
    );
    let_go(&t);
    m.wait_for(&t.id, Status::Idle);
    assert_eq!(told(&m, &t.id).last().unwrap().1, "Got: In green");
}

#[test]
fn codex_hears_it_too_and_what_it_does_not_take_goes_next() {
    use MessageKind::{Action, Said, Text, User};
    let m = bench();
    let say = |text: &str| {
        let t = m.engine.create(&m.project, Prompt { ai: Some(Ai::Codex), ..says(text) }).unwrap();
        m.wait_for(&t.id, Status::Running);
        m.engine.send_at_work(&t.id, says("In blue")).unwrap();
        m.wait_for(&t.id, Status::Idle);
        told(&m, &t.id)
    };
    let heard = [
        (User, "steps", false),
        (Said, "In blue", false),
        (Text, "Heard: In blue", false),
        (Text, "All set", false),
    ];
    assert_eq!(say("steps"), told_as(&heard));
    let refused = [
        (User, "steps deaf", false),
        (Text, "All set", false),
        (User, "In blue", false),
        (Action, "new.txt", false),
        (Text, "Got: In blue, with 0 images", false),
    ];
    assert_eq!(say("steps deaf"), told_as(&refused));
}

#[test]
fn what_codex_was_told_and_never_answered_still_waits() {
    let m = bench();
    let prompt = Prompt { ai: Some(Ai::Codex), ..says("ambush") };
    let t = m.engine.create(&m.project, prompt).unwrap();
    m.wait_for(&t.id, Status::Running);
    m.engine.send_at_work(&t.id, says("In blue")).unwrap();
    let t = m.wait_for(&t.id, Status::Stopped);
    assert_eq!(asked(&t)["reason"], "codex_unguarded");
    assert_eq!(told(&m, &t.id).pop(), told_as(&[(MessageKind::Said, "In blue", true)]).pop());
}

#[test]
fn what_was_written_to_an_agent_at_work_never_answers_what_nobody_saw() {
    let m = bench();
    let t = m.wait_for(&m.create("question color").id, Status::Question);
    // The window still showed it at work.
    m.engine.send_at_work(&t.id, says("And the docs")).unwrap();
    assert_eq!(m.engine.db().task(&t.id).unwrap().status, Status::Question);
    assert_eq!(told(&m, &t.id).pop(), told_as(&[(MessageKind::Said, "And the docs", true)]).pop());
    m.engine.send(&t.id, says("Green")).unwrap();
    let t = m.wait_for(&t.id, Status::Idle);
    assert_eq!(told(&m, &t.id).last().unwrap().1, "Got: And the docs\n\nGreen");
    // One that only ended asks for nothing: it goes on.
    m.engine.send_at_work(&t.id, says("And more")).unwrap();
    m.wait_for(&t.id, Status::Idle);
    assert_eq!(told(&m, &t.id).last().unwrap().1, "Got: And more");
}

#[test]
fn a_message_that_was_not_written_to_an_agent_at_work_is_never_a_second_one() {
    let m = bench();
    let t = m.wait_for(&m.create("waits").id, Status::Running);
    // As when it is pressed twice, and the first one has already put it to work.
    let again = m.engine.send(&t.id, says("In blue")).unwrap_err();
    assert_eq!(again.reason, Reason::TaskBusy);
    assert_eq!(told(&m, &t.id), told_as(&[(MessageKind::User, "waits", false)]));
    let_go(&t);
    m.wait_for(&t.id, Status::Idle);
    assert_eq!(m.engine.db().turns(&t.id).unwrap().len(), 1);
}

#[test]
fn what_is_written_in_the_same_moment_keeps_its_order() {
    let m = bench();
    let t = m.wait_for(&m.create("waits").id, Status::Running);
    let all: Vec<_> = (1..=12).map(|n| format!("number {n}")).collect();
    all.iter().for_each(|text| m.engine.send_at_work(&t.id, says(text)).unwrap());
    let waiting = told(&m, &t.id).into_iter().filter(|x| x.2).map(|x| x.1);
    assert_eq!(waiting.collect::<Vec<_>>(), all);
    m.engine.stop(&t.id).unwrap();
}
