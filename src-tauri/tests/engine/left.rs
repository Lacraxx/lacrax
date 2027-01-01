//! What an agent leaves running when it answers.
use super::*;
use lacrax_lib::db::Running;

fn alive(m: &Bench, t: &Task) -> bool {
    let turn = m.engine.db().turns(&t.id).unwrap().pop().unwrap();
    lacrax_lib::ai::is_alive(turn.pid, turn.started_at)
}

/// Whether each of them goes on.
fn up(left: &[Running]) -> Vec<bool> {
    left.iter().map(|r| lacrax_lib::ai::is_alive(r.pid, r.started_at)).collect()
}

/// What the window has of a task.
fn seen(m: &Bench, id: &str) -> Task {
    m.engine.load_state().unwrap().tasks.into_iter().find(|t| t.id == id).unwrap()
}

fn until(m: &Bench, what: &str, check: impl Fn() -> bool) {
    let start = Instant::now();
    while !check() {
        assert!(start.elapsed() < Duration::from_secs(20), "{what} never happened");
        m.round();
        sleep(Duration::from_millis(50));
    }
}

fn says(m: &Bench, t: &Task, text: &str) {
    m.engine.send(&t.id, Prompt { text: text.into(), ..Default::default() }).unwrap();
}

fn last_words(m: &Bench, t: &Task) -> String {
    let said = m.engine.conversation(&t.id).unwrap();
    said.into_iter().rfind(|m| m.kind == MessageKind::Text).unwrap().text
}

#[test]
fn a_task_that_leaves_a_server_ends_and_the_server_goes_on_until_it_is_stopped() {
    let m = bench();
    let t = m.create("serves 2");
    // Its AI stays for them: before, the task was at work for as long as they were.
    let ended = m.wait_for(&t.id, Status::Idle);
    assert_eq!(asked(&ended)["summary"], "They are up");
    assert_eq!(ended.files, 1, "what it did is known");
    assert!(alive(&m, &t));
    until(&m, "where they are", || {
        seen(&m, &t.id).running.iter().all(|r| r.address == "localhost:5173")
    });
    let left = seen(&m, &t.id).running;
    let commands: Vec<_> = left.iter().map(|r| r.command.as_str()).collect();
    assert_eq!(commands, ["npm run dev 0", "npm run dev 1"]);
    let processes = m.engine.db().running().unwrap();
    let are_up = || up(&processes);
    assert_eq!(are_up(), [true, true]);
    // The person asks for something else: only its AI leaves.
    says(&m, &t, "remember");
    let first = m.engine.db().turns(&t.id).unwrap()[0].clone();
    m.wait_for(&t.id, Status::Idle);
    assert!(!lacrax_lib::ai::is_alive(first.pid, first.started_at));
    assert_eq!(last_words(&m, &t), "serves 2", "it goes on with the same conversation");
    assert_eq!((are_up(), seen(&m, &t.id).running.len()), (vec![true, true], 2));
    // And the one that the person stops is that one, and no other.
    m.engine.stop_running(&t.id, &left[0].id).unwrap();
    assert_eq!(are_up(), [false, true]);
    assert_eq!(seen(&m, &t.id).running[0].id, left[1].id);
    m.engine.delete(&t.id).unwrap();
    assert_eq!(are_up(), [false, false]);
}

#[test]
fn when_what_it_left_running_ends_its_ai_says_so_and_it_is_news() {
    let m = bench();
    let t = m.create("serves");
    m.wait_for(&t.id, Status::Idle);
    m.engine.see(&t.id).unwrap();
    fs::write(m.dir.join("shop/end-it"), "").unwrap();
    until(&m, "what it says of it", || {
        asked(&m.engine.db().task(&t.id).unwrap())["summary"] == "They ended"
    });
    let t = seen(&m, &t.id);
    assert_eq!((t.status, t.is_seen), (Status::Idle, false));
    assert!(t.running.is_empty() && !alive(&m, &t));
    assert_eq!(m.engine.db().turns(&t.id).unwrap().len(), 1, "nobody asked for anything else");
    // What it had answered is not replaced by it.
    let said = m.engine.conversation(&t.id).unwrap();
    let again: Vec<_> = said.iter().filter(|x| x.again).map(|x| x.text.as_str()).collect();
    assert_eq!(again, ["They ended"]);
}

