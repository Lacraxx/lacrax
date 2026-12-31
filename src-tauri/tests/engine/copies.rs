//! Two agents in one folder: the second works in a copy, and what it does gets to the folder.

use super::{
    rewind::{back_to, recover, send},
    *,
};

const LINES: &str = "one\ntwo\nthree\nfour\nfive\nsix\n";

fn shop(m: &Bench) -> PathBuf {
    m.dir.join("shop")
}

fn read(folder: &Path, file: &str) -> String {
    fs::read_to_string(folder.join(file)).unwrap_or("nothing".into()).replace('\r', "")
}

fn status(m: &Bench, t: &Task) -> Status {
    m.engine.db().task(&t.id).unwrap().status
}

fn work(m: &Bench, t: &Task) -> Vec<String> {
    let all = m.engine.work(&t.id, |work, own| work.named_changes(own)).unwrap();
    all.into_iter().map(|c| c.path).collect()
}

/// A project with some lines, and an agent at work in its folder until there is a "go" in it.
fn busy() -> (Bench, Task) {
    let m = bench();
    fill(&shop(&m), &[("lines.txt", LINES), (".gitignore", ".env\nnode_modules/\n")], &[]);
    fs::write(shop(&m).join("ready.txt"), "of the person").unwrap();
    git_in(&shop(&m), &["add", "ready.txt"]);
    // It runs something when it is told to go on: with that, what is new there is its own.
    let ask = Prompt { permissions: "auto".into(), ..Default::default() };
    let ask = Prompt { text: "later npm test".into(), ..ask };
    let first = m.engine.create(&m.project, ask).unwrap();
    m.wait_for(&first.id, Status::Running);
    (m, first)
}

/// Another one, at work in its copy until there is a "go" there. With where that is.
fn in_a_copy(m: &Bench, says: &str) -> (Task, PathBuf) {
    let t = m.create(&format!("waits {says}"));
    let t = m.wait_for(&t.id, Status::Running);
    let copy = PathBuf::from(&t.folder);
    assert_eq!(copy.parent().unwrap().file_name().unwrap(), "copies");
    (t, copy)
}

fn end(m: &Bench, t: &Task, folder: &Path) -> Task {
    fs::write(folder.join("go"), "").unwrap();
    m.wait_for(&t.id, Status::Idle)
}

/// What is left of the copies, once nobody works in one.
fn copies(m: &Bench) -> usize {
    m.round();
    fs::read_dir(m.dir.join("home/copies")).map_or(0, |all| all.count())
}

#[test]
fn two_agents_work_at_the_same_time_and_the_folder_ends_with_what_both_did() {
    let (m, first) = busy();
    let shop = shop(&m);
    let (second, copy) = in_a_copy(&m, "The second is done");
    // Each one goes on with its own, also in the same file.
    fs::write(shop.join("lines.txt"), LINES.replace("two", "2")).unwrap();
    fs::write(copy.join("lines.txt"), LINES.replace("five", "5")).unwrap();
    fs::write(copy.join("new.txt"), "new\n").unwrap();
    assert_eq!(work(&m, &second), ["lines.txt", "new.txt"], "what it did so far");
    assert_eq!((read(&shop, "new.txt").as_str(), status(&m, &first)), ("nothing", Status::Running));

    let second = end(&m, &second, &copy);
    assert_eq!(status(&m, &first), Status::Running, "nobody waited for the other");
    assert_eq!(read(&shop, "lines.txt"), LINES.replace("two", "2").replace("five", "5"));
    assert_eq!(read(&shop, "new.txt"), "new\n");
    assert_eq!(Path::new(&second.folder).canonicalize().unwrap(), shop.canonicalize().unwrap());
    assert_eq!((second.files, work(&m, &second)), (2, vec!["lines.txt".into(), "new.txt".into()]));
    assert_eq!(copies(&m), 0);
    let left = git_says(&shop, &["status", "--porcelain"]);
    assert_eq!(left, "M lines.txt\nA  ready.txt\n?? new.txt", "what was ready stays ready");
    assert_eq!(git_says(&shop, &["log", "--all", "--format=%s"]), "more\nstart");
    // Of the first one is only what it did.
    let first = end(&m, &first, &shop);
    assert_eq!(work(&m, &first), ["executed.txt", "lines.txt"]);
    back_to(&m, &first, 0);
    assert_eq!(read(&shop, "lines.txt"), LINES.replace("five", "5"));
    back_to(&m, &second, 0);
    assert_eq!(read(&shop, "new.txt"), "nothing");
}

