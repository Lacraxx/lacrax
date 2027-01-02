//! What an AI writes in a box for the person: what it is shown, and that it does nothing else.

use super::*;

/// A task whose person has just gone back to before that message.
fn gone_back(m: &Bench, text: &str) -> Task {
    let t = m.wait_for(&m.create(text).id, Status::Idle);
    let first = m.engine.db().turns(&t.id).unwrap()[0].id.clone();
    m.engine.rewind(&t.id, &first).unwrap();
    t
}

fn propose(m: &Bench, t: &Task) -> Res<Option<Vec<ToAvoid>>> {
    m.engine.propose_to_avoid(&t.id, Ai::CLAUDE, "haiku", "Spanish")
}

fn left(m: &Bench) -> usize {
    fs::read_dir(m.dir.join("home/words")).map_or(0, Iterator::count)
}

#[test]
fn what_to_avoid_comes_from_what_was_put_aside_last() {
    let m = bench();
    let send = |t: &Task, text: &str| {
        m.engine.send(&t.id, Prompt { text: text.into(), ..Default::default() }).unwrap();
        m.wait_for(&t.id, Status::Idle);
    };
    let t = m.wait_for(&m.create("fix it").id, Status::Idle);
    assert_eq!(propose(&m, &t).unwrap_err().reason, Reason::RequestGone);
    send(&t, "ran npm install idb-keyval");
    let second = m.engine.db().turns(&t.id).unwrap()[1].id.clone();
    m.engine.rewind(&t.id, &second).unwrap();
    let avoid = propose(&m, &t).unwrap().unwrap();
    assert_eq!((avoid.len(), avoid[0].without.as_str()), (1, "without it"));
    assert!(avoid[0].did.starts_with("<given name=\"what the person asked for\""), "{avoid:?}");
    // With something else asked for, it is not what the person is about to write any more.
    send(&t, "fix it");
    assert_eq!(propose(&m, &t).unwrap_err().reason, Reason::RequestGone);
}

#[test]
fn what_cannot_be_read_or_does_not_come_says_why() {
    let m = bench();
    for (text, reason) in
        [("fix unclear", Reason::WordsUnclear), ("fix falls", Reason::ProcessClosed)]
    {
        let t = gone_back(&m, text);
        assert_eq!(propose(&m, &t).unwrap_err().reason, reason, "{text}");
        assert_eq!(left(&m), 0);
    }
}

#[test]
fn the_person_does_not_have_to_wait_for_it_and_neither_does_lacrax_to_close() {
    let m = bench();
    let t = gone_back(&m, "fix slowly");
    let wait = || {
        let t0 = Instant::now();
        while left(&m) == 0 {
            assert!(t0.elapsed() < Duration::from_secs(20), "it never began");
            sleep(Duration::from_millis(20));
        }
    };
    for is_leaving in [false, true] {
        std::thread::scope(|s| {
            let asked = s.spawn(|| propose(&m, &t));
            wait();
            if is_leaving {
                m.engine.stop_all();
            } else {
                m.engine.stop_to_avoid(&t.id);
            }
            assert_eq!(asked.join().unwrap().unwrap(), None);
        });
        assert_eq!(left(&m), 0);
    }
    assert_eq!(propose(&m, &t).unwrap_err().reason, Reason::TaskBusy, "closing");
}

#[test]
fn asked_for_again_the_new_one_takes_the_place_of_the_old_one() {
    let m = bench();
    let t = gone_back(&m, "fix slowly");
    std::thread::scope(|s| {
        let first = s.spawn(|| propose(&m, &t));
        let t0 = Instant::now();
        while left(&m) == 0 {
            assert!(t0.elapsed() < Duration::from_secs(20), "it never began");
            sleep(Duration::from_millis(20));
        }
        let second = s.spawn(|| propose(&m, &t));
        assert_eq!(first.join().unwrap().unwrap(), None);
        assert!(t0.elapsed() < Duration::from_secs(20), "the old one went on");
        m.engine.stop_to_avoid(&t.id);
        assert_eq!(second.join().unwrap().unwrap(), None);
    });
    assert_eq!(left(&m), 0);
}

#[test]
fn stopped_before_it_opens_it_never_opens() {
    let m = bench();
    let t = gone_back(&m, "fix slowly");
    // It is there from the first one that opens: only what is inside goes when it ends.
    let opened = m.dir.join("home/words");
    let never_opened = (1..=10).any(|times| {
        let _ = fs::remove_dir_all(&opened);
        std::thread::scope(|s| {
            // It has to read the history before it opens anything, and here it waits for it.
            let history = m.engine.db();
            let asked = s.spawn(|| propose(&m, &t));
            sleep(Duration::from_millis(20 * times));
            m.engine.stop_to_avoid(&t.id);
            drop(history);
            // On a slow computer that stop came before anybody asked for it: again, with more time.
            let t0 = Instant::now();
            while !asked.is_finished() {
                assert!(t0.elapsed() < Duration::from_secs(20), "it went on");
                sleep(Duration::from_millis(10));
                m.engine.stop_to_avoid(&t.id);
            }
            assert_eq!(asked.join().unwrap().unwrap(), None);
        });
        assert_eq!(left(&m), 0);
        !opened.exists()
    });
    assert!(never_opened, "it was opened for nobody, each time");
}

#[test]
fn what_was_left_when_lacrax_failed_is_not_there_when_it_opens() {
    let mut m = bench();
    fs::create_dir_all(m.dir.join("home/words/old")).unwrap();
    fs::write(m.dir.join("home/words/old/instruction.txt"), "the changes").unwrap();
    m.engine = open_engine(&m.dir, &m.events);
    assert_eq!(left(&m), 0);
}
