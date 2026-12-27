//! What the person has seen of the changes of a task, and what they say of its lines.

use super::*;
use lacrax_lib::engine::{Delivery, PlacedComment};

const NEW: &str = "new.txt";

fn finished(m: &Bench) -> Task {
    m.wait_for(&m.create("fix it").id, Status::Review)
}

fn comments(m: &Bench, t: &Task) -> Vec<PlacedComment> {
    m.engine.review(&t.id).unwrap().comments
}

/// How each one is told: what it says, whether it went, and where its line is.
fn placed(m: &Bench, t: &Task) -> Vec<(String, Delivery, Option<u32>, bool)> {
    let one = |c: PlacedComment| (c.comment.words, c.delivery, c.now, c.is_changed);
    comments(m, t).into_iter().map(one).collect()
}

fn unsent(m: &Bench, t: &Task) -> Vec<String> {
    let all = m.engine.db().comments(&t.id).unwrap();
    all.into_iter().map(|c| c.id).collect()
}

fn with_comments(m: &Bench, t: &Task, text: &str) -> Prompt {
    Prompt { text: text.into(), comments: unsent(m, t), ..Default::default() }
}

fn write(t: &Task, path: &str, text: &str) {
    fs::write(Path::new(&t.folder).join(path), text).unwrap();
}

fn version(m: &Bench, t: &Task, path: &str) -> String {
    let all = m.engine.work(&t.id, |work, base| work.named_changes(base)).unwrap();
    all.into_iter().find(|c| c.path == path).unwrap().version
}

#[test]
fn a_file_is_seen_only_as_the_person_saw_it() {
    let m = bench();
    let t = finished(&m);
    let seen = version(&m, &t, NEW);
    m.engine.see_file(&t.id, NEW, &seen, true).unwrap();
    write(&t, NEW, "one\ntwo\nthree\n");
    let all = m.engine.review(&t.id).unwrap().seen;
    assert_eq!((all.len(), all[0].path.as_str()), (1, NEW));
    assert!(all[0].version == seen && version(&m, &t, NEW) != seen);
    write(&t, NEW, "one\ntwo\n");
    assert_eq!(version(&m, &t, NEW), seen, "it is again as they saw it");
    // Once it is closed and its copy is gone, it is still the same file.
    m.engine.close(&t.id, true).unwrap();
    m.engine.release_copies();
    assert_eq!(version(&m, &t, NEW), seen);
    m.engine.see_file(&t.id, NEW, &seen, false).unwrap();
    assert!(m.engine.review(&t.id).unwrap().seen.is_empty());
}

#[test]
fn comments_go_alone_as_a_message_and_then_say_what_became_of_their_lines() {
    let m = bench();
    let t = finished(&m);
    m.engine.comment(&t.id, NEW, 1, "one", "Say it in capitals").unwrap();
    m.engine.comment(&t.id, NEW, 2, "two", " And this one goes ").unwrap();
    let kept = [
        ("Say it in capitals".to_owned(), Delivery::Unsent, Some(1), false),
        ("And this one goes".to_owned(), Delivery::Unsent, Some(2), false),
    ];
    assert_eq!(placed(&m, &t), kept);
    let nothing = m.engine.send(&t.id, Prompt::default()).unwrap_err();
    assert_eq!(nothing.reason, Reason::PromptEmpty, "those that are not chosen do not go");

    // Something above moves them, and its agent is told where they are now.
    write(&t, NEW, "zero\none\ntwo\n");
    m.engine.send(&t.id, with_comments(&m, &t, "")).unwrap();
    let t = m.wait_for(&t.id, Status::Review);
    let all = m.engine.conversation(&t.id).unwrap();
    let asked = &all[2];
    assert_eq!((asked.kind, asked.text.as_str(), asked.comments.len()), (MessageKind::User, "", 2));
    assert!(all[3].text.contains("- new.txt, line 2: `one`\n  Say it in capitals"), "{all:?}");
    assert!(all[3].text.contains("- new.txt, line 3: `two`\n  And this one goes"), "{all:?}");
    assert!(unsent(&m, &t).is_empty());

    write(&t, NEW, "ONE\n");
    let now = placed(&m, &t);
    assert!(now.iter().all(|c| c.1 == Delivery::Sent && c.3), "{now:?}");
    assert!(comments(&m, &t)[0].sent_at > 0);
    fs::remove_file(Path::new(&t.folder).join(NEW)).unwrap();
    assert!(placed(&m, &t).iter().all(|c| c.2.is_none()));
    // With another message in between they are still the last ones, and new ones take their place.
    m.engine.send(&t.id, Prompt { text: "fix it".into(), ..Default::default() }).unwrap();
    let t = m.wait_for(&t.id, Status::Review);
    assert_eq!(comments(&m, &t).len(), 2);
    m.engine.comment(&t.id, "README.md", 1, "# Changed", "Not this").unwrap();
    m.engine.send(&t.id, with_comments(&m, &t, "fix it again")).unwrap();
    let t = m.wait_for(&t.id, Status::Review);
    assert_eq!(placed(&m, &t), [("Not this".to_owned(), Delivery::Sent, Some(1), false)]);
}

