//! What an AI writes in a box for the person: what it is shown, and that it does nothing else.

use super::*;

/// The last thing that it reads when there is nothing to tell of the checks.
const UNCHECKED: &str = "not even that there are none or that nobody ran them.";

/// Closed, with its work in its branch.
fn closed(m: &Bench, text: &str) -> Task {
    let t = m.wait_for(&m.create(text).id, Status::Review);
    m.engine.close(&t.id, true).unwrap();
    m.engine.db().task(&t.id).unwrap()
}

fn propose(m: &Bench, t: &Task, what: WordsFor) -> Res<Option<Words>> {
    m.engine.propose_words(&t.id, what, Ai::Claude, "haiku", "Spanish")
}

/// The fake one gives back, as the text, all that it was shown.
fn shown(m: &Bench, t: &Task) -> String {
    propose(m, t, WordsFor::Pull).unwrap().unwrap().text
}

fn left(m: &Bench) -> usize {
    fs::read_dir(m.dir.join("home/words")).map_or(0, Iterator::count)
}

#[test]
fn the_message_of_a_commit_is_written_as_the_project_does_and_nobody_makes_it() {
    let m = bench();
    let repo = m.dir.join("shop");
    let told = "# Shop\n\nWith SQLite behind.\n\n- Each commit begins with its kind: `[Fix]: ...`";
    fill(&repo, &[("AGENTS.md", told)], &[]);
    let t = closed(&m, "fix it");
    let into = git_says(&repo, &["symbolic-ref", "--short", "HEAD"]);
    m.engine.merge(&t.id, &into).unwrap();
    let before = [&["status", "--porcelain"][..], &["log", "--format=%H"]];
    let before = before.map(|args| git_says(&repo, args));
    let words = propose(&m, &t, WordsFor::Commit).unwrap().unwrap();
    // In one line, whatever it said.
    assert_eq!(words.title, "[Fix]: Keep the dates");
    let after = [&["status", "--porcelain"][..], &["log", "--format=%H"]];
    assert_eq!(after.map(|args| git_says(&repo, args)), before);
    assert_eq!(left(&m), 0, "what it was shown does not stay");
    let all = shown(&m, &t);
    for part in ["fix it", "Got: fix it", "new new.txt +", "begins with its kind", "\nmore\nstart"]
    {
        assert!(all.contains(part), "{part:?} is not in {all}");
    }
    assert!(!all.contains("SQLite"), "the rest of its instructions says nothing of a commit");
}

#[test]
fn it_never_sees_the_keys_of_the_person() {
    let m = bench();
    let repo = m.dir.join("shop");
    let files = [(".gitignore", ".env\n"), (".env.example", "KEY=\n")];
    fill(&repo, &files, &[(".env", "KEY=SECRET")]);
    let t = m.wait_for(&m.create("fix it").id, Status::Review);
    // Its agent put them there against what the project says, and changed the example too.
    let copy = Path::new(&t.folder);
    fs::write(copy.join(".env"), "KEY=SECRET").unwrap();
    fs::write(copy.join(".env.example"), "KEY=SECRET").unwrap();
    // As a pattern, its name is also the one of the keys.
    fs::write(copy.join(".en[v]"), "nothing").unwrap();
    git_in(copy, &["add", "--force", ".env"]);
    git_in(copy, &["commit", "-qm", "keys"]);
    m.engine.close(&t.id, true).unwrap();
    let all = shown(&m, &t);
    assert!(!all.contains("SECRET"), "{all}");
    assert!(!all.contains(" .env ") && all.contains(" .env.example "), "{all}");
    assert!(all.contains("new.txt") && all.contains("+nothing"), "{all}");
}

#[test]
fn a_pull_request_tells_only_the_checks_of_these_very_files() {
    let m = bench();
    let check = |name: &str, command: &str| Check {
        name: name.into(),
        command: command.into(),
        when: When::Asked,
        ..Default::default()
    };
    let list = vec![check("Tests", "echo good"), check("Whole", "echo whole")];
    m.engine.save_checks(&m.project, list).unwrap();
    let t = m.wait_for(&m.create("fix it").id, Status::Review);
    let checked = |commands: &[String]| {
        m.engine.check_task(&t.id, commands).unwrap();
        let t0 = Instant::now();
        while !m.engine.db().open_check_runs().unwrap().is_empty() {
            assert!(t0.elapsed() < Duration::from_secs(20), "it never ended");
            m.engine.watch_checks();
            sleep(Duration::from_millis(30));
        }
    };
    checked(&["echo whole".into()]);
    // Another thing is there now: what was checked before is not this.
    fs::write(Path::new(&t.folder).join("new.txt"), "another thing").unwrap();
    checked(&["echo good".into()]);
    fill(&m.dir.join("shop"), &[(".github/PULL_REQUEST_TEMPLATE.md", "## Why\n")], &[]);
    m.engine.close(&t.id, true).unwrap();
    let all = shown(&m, &t);
    assert!(all.contains("- Tests: passed\n- Whole: nobody ran it"), "{all}");
    assert!(!all.contains(UNCHECKED), "{all}");
    assert!(all.contains("## Why"), "{all}");
    let other = closed(&m, "fix it");
    m.engine.save_checks(&m.project, Vec::new()).unwrap();
    let all = shown(&m, &other);
    assert!(!all.contains("results of the checks") && all.ends_with(UNCHECKED), "{all}");
}

