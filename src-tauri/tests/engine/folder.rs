//! A task in the folder of the person: what of it is its own, and what is never touched.

use super::{
    rewind::{after, back_to, send},
    *,
};

fn read(m: &Bench, file: &str) -> String {
    fs::read_to_string(m.dir.join("shop").join(file)).unwrap_or_else(|_| "nothing".into())
}

fn write(m: &Bench, file: &str, text: &str) {
    fs::write(m.dir.join("shop").join(file), text).unwrap();
}

/// The files that the window shows as the work of a task.
fn work(m: &Bench, t: &Task) -> Vec<String> {
    let all = m.engine.work(&t.id, |work, own| work.named_changes(own)).unwrap();
    all.into_iter().map(|c| c.path).collect()
}

fn status(m: &Bench, t: &Task) -> Status {
    m.engine.db().task(&t.id).unwrap().status
}

#[test]
fn nothing_out_of_the_folder_of_lacrax_is_ever_taken_away() {
    let m = bench();
    let shop = m.dir.join("shop");
    let is_whole = || shop.join("README.md").exists() && shop.join(".git/HEAD").exists();
    let t = after(&m, &["write a.txt one"]);
    m.engine.delete(&t.id).unwrap();
    m.engine.settle();
    assert!(is_whole() && read(&m, "a.txt") == "one");
    // Nor whatever the history says of where a chat is.
    let chat = Prompt { text: "hello".into(), ..Default::default() };
    let chat = m.engine.create("", chat).unwrap();
    m.wait_for(&chat.id, Status::Idle);
    let history = rusqlite::Connection::open(m.dir.join("home/lacrax.db")).unwrap();
    history.execute("update tasks set folder = ?1", [shop.to_string_lossy()]).unwrap();
    m.engine.delete(&chat.id).unwrap();
    m.engine.settle();
    assert!(is_whole(), "the project of the person is gone");
}

#[test]
fn it_works_in_the_folder_of_the_person_and_only_what_it_did_is_its_own() {
    let m = bench();
    let shop = m.dir.join("shop");
    write(&m, "notes.md", "mine");
    fs::write(shop.join("half.ts"), "halfway").unwrap();
    git_in(&shop, &["add", "half.ts"]);
    let head = || git_says(&shop, &["log", "--all", "--format=%s"]);
    let t = m.create("later npm test");
    m.wait_for(&t.id, Status::Running);
    // The person goes on with theirs meanwhile.
    write(&m, "notes.md", "mine, and more");
    fs::write(shop.join("go"), "").unwrap();
    let asks = m.wait_for(&t.id, Status::Permission);
    m.engine.answer(&t.id, &Bench::id(&asks), false, None, false).unwrap();
    m.wait_for(&t.id, Status::Idle);
    send(&m, &t, "write a.txt one");
    let t = m.wait_for(&t.id, Status::Idle);
    assert_eq!((t.files, work(&m, &t)), (1, vec!["a.txt".into()]));
    assert_eq!(Path::new(&t.folder).canonicalize().unwrap(), shop.canonicalize().unwrap());
    // With Lacrax closed or open, what they write is not of its agent.
    write(&m, "notes.md", "mine, and even more");
    assert_eq!(work(&m, &t), ["a.txt"]);
    let left = git_says(&shop, &["status", "--porcelain", "--", "half.ts"]);
    assert_eq!((left.as_str(), head().as_str()), ("A  half.ts", "start"), "it commits nothing");
}

#[test]
fn going_back_leaves_what_is_of_the_person_as_it_is() {
    let m = bench();
    let shop = m.dir.join("shop");
    write(&m, "notes.md", "mine");
    let t = after(&m, &["write a.txt one", "write README.md two"]);
    write(&m, "notes.md", "mine, and more");
    write(&m, "todo.md", "mine");
    git_in(&shop, &["add", "notes.md", "README.md"]);
    back_to(&m, &t, 0);
    assert_eq!((read(&m, "a.txt"), read(&m, "README.md").trim()), ("nothing".into(), "# Shop"));
    assert_eq!(
        (read(&m, "notes.md"), read(&m, "todo.md")),
        ("mine, and more".into(), "mine".into())
    );
    let left = git_says(&shop, &["status", "--porcelain"]);
    assert_eq!(left, "A  notes.md\n?? todo.md", "theirs is still ready for a commit");
}