#[test]
fn what_it_needs_to_run_is_in_its_copy_and_the_one_of_the_person_stays() {
    let m = bench();
    let shop = shop(&m);
    let left = [(".env", "KEY=1"), ("node_modules/left/index.js", "left")];
    fill(&shop, &[(".gitignore", ".env\nnode_modules/\n")], &left);
    let first = m.create("waits Done");
    m.wait_for(&first.id, Status::Running);
    let (second, copy) = in_a_copy(&m, "Done");
    assert_eq!(
        (read(&copy, ".env").as_str(), read(&copy, "node_modules/left/index.js").as_str()),
        ("KEY=1", "left")
    );
    let turn = m.engine.db().last_turn(&second.id).unwrap().unwrap();
    let settings = fs::read_to_string(m.dir.join("home/runs").join(turn.id).join("settings.json"));
    let settings = settings.unwrap();
    assert!(settings.contains(&format!("copies/{}/.env)", second.id)), "{settings}");
    assert!(settings.contains("Edit(//") && settings.contains("/shop/**)"), "{settings}");
    // As an "npm ci" of its own, and a key that the person let it change.
    fs::remove_dir_all(copy.join("node_modules")).unwrap();
    fs::write(copy.join(".env"), "KEY=2").unwrap();
    end(&m, &second, &copy);
    assert_eq!(
        (read(&shop, ".env").as_str(), read(&shop, "node_modules/left/index.js").as_str()),
        ("KEY=2", "left")
    );
}

#[test]
fn when_two_change_the_same_its_ai_puts_both_together() {
    let (m, first) = busy();
    let shop = shop(&m);
    let (second, copy) = in_a_copy(&m, "The second is done");
    fs::write(shop.join("lines.txt"), LINES.replace("two", "two of the first")).unwrap();
    fs::write(copy.join("lines.txt"), LINES.replace("two", "two of the second")).unwrap();
    fs::write(copy.join("new.txt"), "new\n").unwrap();
    m.events.lock().unwrap().clear();
    let second = end(&m, &second, &copy);
    let both = LINES.replace("two", "two of the first\ntwo of the second");
    assert_eq!((read(&shop, "lines.txt"), read(&shop, "new.txt")), (both, "new\n".into()));
    assert_eq!(asked(&second)["summary"], "Both are there");
    assert_eq!(work(&m, &second), ["lines.txt", "new.txt"]);
    // The person asked once, and is told once.
    let said = told(&m, &second.id);
    let of = |kind: MessageKind| {
        said.iter().filter(|(k, _)| *k == kind).map(|(_, t)| t.as_str()).collect::<Vec<_>>()
    };
    assert_eq!(of(MessageKind::User), ["waits The second is done"]);
    assert_eq!(of(MessageKind::Clash), ["lines.txt"]);
    let notices = m.events.lock().unwrap().iter().filter(|e| matches!(e, Event::Notice(_))).count();
    assert_eq!((notices, status(&m, &first)), (1, Status::Running));
    end(&m, &first, &shop);
    // All of it goes back at once, and what the other one did stays.
    back_to(&m, &second, 0);
    assert_eq!(read(&shop, "lines.txt"), LINES.replace("two", "two of the first"));
    assert_eq!(read(&shop, "new.txt"), "nothing");
}

