//! A Lacrax of its own for each test, with real processes and false AIs. Nothing of it stays.
#![allow(dead_code)]

#[path = "system.rs"]
mod system;

use lacrax_lib::{
    db::{Key, Settings, Status, Task},
    engine::{Engine, Event, Prompt},
};
use rusqlite::Connection;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex},
    thread::sleep,
    time::{Duration, Instant},
};

// Not every file of tests uses what is in there.
#[allow(unused_imports)]
pub(crate) use system::*;

pub(crate) struct TempFolder(pub PathBuf);

impl std::ops::Deref for TempFolder {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        // Windows takes its time to let go, more so in CI. One left alive has them for a minute.
        let removed_dir = (0..200).any(|_| {
            sleep(Duration::from_millis(100));
            fs::remove_dir_all(&self.0).is_ok() || !self.0.exists()
        });
        assert!(
            removed_dir || std::thread::panicking(),
            "the test left {} behind",
            self.0.display()
        );
    }
}

pub(crate) struct Bench {
    pub engine: Engine,
    pub project: String,
    pub events: Arc<Mutex<Vec<Event>>>,
    // Last: the folder is removed once the database is closed.
    pub dir: TempFolder,
}

pub(crate) fn git_in(d: &Path, args: &[&str]) {
    let s = Command::new("git")
        .args(["-c", "user.name=p", "-c", "user.email=p@example.invalid"])
        // A person who signs would be asked for the password of their key
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(d)
        .output()
        .unwrap();
    assert!(s.status.success(), "{}", String::from_utf8_lossy(&s.stderr));
}

pub(crate) fn git_says(d: &Path, args: &[&str]) -> String {
    let s = Command::new("git").args(args).current_dir(d).output().unwrap();
    assert!(s.status.success(), "{}", String::from_utf8_lossy(&s.stderr));
    String::from_utf8_lossy(&s.stdout).trim().to_owned()
}

/// From now on the history does not take this change, as if Lacrax had closed right before it.
pub(crate) fn cut_before(m: &Bench, change: &str) -> Connection {
    let history = Connection::open(m.dir.join("home/lacrax.db")).unwrap();
    let cut = format!("create trigger cut before {change} begin select raise(abort, 'cut'); end");
    history.execute_batch(&cut).unwrap();
    history
}

/// What the person is asked for in it, as the window gets it.
pub(crate) fn asked(t: &Task) -> Value {
    json!(t.decision)
}

pub(crate) fn open_engine(dir: &Path, events: &Arc<Mutex<Vec<Event>>>) -> Engine {
    let e = events.clone();
    // As the app does: the folder of the tests has two names on a Mac.
    let home = lacrax_lib::common::make_home(dir.join("home"));
    Engine::new(home, env!("CARGO_BIN_EXE_lacrax").into(), move |x| e.lock().unwrap().push(x))
        .unwrap()
}

pub(crate) fn bench() -> Bench {
    let dir = std::env::temp_dir().join(format!("lacrax-{}", uuid::Uuid::new_v4()));
    let repo = dir.join("shop");
    fs::create_dir_all(&repo).unwrap();
    git_in(&repo, &["init", "-q"]);
    fs::write(repo.join("README.md"), "# Shop\n").unwrap();
    git_in(&repo, &["add", "."]);
    git_in(&repo, &["commit", "-qm", "start"]);
    let events = Arc::default();
    let engine = open_engine(&dir, &events);
    engine
        .db()
        .set_data(
            Key::Settings,
            &Settings {
                claude: env!("CARGO_BIN_EXE_fake-claude").into(),
                codex: env!("CARGO_BIN_EXE_fake-claude").into(),
                ..Default::default()
            },
        )
        .unwrap();
    let project = engine.add_project(&repo).unwrap().id;
    Bench { engine, project, events, dir: TempFolder(dir) }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let tasks = self.engine.db().tasks().unwrap_or_default();
        for t in tasks {
            let turns = self.engine.db().turns(&t.id).unwrap_or_default();
            turns.iter().for_each(|x| lacrax_lib::ai::stop(x.pid, x.started_at));
        }
        let summing = self.engine.db().open_compactions().unwrap_or_default();
        summing.iter().for_each(|c| lacrax_lib::ai::stop(c.pid, c.started_at));
        let left = self.engine.db().running().unwrap_or_default();
        left.iter().for_each(|r| lacrax_lib::ai::stop(r.pid, r.started_at));
        let checks = self.engine.db().open_check_runs().unwrap_or_default();
        checks.iter().for_each(|r| lacrax_lib::ai::stop(r.pid, r.started_at));
        let asking = self.engine.db().asking_checks().unwrap_or_default();
        let asking = asking.iter().filter_map(|c| c.asking.as_ref());
        asking.for_each(|a| lacrax_lib::ai::stop(a.pid, a.started_at));
    }
}