#[test]
fn in_the_same_folder_they_work_one_after_another() {
    let m = bench();
    let first = m.create("later npm test");
    m.wait_for(&first.id, Status::Running);
    let second = m.create("write b.txt second");
    let third = m.create("write c.txt third");
    // In another project nobody has to wait.
    let apart = Prompt { text: "write b.txt apart".into(), ..Default::default() };
    let apart = m.engine.create(&m.other_project(), apart).unwrap();
    m.wait_for(&apart.id, Status::Idle);
    assert_eq!(
        [&first, &second, &third].map(|t| status(&m, t)),
        [Status::Running, Status::Queued, Status::Queued,]
    );
    fs::write(m.dir.join("shop/go"), "").unwrap();
    // While it waits for the person, the folder is still its own.
    let asks = m.wait_for(&first.id, Status::Permission);
    assert_eq!(status(&m, &second), Status::Queued);
    write(&m, "a.txt", "of the first");
    m.engine.answer(&first.id, &Bench::id(&asks), true, None, false).unwrap();
    for t in [&first, &second, &third] {
        m.wait_for(&t.id, Status::Idle);
    }
    assert_eq!((read(&m, "b.txt"), read(&m, "c.txt")), ("second".into(), "third".into()));
    assert_eq!(work(&m, &second), ["b.txt"]);
    // It began from what the first one had left, and going back leaves it there.
    back_to(&m, &second, 0);
    assert_eq!((read(&m, "a.txt"), read(&m, "b.txt")), ("of the first".into(), "nothing".into()));
    assert_eq!(read(&m, "c.txt"), "third");
}

#[test]
fn the_files_do_not_move_under_an_agent_at_work() {
    let m = bench();
    let t = after(&m, &["write a.txt one"]);
    let busy = m.create("slow one");
    m.wait_for(&busy.id, Status::Running);
    let first = m.engine.db().turns(&t.id).unwrap()[0].id.clone();
    let e = [m.engine.check_rewind(&t.id, &first).err(), m.engine.rewind(&t.id, &first).err()];
    for e in e.map(Option::unwrap) {
        assert_eq!((e.reason, e.detail.as_str()), (Reason::FolderBusy, "slow one"));
    }
    assert_eq!(read(&m, "a.txt"), "one");
    m.engine.stop(&busy.id).unwrap();
    back_to(&m, &t, 0);
    assert_eq!(read(&m, "a.txt"), "nothing");
}

#[test]
fn what_worked_in_a_copy_that_is_gone_goes_on_in_its_project() {
    let m = bench();
    let t = after(&m, &["write a.txt one"]);
    let history = rusqlite::Connection::open(m.dir.join("home/lacrax.db")).unwrap();
    let gone = m.dir.join("home/worktrees/x").to_string_lossy().into_owned();
    history.execute("update tasks set folder = ?1", [&gone]).unwrap();
    history.execute("update turns set point = '', own = '[]'", []).unwrap();
    send(&m, &t, "write b.txt two");
    let now = m.wait_for(&t.id, Status::Idle);
    assert_eq!((now.folder == t.folder, read(&m, "b.txt")), (true, "two".into()));
    assert_eq!(work(&m, &t), ["b.txt"]);
}

#[test]
fn the_keys_of_the_person_are_asked_for_also_by_who_works_alone() {
    let m = bench();
    fill(&m.dir.join("shop"), &[(".gitignore", ".env\n")], &[(".env", "KEY=1")]);
    let alone = |text: &str| {
        let p = Prompt { text: text.into(), permissions: "auto".into(), ..Default::default() };
        m.engine.create(&m.project, p).unwrap()
    };
    let t = alone("permission echo KEY=2 > .env");
    let asks = m.wait_for(&t.id, Status::Permission);
    assert_eq!(asked(&asks)["code"], "echo KEY=2 > .env");
    m.engine.answer(&t.id, &Bench::id(&asks), false, None, false).unwrap();
    m.wait_for(&t.id, Status::Idle);
    let t = alone("permission node -e process.env.PORT");
    m.wait_for(&t.id, Status::Idle);
    let turn = m.engine.db().last_turn(&t.id).unwrap().unwrap();
    let settings = m.dir.join("home/runs").join(turn.id).join("settings.json");
    let settings = fs::read_to_string(settings).unwrap();
    assert!(settings.contains("/shop/.env)") && settings.contains("Edit(//"), "{settings}");
}