#[test]
fn what_its_ai_cannot_put_together_is_up_to_the_person_and_never_gets_there_with_marks() {
    let (m, first) = busy();
    let shop = shop(&m);
    let (second, copy) = in_a_copy(&m, "Done");
    let of_the_first = LINES.replace("two", "2");
    fs::write(shop.join("lines.txt"), &of_the_first).unwrap();
    fs::write(copy.join("lines.txt"), LINES.replace("two", "TWO")).unwrap();
    fs::write(copy.join("stubborn"), "").unwrap();
    fs::write(copy.join("go"), "").unwrap();
    let left = m.wait_for(&second.id, Status::Stopped);
    assert_eq!(
        (asked(&left)["reason"].as_str(), asked(&left)["detail"].as_str()),
        (Some("clash_left"), Some("lines.txt"))
    );
    assert_eq!(told(&m, &second.id).iter().filter(|(k, _)| *k == MessageKind::Clash).count(), 2);
    assert_eq!(
        (read(&shop, "lines.txt"), read(&shop, "stubborn")),
        (of_the_first.clone(), "nothing".into())
    );
    assert!(work(&m, &second).contains(&"lines.txt".into()), "the person sees what is left");
    // Lacrax closed and opened in between, and the person says how to go on.
    let again = open_engine(&m.dir, &m.events);
    assert!(again.work(&second.id, |work, own| work.changes(own)).unwrap().len() > 1);
    fs::remove_file(copy.join("stubborn")).unwrap();
    send(&m, &second, "write other.txt more");
    let second = m.wait_for(&second.id, Status::Idle);
    assert_eq!(read(&shop, "lines.txt"), LINES.replace("two", "2\nTWO"));
    assert_eq!((read(&shop, "other.txt").as_str(), copies(&m)), ("more", 0));
    assert_eq!(asked(&second)["summary"], "Written");
    end(&m, &first, &shop);
}

#[test]
fn whoever_is_asked_for_something_of_git_waits_for_the_folder() {
    let (m, first) = busy();
    let shop = shop(&m);
    let second = m.create("write b.txt then commit it");
    m.round();
    m.round();
    let behind = |t: &Task| {
        let all = m.engine.load_state().unwrap().tasks;
        all.into_iter().find(|x| x.id == t.id).unwrap().behind
    };
    assert_eq!((status(&m, &second), behind(&second)), (Status::Queued, first.id.clone()));
    // One that can work meanwhile does not wait for the one that cannot.
    let (third, copy) = in_a_copy(&m, "Done");
    assert_eq!(behind(&third), "");
    end(&m, &third, &copy);
    assert_eq!(status(&m, &second), Status::Queued);
    end(&m, &first, &shop);
    m.wait_for(&second.id, Status::Idle);
    assert_eq!(read(&shop, "b.txt"), "then commit it");
}

#[test]
fn what_is_asked_of_git_to_one_in_a_copy_is_told_when_it_is_in_the_folder() {
    let (m, first) = busy();
    let (second, copy) = in_a_copy(&m, "Done");
    let say = |text: &str| {
        let p = Prompt { text: text.into(), ..Default::default() };
        m.engine.send_at_work(&second.id, p).unwrap();
    };
    say("write c.txt and commit");
    let waits = m.engine.conversation(&second.id).unwrap().pop().unwrap();
    assert!(waits.waiting.is_some() && waits.goes_next);
    fs::write(copy.join("go"), "").unwrap();
    m.wait_for(&second.id, Status::Queued);
    m.round();
    assert_eq!((status(&m, &second), copies(&m)), (Status::Queued, 0), "the first one has it");
    end(&m, &first, &shop(&m));
    m.wait_for(&second.id, Status::Idle);
    assert_eq!(read(&shop(&m), "c.txt"), "and commit");
}