impl Bench {
    pub(crate) fn create(&self, text: &str) -> Task {
        self.engine
            .create(&self.project, Prompt { text: text.into(), ..Default::default() })
            .unwrap()
    }
    /// One round of each of the threads that the app has.
    pub(crate) fn round(&self) {
        self.engine.tick();
        self.engine.make_copies();
        self.engine.bring_copies();
    }
    pub(crate) fn wait_for(&self, id: &str, e: Status) -> Task {
        let (mut t0, mut last) = (Instant::now(), String::new());
        loop {
            self.round();
            let t = self.engine.db().task(id).unwrap();
            if t.status == e {
                return t;
            }
            // One after another, each of its turns has all the time.
            let turn = self.engine.db().last_turn(id).unwrap().map(|x| x.id).unwrap_or_default();
            if turn != last {
                (t0, last) = (Instant::now(), turn);
            }
            assert!(
                t0.elapsed() < Duration::from_secs(20),
                "expected {e:?}, got {:?}: {}\n{}",
                t.status,
                asked(&t),
                self.told_of(id)
            );
            sleep(Duration::from_millis(50));
        }
    }
    /// All that there is to know of a task that does not end: its agent, and what went wrong.
    fn told_of(&self, id: &str) -> String {
        let log = fs::read_to_string(self.dir.join("home/logs/lacrax.log")).unwrap_or_default();
        let Some(turn) = self.engine.db().last_turn(id).unwrap() else { return log };
        let run = self.dir.join("home/runs").join(&turn.id);
        let said = |file: &str| fs::read_to_string(run.join(file)).unwrap_or_default();
        let is_alive = lacrax_lib::ai::is_alive(turn.pid, turn.started_at);
        let (copy, events) = (&turn.copy, said("events.jsonl"));
        format!("agent {} alive: {is_alive}, in {copy:?}\n{events}\n{log}", turn.pid)
    }
    /// Another project of the person, apart from the first one.
    pub(crate) fn other_project(&self) -> String {
        let repo = self.dir.join("other");
        fs::create_dir_all(&repo).unwrap();
        git_in(&repo, &["init", "-q"]);
        git_in(&repo, &["commit", "-q", "--allow-empty", "-m", "start"]);
        self.engine.add_project(&repo).unwrap().id
    }
    /// Its conversation is open: what it says to the end, the window reads before the watcher.
    pub(crate) fn read_to_the_end(&self, id: &str) {
        let turn = self.engine.db().turns(id).unwrap().pop().unwrap();
        let t0 = Instant::now();
        while lacrax_lib::ai::is_alive(turn.pid, turn.started_at) {
            assert!(t0.elapsed() < Duration::from_secs(20), "it never ended");
            sleep(Duration::from_millis(50));
        }
        self.engine.conversation(id).unwrap();
    }
    pub(crate) fn id(t: &Task) -> String {
        asked(t)["id"].as_str().unwrap().into()
    }
}