#[test]
fn a_comment_goes_to_the_line_that_the_person_saw() {
    let m = bench();
    let t = finished(&m);
    // Its agent wrote above it while the person was writing.
    write(&t, NEW, "zero\nand more\none\ntwo\n");
    m.engine.comment(&t.id, NEW, 1, "one", "This").unwrap();
    assert_eq!(comments(&m, &t)[0].comment.line, 3);
    let gone = m.engine.comment(&t.id, NEW, 1, "not there", "This").unwrap_err();
    assert_eq!(gone.reason, Reason::LineGone);
    assert_eq!(
        m.engine.comment(&t.id, NEW, 1, "one", "  ").unwrap_err().reason,
        Reason::PromptEmpty
    );
    assert!(m.engine.comment(&t.id, "../shop/README.md/..", 1, "# Shop", "x").is_err());

    let id = &unsent(&m, &t)[0];
    m.engine.rewrite_comment(&t.id, id, "Better this").unwrap();
    assert_eq!(comments(&m, &t)[0].comment.words, "Better this");
    m.engine.forget_comments(&t.id, std::slice::from_ref(id)).unwrap();
    assert!(comments(&m, &t).is_empty());
    let late = m.engine.rewrite_comment(&t.id, id, "Again").unwrap_err();
    assert_eq!(late.reason, Reason::RequestGone);
}

#[test]
fn the_keys_of_the_person_are_not_kept_with_a_comment() {
    let m = bench();
    let repo = m.dir.join("shop");
    fill(&repo, &[(".gitignore", ".env\n")], &[(".env", "KEY=1\n")]);
    let t = finished(&m);
    // Its agent stops ignoring them, and there they are among the changes.
    write(&t, ".gitignore", "");
    assert!(!version(&m, &t, ".env").is_empty());
    let refused = m.engine.comment(&t.id, ".env", 1, "KEY=1", "Why?").unwrap_err();
    assert_eq!(refused.reason, Reason::KeysNotKept);
    let kept = git_says(&repo, &["for-each-ref", "--format=%(objecttype)", "refs/lacrax"]);
    assert!(!kept.contains("blob") && comments(&m, &t).is_empty());
}

#[test]
fn a_closed_task_is_picked_up_again_with_a_comment() {
    let m = bench();
    let t = finished(&m);
    m.engine.close(&t.id, true).unwrap();
    m.engine.release_copies();
    m.engine.comment(&t.id, NEW, 2, "two", "Better three").unwrap();
    assert_eq!(placed(&m, &t), [("Better three".to_owned(), Delivery::Unsent, Some(2), false)]);
    m.engine.send(&t.id, with_comments(&m, &t, "")).unwrap();
    m.wait_for(&t.id, Status::Review);
    assert!(told(&m, &t.id).last().unwrap().1.contains("line 2: `two`"));
}

#[test]
fn going_back_leaves_its_comments_to_be_sent_again() {
    let m = bench();
    let t = finished(&m);
    m.engine.comment(&t.id, NEW, 1, "one", "In capitals").unwrap();
    m.engine.send(&t.id, with_comments(&m, &t, "")).unwrap();
    m.wait_for(&t.id, Status::Review);
    let back = |n: usize| {
        let turn = m.engine.db().turns(&t.id).unwrap()[n].id.clone();
        m.engine.rewind(&t.id, &turn).unwrap();
    };
    let recover = || {
        let all = m.engine.conversation(&t.id).unwrap();
        let aside = all.into_iter().find_map(|x| x.aside).unwrap();
        // What was put aside still says it.
        assert_eq!(aside.messages[0].comments[0].words, "In capitals");
        m.engine.recover(&t.id, &aside.id).unwrap();
    };
    back(1);
    let waits = ("In capitals".to_owned(), Delivery::Unsent, Some(1), false);
    assert_eq!(placed(&m, &t), [waits]);
    recover();
    let sent = ("In capitals".to_owned(), Delivery::Sent, Some(1), false);
    assert_eq!(placed(&m, &t), std::slice::from_ref(&sent), "nobody means to send it twice");
    // Said in another way since then, it is another comment.
    back(1);
    m.engine.rewrite_comment(&t.id, &unsent(&m, &t)[0], "In small letters").unwrap();
    recover();
    let other = ("In small letters".to_owned(), Delivery::Unsent, Some(1), false);
    assert_eq!(placed(&m, &t), [other, sent]);
}

#[test]
fn a_task_takes_its_comments_away_with_it() {
    let m = bench();
    let t = finished(&m);
    let repo = m.dir.join("shop");
    m.engine.comment(&t.id, NEW, 1, "one", "This").unwrap();
    m.engine.see_file(&t.id, NEW, "a", true).unwrap();
    let kept = || git_says(&repo, &["for-each-ref", "--format=%(objecttype)", "refs/lacrax"]);
    assert!(kept().contains("blob"), "git would clean up the file that it is about");
    m.engine.close(&t.id, true).unwrap();
    m.engine.delete(&t.id).unwrap();
    assert_eq!(kept(), "");
    let db = m.engine.db();
    assert!(db.comments(&t.id).unwrap().is_empty() && db.seen_files(&t.id).unwrap().is_empty());
}