#[test]
fn a_folder_with_no_commits_has_one_agent_at_a_time() {
    let m = bench();
    let new = m.dir.join("new");
    fs::create_dir_all(&new).unwrap();
    fs::write(new.join("notes.txt"), "mine\n").unwrap();
    let project = m.engine.add_project(&new).unwrap().id;
    let ask = |text: &str| Prompt { text: text.into(), ..Default::default() };
    let first = m.engine.create(&project, ask("waits Done")).unwrap();
    m.wait_for(&first.id, Status::Running);
    let second = m.engine.create(&project, ask("write a.txt one")).unwrap();
    m.round();
    m.round();
    assert_eq!((status(&m, &second), copies(&m)), (Status::Queued, 0));
    end(&m, &first, &new);
    m.wait_for(&second.id, Status::Idle);
    assert_eq!(read(&new, "a.txt"), "one");
}

#[test]
fn stopped_halfway_what_it_did_is_in_the_folder_too() {
    let (m, first) = busy();
    let shop = shop(&m);
    let (second, copy) = in_a_copy(&m, "Done");
    fs::write(copy.join("half.txt"), "half").unwrap();
    m.engine.stop(&second.id).unwrap();
    let now = m.engine.db().task(&second.id).unwrap();
    assert_eq!(
        (now.status, asked(&now)["reason"].as_str()),
        (Status::Stopped, Some("stopped_by_person"))
    );
    assert_eq!(
        (read(&shop, "half.txt").as_str(), work(&m, &now)),
        ("half", vec!["half.txt".into()])
    );
    // And if Lacrax quits, with all of them.
    let (third, copy) = in_a_copy(&m, "Done");
    fs::write(copy.join("third.txt"), "third").unwrap();
    m.engine.stop_all();
    assert_eq!([&first, &third].map(|t| status(&m, t)), [Status::Stopped; 2]);
    assert_eq!(read(&shop, "third.txt"), "third");
}

#[test]
fn if_lacrax_closes_while_the_files_move_it_is_done_when_it_opens() {
    let (m, first) = busy();
    let shop = shop(&m);
    let (second, copy) = in_a_copy(&m, "Done");
    let (lines, new) = (LINES.replace("five", "5"), "new\n");
    fs::write(copy.join("lines.txt"), &lines).unwrap();
    fs::write(copy.join("new.txt"), new).unwrap();
    fs::write(copy.join("go"), "").unwrap();
    m.read_to_the_end(&second.id);
    // As it is left there: noted down, with its files already in the folder.
    let tree = || Now::of(&shop).unwrap().tree.clone();
    let before = tree();
    fs::write(shop.join("lines.txt"), &lines).unwrap();
    fs::write(shop.join("new.txt"), new).unwrap();
    let turn = m.engine.db().last_turn(&second.id).unwrap().unwrap().id;
    let (task, folder) = (second.id.clone(), shop.to_string_lossy().into_owned());
    let there = Arrival { turn, task, folder, before, after: tree(), ..Default::default() };
    m.engine.db().begin_arrival(&there).unwrap();
    // One of a folder that is not there any more keeps nobody waiting.
    let gone = m.dir.join("gone").to_string_lossy().into_owned();
    let gone = Arrival { turn: "gone".into(), folder: gone, ..there };
    m.engine.db().begin_arrival(&gone).unwrap();
    // The person goes on in one of those files before opening it again.
    fs::write(shop.join("lines.txt"), lines.replace("one", "1")).unwrap();
    let again = open_engine(&m.dir, &m.events);
    assert_eq!(read(&shop, "new.txt"), "nothing", "all as it was, to do it again");
    for _ in 0..2 {
        again.bring_copies();
        again.tick();
    }
    let now = again.db().task(&second.id).unwrap();
    assert_eq!((now.status, read(&shop, "new.txt").as_str()), (Status::Idle, new));
    assert_eq!(read(&shop, "lines.txt"), lines.replace("one", "1"));
    drop(again);
    end(&m, &first, &shop);
}

