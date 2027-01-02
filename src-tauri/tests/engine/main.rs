//! End-to-end runs with real processes and a fake Claude.
#![cfg(feature = "test-support")]

#[path = "../support/bench.rs"]
mod bench;

mod accounts;
mod chats;
mod checks;
mod compact;
mod copies;
mod folder;
mod github;
mod halfway;
mod handover;
mod left;
mod projects;
mod review;
mod rewind;
mod several;
mod tasks;
mod voice;
mod words;

use bench::*;
use lacrax_lib::{
    ai::{
        Ai, AiKind, Chore, Context, ContextKind, Message, MessageKind, Profile, TodoState, Verb,
        permissions::Denier,
    },
    common::{Reason, Res},
    db::{Arrival, Check, Key, Settings, Status, StepState, Task, When},
    engine::{CheckRow, Engine, Event, ImageAttachment, Prompt, TaskChecks, ToAvoid, look_at},
    git::{Now, Work},
    github::{Connection, Github},
};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Barrier, mpsc},
    thread::sleep,
    time::{Duration, Instant, SystemTime},
};

/// Commits some files in the person's repo, and leaves others without committing.
fn fill(repo: &Path, committed: &[(&str, &str)], left: &[(&str, &str)]) {
    let put = |files: &[(&str, &str)]| {
        for (path, text) in files {
            fs::create_dir_all(repo.join(path).parent().unwrap()).unwrap();
            fs::write(repo.join(path), text).unwrap();
        }
    };
    put(committed);
    git_in(repo, &["add", "."]);
    git_in(repo, &["commit", "-qm", "more"]);
    put(left);
}

/// What was said in a task, as it is read: who says it and what.
fn told(m: &Bench, id: &str) -> Vec<(MessageKind, String)> {
    m.engine.conversation(id).unwrap().into_iter().map(|x| (x.kind, x.text)).collect()
}

/// How many of eight at the same time were accepted.
fn at_once(f: impl Fn() -> bool + Sync) -> usize {
    let start = Barrier::new(8);
    std::thread::scope(|s| {
        let all: Vec<_> = (0..8)
            .map(|_| {
                s.spawn(|| {
                    start.wait();
                    f()
                })
            })
            .collect();
        all.into_iter().map(|h| h.join().unwrap()).filter(|ok| *ok).count()
    })
}
