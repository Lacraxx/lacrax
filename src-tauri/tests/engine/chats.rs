//! A chat, the name of a conversation, and deleting one.

use super::*;

#[test]
fn a_chat_needs_no_project_and_waits_for_nobody() {
    let m = bench();
    let ask = |text: &str| Prompt { text: text.into(), ..Default::default() };
    let t = m.engine.create("", ask("tell me")).unwrap();
    let t = m.wait_for(&t.id, Status::Idle);
    assert_eq!((t.project.as_str(), t.files), ("", 0));
    // A folder of its own, out of any repository, and the project of the person as it was.
    let folder = Path::new(&t.folder);
    let chats = lacrax_lib::common::make_home(m.dir.join("home")).join("chats");
    assert!(folder.starts_with(chats) && folder.join("new.txt").exists());
    assert!(!folder.join(".git").exists());
    assert_eq!(git_says(&m.dir.join("shop"), &["branch", "--list", "lacrax/*"]), "");
    let rules = |m: &Bench| {
        let turn = m.engine.db().turns(&t.id).unwrap().pop().unwrap().id;
        fs::read_to_string(m.dir.join("home/runs").join(turn).join("rules.md")).unwrap()
    };
    assert!(rules(&m).contains("conversation with a person") && !rules(&m).contains("worktree"));
    // Nobody sees a project that is not one.
    assert_eq!(m.engine.load_state().unwrap().projects.len(), 1);
    m.engine.settle();
    m.engine.send(&t.id, ask("and more")).unwrap();
    let again = m.wait_for(&t.id, Status::Idle);
    let asked_for = told(&m, &t.id).into_iter().filter(|(kind, _)| *kind == MessageKind::User);
    assert_eq!((again.session, asked_for.count()), (t.session.clone(), 2));
    // What it cannot do on its own does wait, and to leave it alone is only about this chat.
    m.engine.send(&t.id, ask("permission npm test")).unwrap();
    let t = m.wait_for(&t.id, Status::Permission);
    m.engine.answer(&t.id, asked(&t)["id"].as_str().unwrap(), true, None, true).unwrap();
    m.wait_for(&t.id, Status::Idle);
    let of_project = m.create("permission npm test");
    m.wait_for(&of_project.id, Status::Permission);
}

#[test]
fn a_chat_shows_all_that_was_said_in_it() {
    let m = bench();
    let ask = Prompt { text: "ran echo".into(), ..Default::default() };
    let t = m.engine.create("", ask).unwrap();
    let t = m.wait_for(&t.id, Status::Idle);
    // In a task that line goes in its card, and a chat has none.
    let whole = "It works.\n\nCHANGED: The cart keeps its dates.";
    assert_eq!(told(&m, &t.id).last().unwrap().1, whole);
    assert_eq!(asked(&t), json!({"summary": whole}));
}

#[test]
fn a_chat_whose_folder_is_gone_goes_on() {
    let m = bench();
    let t = m.engine.create("", Prompt { text: "tell me".into(), ..Default::default() }).unwrap();
    let t = m.wait_for(&t.id, Status::Idle);
    fs::remove_dir_all(&t.folder).unwrap();
    m.engine.send(&t.id, Prompt { text: "and more".into(), ..Default::default() }).unwrap();
    m.wait_for(&t.id, Status::Idle);
}

#[test]
fn deleting_leaves_nothing_of_a_conversation_and_never_touches_the_project() {
    let m = bench();
    let ask = |text: &str| Prompt { text: text.into(), ..Default::default() };
    let chat = m.engine.create("", ask("slow one")).unwrap();
    m.wait_for(&chat.id, Status::Running);
    assert_eq!(m.engine.delete(&chat.id).unwrap_err().reason, Reason::TaskOpen);
    m.engine.stop(&chat.id).unwrap();
    let done = m.wait_for(&m.create("fix it").id, Status::Idle);
    let runs = || fs::read_dir(m.dir.join("home/runs")).unwrap().count();
    assert_eq!(runs(), 2);
    for t in [&chat, &done] {
        m.engine.delete(&t.id).unwrap();
        assert_eq!(m.engine.db().task(&t.id).unwrap_err().reason, Reason::TaskMissing);
    }
    assert!(!Path::new(&chat.folder).exists() && runs() == 0);
    let repo = m.dir.join("shop");
    assert_eq!(fs::read_to_string(repo.join("new.txt")).unwrap(), "one\ntwo\n");
    assert_eq!(git_says(&repo, &["for-each-ref", "refs/lacrax"]), "");
}

#[test]
fn its_ai_names_a_conversation_once_there_is_a_subject_and_the_person_has_the_last_word() {
    let m = bench();
    let ask = |text: &str| Prompt { text: text.into(), ..Default::default() };
    let title = |id: &str| {
        let t = m.engine.db().task(id).unwrap();
        (t.title, t.is_named)
    };
    let t = m.engine.create("", ask("hello")).unwrap();
    m.engine.name(&t.id);
    assert_eq!(title(&t.id), ("hello".into(), false));
    m.wait_for(&t.id, Status::Idle);
    m.engine.send(&t.id, ask("fix the cart")).unwrap();
    m.engine.name(&t.id);
    assert_eq!(title(&t.id), ("About hello fix the cart".into(), true));
    // The one of the person stays, also if that of its AI comes later.
    m.engine.rename(&t.id, "  My cart\nof today ").unwrap();
    m.engine.name(&t.id);
    assert_eq!(title(&t.id), ("My cart of today".into(), true));
    m.engine.rename(&t.id, "   ").unwrap();
    assert_eq!(title(&t.id).0, "My cart of today");
    // One that names a greeting too: it is asked again once there is something else, and no more.
    let t = m.engine.create("", ask("good morning")).unwrap();
    for (said, name) in [
        ("fix the cart", "good morning"),
        ("and the taxes", "good morning fix the cart"),
        ("that is all", "good morning fix the cart"),
    ] {
        m.engine.name(&t.id);
        assert_eq!(title(&t.id), (name.into(), true));
        m.wait_for(&t.id, Status::Idle);
        m.engine.send(&t.id, ask(said)).unwrap();
    }
    // Work in a project is never a greeting, however short: its title stays.
    let t = m.create("fix the cart");
    m.engine.name(&t.id);
    m.wait_for(&t.id, Status::Idle);
    m.engine.send(&t.id, ask("and the taxes")).unwrap();
    m.engine.name(&t.id);
    assert_eq!(title(&t.id), ("fix the cart".into(), true));
    let t = m.engine.create("", ask("good evening")).unwrap();
    m.engine.name(&t.id);
    m.engine.rename(&t.id, "Of the person").unwrap();
    m.wait_for(&t.id, Status::Idle);
    m.engine.send(&t.id, ask("fix the cart")).unwrap();
    m.engine.name(&t.id);
    assert_eq!(title(&t.id).0, "Of the person");
    // Without an answer, what was asked for is its name.
    fs::write(m.dir.join("home/offline"), "").unwrap();
    let t = m.create("fix it");
    m.engine.name(&t.id);
    assert_eq!(title(&t.id), ("fix it".into(), true));
    let codex = Prompt { ai: Some(Ai::CODEX), ..ask("the cart adds up wrong") };
    let t = m.engine.create("", codex).unwrap();
    m.engine.name(&t.id);
    assert_eq!(title(&t.id), ("About the cart".into(), true));
}
