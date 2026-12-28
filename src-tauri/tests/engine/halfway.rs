//! What closes, fails or comes at once, halfway through something.

use super::*;

#[test]
fn what_never_got_to_start_keeps_its_instruction() {
    let m = bench();
    let t = m.create("silent one");
    let said = |text: &str| {
        m.wait_for(&t.id, Status::Stopped);
        m.engine.resume(&t.id, Prompt { text: text.into(), ..Default::default() }, "Go on")?;
        m.engine.db().turns(&t.id).map(|all| all.last().unwrap().instruction.clone())
    };
    assert_eq!(said("").unwrap(), "silent one");
    assert_eq!(said("and be brief").unwrap(), "silent one\n\nand be brief");
    assert_eq!(said("in English").unwrap(), "silent one\n\nand be brief\n\nin English");
}

#[test]
fn what_is_asked_for_is_kept_whole_or_not_at_all() {
    let m = bench();
    let prompt = |text: &str| Prompt { text: text.into(), ..Default::default() };
    let turns = |t: &Task| m.engine.db().turns(&t.id).unwrap().len();
    let history = cut_before(&m, "insert on turns");
    let e = m.engine.create(&m.project, prompt("fix it")).unwrap_err();
    assert_eq!(e.reason, Reason::HistoryError);
    assert!(m.engine.db().tasks().unwrap().is_empty(), "one that could never go on");
    history.execute_batch("drop trigger cut").unwrap();
    let t = m.create("fix it");
    m.wait_for(&t.id, Status::Review);
    let history = cut_before(&m, "update of status on tasks");
    let e = m.engine.send(&t.id, prompt("and the header")).unwrap_err();
    assert_eq!((e.reason, turns(&t)), (Reason::HistoryError, 1), "a message nobody would send");
    history.execute_batch("drop trigger cut").unwrap();
    m.engine.send(&t.id, prompt("and the header")).unwrap();
    m.wait_for(&t.id, Status::Review);
    assert_eq!(turns(&t), 2);
}

#[test]
fn it_never_works_more_alone_than_its_task_says() {
    let m = bench();
    let t = m.create("several npm test ; npm run lint");
    let asks = m.wait_for(&t.id, Status::Permission);
    let history = cut_before(&m, "update of permissions on tasks");
    let e = m.engine.answer(&t.id, &Bench::id(&asks), true, None, true).unwrap_err();
    assert_eq!(e.reason, Reason::HistoryError);
    // Nobody told it yes: it still waits, and it can be answered again.
    let asks = m.wait_for(&t.id, Status::Permission);
    assert_eq!((asks.permissions.as_str(), &asked(&asks)["code"]), ("default", &json!("npm test")));
    history.execute_batch("drop trigger cut").unwrap();
    m.engine.answer(&t.id, &Bench::id(&asks), true, None, true).unwrap();
    assert_eq!(m.wait_for(&t.id, Status::Review).permissions, "auto");
}

#[test]
fn catches_up_when_reopened() {
    let m = bench();
    let t = m.create("permission npm run build");
    m.wait_for(&t.id, Status::Permission);
    // A second instance, as if Lacrax had been closed and opened.
    let second = open_engine(&m.dir, &m.events);
    let t = second.db().task(&t.id).unwrap();
    assert_eq!(t.status, Status::Permission);
    second.answer(&t.id, &Bench::id(&t), true, None, false).unwrap();
    m.wait_for(&t.id, Status::Review);
    let notices =
        m.events.lock().unwrap().iter().filter(|e| matches!(e, Event::Notice { .. })).count();
    assert_eq!(notices, 2, "one for the permission and one at the end");
}

#[test]
fn an_update_leaves_the_working_agents_their_permissions() {
    let m = bench();
    let t = m.create("later npm test");
    // What opens after an update is another program, with its own date.
    let updated = m.dir.join("updated.exe");
    fs::copy(env!("CARGO_BIN_EXE_lacrax"), &updated).unwrap();
    let file = fs::File::options().write(true).open(&updated).unwrap();
    file.set_modified(SystemTime::now()).unwrap();
    drop(file);
    let second = Engine::new(m.dir.join("home"), updated, |_| {}).unwrap();
    fs::write(Path::new(&t.folder).join("go"), "").unwrap();
    let t = m.wait_for(&t.id, Status::Permission);
    second.answer(&t.id, &Bench::id(&t), true, None, false).unwrap();
    m.wait_for(&t.id, Status::Review);
    assert_eq!(fs::read_to_string(Path::new(&t.folder).join("executed.txt")).unwrap(), "npm test");
}

#[test]
fn a_request_is_answered_once_and_a_message_is_sent_once() {
    let m = bench();
    let t = m.create("permission npm test");
    let t = m.wait_for(&t.id, Status::Permission);
    let id = Bench::id(&t);
    assert_eq!(at_once(|| m.engine.answer(&t.id, &id, true, None, false).is_ok()), 1);
    m.wait_for(&t.id, Status::Review);
    let more = || Prompt { text: "one more thing".into(), ..Default::default() };
    assert_eq!(at_once(|| m.engine.send(&t.id, more()).is_ok()), 1);
    m.wait_for(&t.id, Status::Review);
    assert_eq!(m.engine.db().turns(&t.id).unwrap().len(), 2);
}