#[test]
fn closing_the_window_leaves_it_running_and_quitting_stops_it() {
    let mut m = bench();
    let t = m.create("serves");
    m.wait_for(&t.id, Status::Idle);
    m.engine = open_engine(&m.dir, &m.events);
    m.round();
    let left = m.engine.db().running().unwrap();
    assert_eq!(seen(&m, &t.id).running.len(), 1);
    assert!(alive(&m, &t) && up(&left) == [true]);
    assert_eq!(m.engine.active(), 0, "nobody is at work");
    m.engine.stop_all();
    assert!(!alive(&m, &t) && up(&left) == [false]);
}

#[test]
fn another_task_in_the_same_folder_is_alone_in_it() {
    let m = bench();
    let t = m.create("serves");
    m.wait_for(&t.id, Status::Idle);
    let other = m.create("write a.txt one");
    m.wait_for(&other.id, Status::Idle);
    assert!(!alive(&m, &t), "it could have acted there by itself");
    assert_eq!(seen(&m, &t.id).running.len(), 1, "and the server goes on");
    assert!(m.engine.db().turns(&other.id).unwrap()[0].copy.is_empty(), "nobody was at work");
}

#[test]
fn in_a_chat_it_is_at_work_until_that_ends_or_the_person_says_something() {
    let m = bench();
    let ask = Prompt { text: "serves".into(), ..Default::default() };
    let t = m.engine.create("", ask).unwrap();
    until(&m, "its answer", || {
        m.engine.conversation(&t.id).unwrap().iter().any(|x| x.text == "They are up")
    });
    sleep(Duration::from_millis(1200));
    m.round();
    assert_eq!(m.engine.db().task(&t.id).unwrap().status, Status::Running);
    let more = Prompt { text: "remember".into(), ..Default::default() };
    m.engine.send_at_work(&t.id, more).unwrap();
    m.wait_for(&t.id, Status::Idle);
    assert_eq!(last_words(&m, &t), "serves");
    assert!(m.engine.db().running().unwrap().is_empty());
}

#[test]
fn what_the_person_does_while_it_runs_is_never_of_the_agent() {
    let m = bench();
    let t = m.create("serves");
    m.wait_for(&t.id, Status::Idle);
    let turn = m.engine.db().turns(&t.id).unwrap()[0].id.clone();
    let shop = m.dir.join("shop");
    let touched = || m.engine.check_rewind(&t.id, &turn).unwrap().own;
    assert!(touched().is_empty());
    sleep(Duration::from_millis(1100));
    fs::write(shop.join("served.txt"), "two\n").unwrap();
    fs::write(shop.join("mine.txt"), "mine\n").unwrap();
    assert_eq!(touched(), ["served.txt"], "with its AI still there");
    fs::write(shop.join("end-it"), "").unwrap();
    until(&m, "what it says of it", || {
        asked(&m.engine.db().task(&t.id).unwrap())["summary"] == "They ended"
    });
    let own = m.engine.db().turns(&t.id).unwrap()[0].own.clone();
    assert_eq!(own.iter().map(|b| b.path.as_str()).collect::<Vec<_>>(), ["served.txt"]);
}

#[test]
fn going_back_still_says_what_the_person_touched_once_its_ai_has_left() {
    let m = bench();
    let t = m.create("serves");
    m.wait_for(&t.id, Status::Idle);
    let turn = m.engine.db().turns(&t.id).unwrap()[0].id.clone();
    sleep(Duration::from_millis(1100));
    fs::write(m.dir.join("shop/served.txt"), "two\n").unwrap();
    sleep(Duration::from_millis(1100));
    let left = seen(&m, &t.id).running;
    m.engine.stop_running(&t.id, &left[0].id).unwrap();
    assert!(!alive(&m, &t));
    assert_eq!(m.engine.check_rewind(&t.id, &turn).unwrap().own, ["served.txt"]);
}

#[test]
fn nobody_wakes_in_a_folder_while_the_files_of_another_task_go_back() {
    let m = bench();
    let other = m.create("write b.txt one");
    m.wait_for(&other.id, Status::Idle);
    let t = m.create("serves");
    m.wait_for(&t.id, Status::Idle);
    assert!(alive(&m, &t));
    let first = m.engine.db().turns(&other.id).unwrap()[0].id.clone();
    m.engine.rewind(&other.id, &first).unwrap();
    assert!(!alive(&m, &t), "it could have written there meanwhile");
    assert_eq!(seen(&m, &t.id).running.len(), 1, "and the server goes on");
}