#[test]
fn what_to_avoid_comes_from_what_was_put_aside_last() {
    let m = bench();
    let send = |t: &Task, text: &str| {
        m.engine.send(&t.id, Prompt { text: text.into(), ..Default::default() }).unwrap();
        m.wait_for(&t.id, Status::Review);
    };
    let t = m.wait_for(&m.create("fix it").id, Status::Review);
    assert_eq!(propose(&m, &t, WordsFor::Avoid).unwrap_err().reason, Reason::RequestGone);
    send(&t, "ran npm install idb-keyval");
    let second = m.engine.db().turns(&t.id).unwrap()[1].id.clone();
    m.engine.rewind(&t.id, &second).unwrap();
    let avoid = propose(&m, &t, WordsFor::Avoid).unwrap().unwrap().avoid;
    assert_eq!((avoid.len(), avoid[0].without.as_str()), (1, "without it"));
    assert!(avoid[0].did.starts_with("<given name=\"what the person asked for\""), "{avoid:?}");
    // With something else asked for, it is not what the person is about to write any more.
    send(&t, "fix it");
    assert_eq!(propose(&m, &t, WordsFor::Avoid).unwrap_err().reason, Reason::RequestGone);
}

#[test]
fn what_cannot_be_read_or_does_not_come_says_why() {
    let m = bench();
    for (text, reason) in
        [("fix unclear", Reason::WordsUnclear), ("fix falls", Reason::ProcessClosed)]
    {
        let t = closed(&m, text);
        assert_eq!(propose(&m, &t, WordsFor::Commit).unwrap_err().reason, reason, "{text}");
        assert_eq!(left(&m), 0);
    }
    let open = m.wait_for(&m.create("fix it").id, Status::Review);
    assert_eq!(propose(&m, &open, WordsFor::Pull).unwrap_err().reason, Reason::TaskOpen);
}

#[test]
fn the_person_does_not_have_to_wait_for_it_and_neither_does_lacrax_to_close() {
    let m = bench();
    let t = closed(&m, "fix slowly");
    let wait = || {
        let t0 = Instant::now();
        while left(&m) == 0 {
            assert!(t0.elapsed() < Duration::from_secs(20), "it never began");
            sleep(Duration::from_millis(20));
        }
    };
    for is_leaving in [false, true] {
        std::thread::scope(|s| {
            let asked = s.spawn(|| propose(&m, &t, WordsFor::Commit));
            wait();
            if is_leaving {
                m.engine.stop_all();
            } else {
                m.engine.stop_words(&t.id, WordsFor::Commit);
            }
            assert_eq!(asked.join().unwrap().unwrap(), None);
        });
        assert_eq!(left(&m), 0);
    }
    assert_eq!(propose(&m, &t, WordsFor::Commit).unwrap_err().reason, Reason::TaskBusy, "closing");
}

#[test]
fn asked_for_again_the_new_one_takes_the_place_of_the_old_one() {
    let m = bench();
    let t = closed(&m, "fix slowly");
    std::thread::scope(|s| {
        let first = s.spawn(|| propose(&m, &t, WordsFor::Commit));
        let t0 = Instant::now();
        while left(&m) == 0 {
            assert!(t0.elapsed() < Duration::from_secs(20), "it never began");
            sleep(Duration::from_millis(20));
        }
        let second = s.spawn(|| propose(&m, &t, WordsFor::Commit));
        assert_eq!(first.join().unwrap().unwrap(), None);
        assert!(t0.elapsed() < Duration::from_secs(20), "the old one went on");
        m.engine.stop_words(&t.id, WordsFor::Commit);
        assert_eq!(second.join().unwrap().unwrap(), None);
    });
    assert_eq!(left(&m), 0);
}

#[test]
fn stopped_before_it_opens_it_never_opens() {
    let m = bench();
    let t = closed(&m, "fix slowly");
    std::thread::scope(|s| {
        let asked = s.spawn(|| propose(&m, &t, WordsFor::Commit));
        // Again and again: the first ones come before there is any process to stop.
        let t0 = Instant::now();
        while !asked.is_finished() {
            assert!(t0.elapsed() < Duration::from_secs(20), "it went on");
            m.engine.stop_words(&t.id, WordsFor::Commit);
            assert_eq!(left(&m), 0, "it was opened for nobody");
        }
        assert_eq!(asked.join().unwrap().unwrap(), None);
    });
    assert_eq!(left(&m), 0);
}

#[test]
fn what_was_left_when_lacrax_failed_is_not_there_when_it_opens() {
    let mut m = bench();
    fs::create_dir_all(m.dir.join("home/words/old")).unwrap();
    fs::write(m.dir.join("home/words/old/instruction.txt"), "the changes").unwrap();
    m.engine = open_engine(&m.dir, &m.events);
    assert_eq!(left(&m), 0);
}