#[test]
fn if_it_cannot_be_written_down_the_files_go_back_and_it_is_tried_again() {
    let (m, first) = busy();
    let shop = shop(&m);
    let (second, copy) = in_a_copy(&m, "Done");
    fs::write(copy.join("new.txt"), "new\n").unwrap();
    fs::write(copy.join("go"), "").unwrap();
    m.read_to_the_end(&second.id);
    // Somebody else's git is halfway through something: this one does not need its lock.
    let lock = shop.join(".git/index.lock");
    fs::write(&lock, "").unwrap();
    let cut = cut_before(&m, "delete on copies");
    m.engine.bring_copies();
    assert_eq!(
        (read(&shop, "new.txt").as_str(), status(&m, &second)),
        ("nothing", Status::Running)
    );
    assert!(m.engine.db().halfway_arrivals().unwrap().is_empty());
    cut.execute_batch("drop trigger cut").unwrap();
    m.wait_for(&second.id, Status::Idle);
    assert_eq!((read(&shop, "new.txt").as_str(), lock.exists()), ("new\n", true));
    fs::remove_file(lock).unwrap();
    end(&m, &first, &shop);
}

#[test]
fn if_lacrax_closes_as_the_marks_are_left_its_ai_is_told_of_them_all_the_same() {
    let (m, first) = busy();
    let shop = shop(&m);
    let (second, copy) = in_a_copy(&m, "Done");
    fs::write(shop.join("lines.txt"), LINES.replace("two", "of the first")).unwrap();
    fs::write(copy.join("lines.txt"), LINES.replace("two", "of the second")).unwrap();
    fs::write(copy.join("go"), "").unwrap();
    m.read_to_the_end(&second.id);
    let is_again = "exists (select 1 from copies where task = new.task and own <> '')";
    let cut = cut_before(&m, &format!("insert on copies when {is_again}"));
    m.engine.bring_copies();
    assert!(read(&copy, "lines.txt").contains("<<<<<<<"), "{}", read(&copy, "lines.txt"));
    cut.execute_batch("drop trigger cut").unwrap();
    m.wait_for(&second.id, Status::Idle);
    let both = read(&shop, "lines.txt");
    assert!(both.contains("of the first\n") && both.contains("of the second\n"), "{both}");
    assert!(!both.contains("<<<<<<<") && !both.contains(">>>>>>>"), "{both}");
    end(&m, &first, &shop);
}

#[test]
fn going_back_from_a_copy_moves_nothing_in_the_folder_and_it_can_be_recovered() {
    let (m, first) = busy();
    let shop = shop(&m);
    let (second, copy) = in_a_copy(&m, "Done");
    fs::write(copy.join("lines.txt"), LINES.replace("five", "5")).unwrap();
    let turn = m.engine.db().turns(&second.id).unwrap()[0].id.clone();
    let check = m.engine.check_rewind(&second.id, &turn).unwrap();
    assert_eq!((check.back, check.gone), (vec!["lines.txt".into()], vec![]));
    assert_eq!(back_to(&m, &second, 0), "waits Done");
    assert_eq!(
        (read(&shop, "lines.txt").as_str(), copies(&m), status(&m, &first)),
        (LINES, 0, Status::Running)
    );
    assert_eq!(recover(&m, &second).unwrap_err().reason, Reason::FolderBusy);
    fs::write(shop.join("lines.txt"), LINES.replace("two", "2")).unwrap();
    end(&m, &first, &shop);
    recover(&m, &second).unwrap();
    assert_eq!(read(&shop, "lines.txt"), LINES.replace("two", "2").replace("five", "5"));
    assert_eq!(work(&m, &second), ["lines.txt"]);
    // From here on it is as any other, with nothing left of where it worked.
    back_to(&m, &second, 0);
    assert_eq!(read(&shop, "lines.txt"), LINES.replace("two", "2"));
}