#[test]
fn quitting_stops_every_agent_and_lets_none_begin() {
    let m = bench();
    let asks = m.wait_for(&m.create("permission npm test").id, Status::Permission);
    let slow = m.wait_for(&m.create("slow").id, Status::Running);
    assert_eq!(m.engine.active(), 2);
    m.events.lock().unwrap().clear();
    m.engine.stop_all();
    // Asked for at the very last moment.
    let waits = m.create("anything else");
    m.engine.tick();
    let status = |engine: &Engine, id: &str| engine.db().task(id).unwrap().status;
    for t in [&asks, &slow] {
        let turn = m.engine.db().turns(&t.id).unwrap().pop().unwrap();
        assert!(!lacrax_lib::ai::is_alive(turn.pid, turn.started_at), "{}", t.title);
        assert_eq!(status(&m.engine, &t.id), Status::Stopped);
    }
    assert_eq!(status(&m.engine, &waits.id), Status::Queued);
    assert_eq!(m.engine.active(), 0);
    let told = m.events.lock().unwrap().iter().any(|e| matches!(e, Event::Notice(_)));
    assert!(!told, "whoever quits does not want to be told");

    // The next time: what waited starts on its own, and what was stopped goes on when asked.
    let again = open_engine(&m.dir, &m.events);
    let until = |id: &str, wanted: Status| {
        let t0 = Instant::now();
        while status(&again, id) != wanted {
            assert!(t0.elapsed() < Duration::from_secs(20), "{:?}", status(&again, id));
            again.tick();
            sleep(Duration::from_millis(50));
        }
    };
    until(&waits.id, Status::Review);
    assert_eq!(status(&again, &asks.id), Status::Stopped);
    again.resume(&asks.id, Prompt::default(), "permission npm test").unwrap();
    until(&asks.id, Status::Permission);
}

#[test]
fn quitting_right_after_an_agent_ends_keeps_what_it_did() {
    let m = bench();
    let t = m.create("anything");
    let turn = m.engine.db().turns(&t.id).unwrap().remove(0);
    let t0 = Instant::now();
    while lacrax_lib::ai::is_alive(turn.pid, turn.started_at) {
        assert!(t0.elapsed() < Duration::from_secs(20));
        sleep(Duration::from_millis(20));
    }
    m.engine.stop_all();
    assert_eq!(m.engine.db().task(&t.id).unwrap().status, Status::Review);
}

#[test]
fn stopping_a_task_that_just_ended_keeps_its_ending() {
    let m = bench();
    let t = m.create("anything");
    let turn = m.engine.db().turns(&t.id).unwrap().remove(0);
    let t0 = Instant::now();
    while lacrax_lib::ai::is_alive(turn.pid, turn.started_at) {
        assert!(t0.elapsed() < Duration::from_secs(20));
        sleep(Duration::from_millis(20));
    }
    // Slow right after reading the ending, and before writing it down.
    let (reading, heard) = mpsc::channel();
    let slow = Engine::new(m.dir.join("home"), "no-program".into(), move |e| {
        if matches!(e, Event::Conversation(_)) && reading.send(()).is_ok() {
            sleep(Duration::from_millis(300));
        }
    })
    .unwrap();
    std::thread::scope(|s| {
        s.spawn(|| slow.tick());
        heard.recv().unwrap();
        slow.stop(&t.id).unwrap();
    });
    assert_eq!(m.engine.db().task(&t.id).unwrap().status, Status::Review);
}

#[test]
fn a_failure_with_one_task_stops_neither_the_rest_nor_the_watcher() {
    let m = bench();
    let (bad, good) = (m.create("anything"), m.create("something"));
    let id = bad.id.clone();
    let watcher = Engine::new(m.dir.join("home"), "no-program".into(), move |e| {
        assert!(e != Event::Conversation(id.clone()), "this task breaks it");
    })
    .unwrap();
    let t0 = Instant::now();
    while watcher.db().task(&good.id).unwrap().status != Status::Review {
        assert!(t0.elapsed() < Duration::from_secs(20));
        watcher.tick();
        sleep(Duration::from_millis(50));
    }
    let log = fs::read_to_string(m.dir.join("home/logs/lacrax.log")).unwrap();
    assert!(log.contains(&bad.id) && log.contains("this task breaks it"), "{log}");
}

#[test]
fn many_at_once() {
    let m = bench();
    let finished = std::sync::atomic::AtomicBool::new(false);
    let created: Vec<Task> = std::thread::scope(|s| {
        s.spawn(|| {
            while !finished.load(std::sync::atomic::Ordering::Relaxed) {
                m.engine.tick()
            }
        });
        let threads: Vec<_> = (0..8).map(|_| s.spawn(|| m.create("same name"))).collect();
        let v = threads.into_iter().map(|h| h.join().unwrap()).collect();
        finished.store(true, std::sync::atomic::Ordering::Relaxed);
        v
    });
    let branches: std::collections::HashSet<_> = created.iter().map(|t| &t.branch).collect();
    assert_eq!(branches.len(), 8);
    for t in &created {
        m.wait_for(&t.id, Status::Review);
        assert_eq!(m.engine.db().turns(&t.id).unwrap().len(), 1);
    }
}

#[test]
fn what_never_got_to_start_keeps_its_images() {
    let m = bench();
    let image = |data: &str| ImageAttachment { mime: "image/png".into(), data: data.into() };
    let with = |text: &str, images| Prompt { text: text.into(), images, ..Default::default() };
    let first = with("silent one", vec![image("b25l"), image("dHdv")]);
    let t = m.engine.create(&m.project, first).unwrap();
    m.wait_for(&t.id, Status::Stopped);
    m.engine.resume(&t.id, with("", vec![image("dGhyZWU=")]), "Go on").unwrap();
    let turn = m.engine.db().turns(&t.id).unwrap().pop().unwrap();
    assert_eq!(turn.images, 3);
    let kept = m.dir.join("home/runs").join(turn.id).join("attachments");
    let read = |n: u32| fs::read_to_string(kept.join(format!("{n}.png"))).unwrap();
    assert_eq!([read(1), read(2), read(3)], ["one", "two", "three"]);
}
