//! A project that the person takes out of Lacrax, and brings back.

use super::*;

#[test]
fn a_project_that_goes_leaves_all_in_its_place_and_comes_back_asking_again() {
    let m = bench();
    let repo = m.dir.join("shop");
    let ask = |text: &str| Prompt { text: text.into(), ..Default::default() };
    let chat = m.engine.create("", ask("hello")).unwrap();
    m.wait_for(&chat.id, Status::Idle);
    let history = rusqlite::Connection::open(m.dir.join("home/lacrax.db")).unwrap();
    history.execute("insert into allowed values (?1, 'npm test')", [&m.project]).unwrap();
    let t = m.create("permission npm test");
    m.wait_for(&t.id, Status::Review);
    m.engine.save_task(&m.project, &ask("Write the news")).unwrap();
    m.engine.rename_project(&m.project, " My\nshop ").unwrap();
    m.engine.rename_project(&m.project, "  ").unwrap();
    // Its work is not in its branch yet.
    assert_eq!(m.engine.remove_project(&m.project).unwrap_err().reason, Reason::ProjectInUse);
    assert_eq!(m.engine.load_state().unwrap().allowed.len(), 1);
    m.engine.close(&t.id, true).unwrap();
    m.engine.remove_project(&m.project).unwrap();
    let s = m.engine.load_state().unwrap();
    assert_eq!((s.projects.len(), s.saved.len(), s.allowed.len()), (0, 0, 0));
    let [only] = &s.tasks[..] else { panic!("{:?}", s.tasks) };
    assert_eq!(only.id, chat.id, "a chat is of no project");
    // Nothing of it works where nobody would see it.
    for gone in [
        m.engine.create(&m.project, ask("fix it")).map(drop),
        m.engine.send(&t.id, ask("and more")),
        m.engine.remove_project(&m.project),
        m.engine.rename_project(&m.project, "Shop"),
        m.engine.remove_project(""),
    ] {
        assert_eq!(gone.unwrap_err().reason, Reason::ProjectMissing);
    }
    // Its copy was still there, and goes as any other. Its folder and its branches are untouched.
    m.engine.release_copies();
    assert!(!Path::new(&t.folder).exists() && repo.join("README.md").exists());
    assert!(!git_says(&repo, &["branch", "--list", &t.branch]).is_empty());
    let back = m.engine.add_project(&repo).unwrap();
    assert_eq!((&back.id, back.name.as_str()), (&m.project, "My shop"));
    let s = m.engine.load_state().unwrap();
    assert_eq!((s.projects.len(), s.tasks.len(), s.saved.len()), (1, 2, 1));
    let again = m.create("permission npm test");
    m.wait_for(&again.id, Status::Permission);
}

#[test]
fn a_project_never_goes_with_a_task_that_is_just_beginning() {
    let m = bench();
    for wait in [0, 60, 120, 180, 240] {
        let (task, gone) = std::thread::scope(|s| {
            let task = s.spawn(|| {
                m.engine.create(&m.project, Prompt { text: "fix it".into(), ..Default::default() })
            });
            sleep(Duration::from_millis(wait));
            let gone = m.engine.remove_project(&m.project);
            (task.join().unwrap(), gone)
        });
        assert!(task.is_ok() != gone.is_ok(), "after {wait} ms: {task:?}, {gone:?}");
        if let Ok(t) = task {
            m.wait_for(&t.id, Status::Review);
            m.engine.close(&t.id, true).unwrap();
        }
        m.engine.add_project(&m.dir.join("shop")).unwrap();
    }
}

#[test]
fn the_files_of_a_project_are_those_that_a_new_task_finds() {
    let m = bench();
    let repo = m.dir.join("shop");
    fill(&repo, &[("src/año nuevo.ts", "one")], &[("not-yet.ts", "two")]);
    fs::remove_file(repo.join("README.md")).unwrap();
    let files = m.engine.project_files(&m.project).unwrap();
    assert_eq!(files, ["README.md", "src/año nuevo.ts"]);
    let t = m.create("fix it");
    m.wait_for(&t.id, Status::Review);
    let mut found = m.engine.work(&t.id, |work, _| work.files()).unwrap();
    found.retain(|path| path != "new.txt");
    assert_eq!(found, files, "what it makes is apart");
    assert_eq!(m.engine.project_files("").unwrap_err().reason, Reason::ProjectMissing);
}