#[test]
fn deleting_a_task_with_its_work_apart_takes_nothing_from_the_folder() {
    let (m, first) = busy();
    let shop = shop(&m);
    let (second, copy) = in_a_copy(&m, "Done");
    fs::write(shop.join("lines.txt"), LINES.replace("two", "2")).unwrap();
    fs::write(copy.join("lines.txt"), LINES.replace("two", "TWO")).unwrap();
    fs::write(copy.join("stubborn"), "").unwrap();
    fs::write(copy.join("go"), "").unwrap();
    m.wait_for(&second.id, Status::Stopped);
    m.engine.delete(&second.id).unwrap();
    assert!(!copy.exists());
    assert_eq!((read(&shop, "lines.txt"), copies(&m)), (LINES.replace("two", "2"), 0));
    let names = git_says(&shop, &["for-each-ref", "--format=%(refname)", "refs/lacrax"]);
    assert!(!names.contains(&second.id), "{names}");
    end(&m, &first, &shop);
}

#[test]
fn a_file_that_somebody_has_open_is_brought_as_soon_as_they_close_it() {
    let (m, first) = busy();
    let shop = shop(&m);
    let (second, copy) = in_a_copy(&m, "Done");
    fs::create_dir_all(shop.join("deep")).unwrap();
    fs::write(copy.join("lines.txt"), LINES.replace("five", "5")).unwrap();
    fs::write(copy.join("new.txt"), "new\n").unwrap();
    fs::write(copy.join("go"), "").unwrap();
    m.read_to_the_end(&second.id);
    let open = in_use(&shop.join("lines.txt"));
    m.round();
    assert_eq!(
        (status(&m, &second), read(&shop, "new.txt").as_str()),
        (Status::Running, "nothing")
    );
    drop(open);
    m.wait_for(&second.id, Status::Idle);
    assert_eq!(
        (read(&shop, "lines.txt"), read(&shop, "new.txt").as_str()),
        (LINES.replace("five", "5"), "new\n")
    );
    end(&m, &first, &shop);
}

#[test]
fn what_is_said_of_its_files_is_by_their_place_in_the_project() {
    let (m, first) = busy();
    let second = m.create("draft npm test");
    // The window opens it while its copy is made.
    m.engine.conversation(&second.id).unwrap();
    let asks = m.wait_for(&second.id, Status::Permission);
    let copy = PathBuf::from(&asks.folder);
    let theirs = m.engine.own_folder(&asks).canonicalize().unwrap();
    assert_eq!(theirs, shop(&m).canonicalize().unwrap(), "the person opens theirs");
    fs::write(copy.join("deep.txt"), "").unwrap();
    m.engine.answer(&second.id, &Bench::id(&asks), true, None, false).unwrap();
    let second = m.wait_for(&second.id, Status::Idle);
    let files: Vec<_> = m.engine.conversation(&second.id).unwrap();
    let files: Vec<_> =
        files.iter().filter(|x| x.verb == Some(Verb::Write)).map(|x| x.text.clone()).collect();
    assert_eq!(files, ["new.txt"]);
    end(&m, &first, &shop(&m));
}

#[test]
fn what_it_checked_in_its_copy_counts_only_if_nobody_else_did_anything() {
    let (m, first) = busy();
    let list =
        vec![Check { name: "Tests".into(), command: "npm test".into(), ..Default::default() }];
    m.engine.save_checks(&m.project, list).unwrap();
    let passed = |t: &Task| {
        m.engine.watch_checks();
        m.engine.task_checks(&t.id).unwrap().rows[0].state
    };
    let ran = |text: &str| {
        let t = m.create(text);
        m.wait_for(&t.id, Status::Idle)
    };
    let alone = ran("ran npm test");
    assert_eq!(passed(&alone), Some(StepState::Passed));
    fs::remove_file(shop(&m).join("new.txt")).unwrap();
    let second = m.create("ran npm test");
    // It may end at once: what it did is not brought until the next round.
    m.engine.make_copies();
    fs::write(shop(&m).join("lines.txt"), "of the first").unwrap();
    m.wait_for(&second.id, Status::Idle);
    assert_eq!(passed(&second), None, "with that, nobody has checked it");
    end(&m, &first, &shop(&m));
}

#[test]
fn an_agent_that_goes_on_in_a_copy_does_not_go_back_to_the_folder_nor_asks_for_it() {
    let m = bench();
    let shop = shop(&m);
    let t = m.create("write a.txt one");
    m.wait_for(&t.id, Status::Idle);
    let first = m.create("waits Done");
    m.wait_for(&first.id, Status::Running);
    let told = || {
        let turn = m.engine.db().last_turn(&t.id).unwrap().unwrap();
        fs::read_to_string(m.dir.join("home/runs").join(turn.id).join("instruction.txt")).unwrap()
    };
    // As it remembers it from before.
    let old = PathBuf::from(&t.folder).join("a.txt").to_string_lossy().replace('\\', "/");
    m.events.lock().unwrap().clear();
    send(&m, &t, &format!("permission cat {old}"));
    let now = m.wait_for(&t.id, Status::Idle);
    assert!(told().starts_with("[You work now in a copy"), "{}", told());
    assert_eq!(asked(&now)["summary"], "Could not", "it was told to look in its copy");
    let has_asked = |e: &Event| matches!(e, Event::Notice(n) if n.status == Status::Permission);
    assert!(!m.events.lock().unwrap().iter().any(has_asked), "nobody was asked");
    let all = m.engine.conversation(&t.id).unwrap();
    assert!(!all.iter().any(|x| x.verb == Some(Verb::Run)), "nor told of it");
    end(&m, &first, &shop);
    send(&m, &t, "write b.txt two");
    m.wait_for(&t.id, Status::Idle);
    assert!(told().starts_with("[You work again in the folder"), "{}", told());
    let last = all_asked(&m, &t).pop().unwrap();
    assert_eq!((last.as_str(), read(&shop, "b.txt").as_str()), ("write b.txt two", "two"));
}

#[test]
fn one_that_is_only_beginning_keeps_its_copy() {
    let (m, first) = busy();
    let second = m.create("waits Done");
    // Each one in its thread, as in the app.
    std::thread::scope(|s| {
        let making = s.spawn(|| m.engine.make_copies());
        while !making.is_finished() {
            m.engine.bring_copies();
        }
    });
    m.engine.bring_copies();
    let now = m.engine.db().task(&second.id).unwrap();
    assert_eq!((now.status, copies(&m) > 0), (Status::Running, true));
    assert!(now.folder.contains("copies"), "{}", now.folder);
    let folder = PathBuf::from(&now.folder);
    end(&m, &second, &folder);
    end(&m, &first, &shop(&m));
}

#[test]
fn a_key_that_two_changed_is_not_written_over_while_nobody_put_them_together() {
    let (m, first) = busy();
    let shop = shop(&m);
    fs::write(shop.join(".env"), "KEY=1").unwrap();
    let (second, copy) = in_a_copy(&m, "Done");
    fs::write(shop.join(".env"), "KEY=of the person").unwrap();
    fs::write(copy.join(".env"), "KEY=of the second").unwrap();
    fs::write(copy.join("go"), "").unwrap();
    // Its AI says that it is done, and git leaves no marks in these.
    let left = m.wait_for(&second.id, Status::Stopped);
    assert_eq!(
        (asked(&left)["reason"].as_str(), asked(&left)["detail"].as_str()),
        (Some("clash_left"), Some(".env"))
    );
    assert_eq!(read(&shop, ".env"), "KEY=of the person");
    // One that ends badly has said nothing of them either.
    send(&m, &second, "waits Done");
    m.wait_for(&second.id, Status::Running);
    m.engine.stop(&second.id).unwrap();
    m.wait_for(&second.id, Status::Stopped);
    assert_eq!(read(&shop, ".env"), "KEY=of the person");
    end(&m, &first, &shop);
}

#[test]
fn a_new_project_with_its_own_git_comes_too_and_never_over_another() {
    let (m, first) = busy();
    let shop = shop(&m);
    let (second, copy) = in_a_copy(&m, "Done");
    let make = |at: &Path, says: &str| {
        fs::create_dir_all(at.join("web")).unwrap();
        git_in(&at.join("web"), &["init", "-q"]);
        fs::write(at.join("web/app.ts"), says).unwrap();
        git_in(&at.join("web"), &["add", "."]);
        git_in(&at.join("web"), &["commit", "-qm", "app"]);
    };
    make(&copy, "app");
    end(&m, &second, &copy);
    assert_eq!((read(&shop, "web/app.ts").as_str(), copies(&m)), ("app", 0));
    assert_eq!(git_says(&shop.join("web"), &["log", "--format=%s"]), "app");
    // With one of the same name there already, it stays where it is.
    let (third, copy) = in_a_copy(&m, "Done");
    make(&copy, "another");
    fs::write(copy.join("go"), "").unwrap();
    let left = m.wait_for(&third.id, Status::Stopped);
    assert_eq!(asked(&left)["detail"], "web/");
    assert_eq!(
        (read(&shop, "web/app.ts").as_str(), read(&copy, "web/app.ts").as_str()),
        ("app", "another")
    );
    end(&m, &first, &shop);
}

#[test]
fn with_the_project_out_of_reach_what_is_only_in_a_copy_stays() {
    let (m, first) = busy();
    let shop = shop(&m);
    let (second, copy) = in_a_copy(&m, "Done");
    fs::write(shop.join("lines.txt"), LINES.replace("two", "2")).unwrap();
    fs::write(copy.join("lines.txt"), LINES.replace("two", "TWO")).unwrap();
    fs::write(copy.join("stubborn"), "").unwrap();
    fs::write(copy.join("go"), "").unwrap();
    m.wait_for(&second.id, Status::Stopped);
    end(&m, &first, &shop);
    let away = m.dir.join("away");
    fs::rename(&shop, &away).unwrap();
    let again = Prompt { text: "write a.txt one".into(), ..Default::default() };
    assert_eq!(m.engine.send(&second.id, again).unwrap_err().reason, Reason::FolderGone);
    m.engine.make_copies();
    assert!(read(&copy, "lines.txt").contains("TWO"), "it is nowhere else");
    fs::rename(&away, &shop).unwrap();
}

#[test]
fn what_is_recovered_from_a_copy_is_whole_and_only_its_own() {
    let (m, first) = busy();
    let shop = shop(&m);
    fs::write(shop.join(".gitignore"), ".env\nnode_modules/\n.claude/\n").unwrap();
    let (second, copy) = in_a_copy(&m, "Done");
    fs::create_dir_all(copy.join(".claude")).unwrap();
    fs::write(copy.join(".claude/notes.md"), "notes").unwrap();
    fs::write(copy.join("lines.txt"), LINES.replace("two", "TWO")).unwrap();
    fs::write(shop.join("lines.txt"), LINES.replace("two", "2")).unwrap();
    fs::write(copy.join("stubborn"), "").unwrap();
    fs::write(copy.join("go"), "").unwrap();
    // Three turns in that copy, each one with how its files were there.
    m.wait_for(&second.id, Status::Stopped);
    back_to(&m, &second, 0);
    assert_eq!((copies(&m), read(&shop, ".claude/notes.md").as_str()), (0, "nothing"));
    // Now the two fit, and one more line is of somebody else.
    let of_others = LINES.replace("five", "5");
    fs::write(shop.join("lines.txt"), &of_others).unwrap();
    end(&m, &first, &shop);
    recover(&m, &second).unwrap();
    assert_eq!(read(&shop, "lines.txt"), of_others.replace("two", "TWO"));
    assert_eq!(read(&shop, ".claude/notes.md"), "notes");
    back_to(&m, &second, 0);
    assert_eq!(read(&shop, "lines.txt"), of_others);
}

/// What the person asked for, as they wrote it.
fn all_asked(m: &Bench, t: &Task) -> Vec<String> {
    told(m, &t.id).into_iter().filter(|(k, _)| *k == MessageKind::User).map(|(_, x)| x).collect()
}
