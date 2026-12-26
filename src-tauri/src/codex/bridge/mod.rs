//! `lacrax codex <run>`: stays with a turn of Codex, which leaves without acting if it dies.

mod job;
mod midway;
mod requests;
mod start;

use super::{server::Server, servers};
use crate::{
    ai::Run,
    common::{Problem, Reason, Res},
};
pub(super) use job::Job;
use midway::Midway;
use requests::Turn;
use serde_json::{Map, Value, json};
use start::{input, open_thread, start_turn};
use std::{collections::HashMap, fs, io, process::Stdio, sync::Arc};

/// What the window reads of a turn. The rest is noise, and there is a lot of it.
const SHOWN: [&str; 7] = [
    "turn/started",
    "turn/completed",
    "item/started",
    "item/completed",
    "item/agentMessage/delta",
    "thread/tokenUsage/updated",
    "account/rateLimits/updated",
];

/// Each line whole, also with several permissions at once.
fn write(event: &Value) {
    println!("{event}");
}

/// Entry point. Codex speaks until its turn ends, and this program with it.
pub fn run(run: Option<&String>) {
    let Some(run) = run.map(Run::new) else { return };
    if let Err(Problem { reason, detail }) = serve(&run) {
        write(&json!({"method": "lacrax/failed", "params": {"reason": reason, "message": detail}}));
        std::process::exit(1);
    }
}

fn serve(run: &Run) -> Res<()> {
    let broken = |e: &dyn std::fmt::Display| Reason::TaskNotPrepared.with(e);
    let job = fs::read(run.job()).map_err(|e| broken(&e))?;
    let job: Job = serde_json::from_slice(&job).map_err(|e| broken(&e))?;
    let text = io::read_to_string(io::stdin()).map_err(|e| broken(&e))?;
    let mut server = Server::open(&job.codex, &job.folder, Stdio::inherit())?;
    let mut servers = servers::of_the_person(&mut server, &job.folder)?;
    if let Some(plugin) = &job.plugin {
        servers::add_own(&mut servers, plugin)?;
    }
    let skills = job.skills();
    if let Some(skills) = &skills {
        // Only for this program, that lasts a turn: the Codex of the person keeps nothing.
        server.ask("skills/extraRoots/set", json!({"extraRoots": [skills]}))?;
    }
    let thread = open_thread(&mut server, &job, &servers)?;
    let id = start_turn(&mut server, &job, &thread, input(run, &text))?;
    let midway = Midway::default();
    if !job.only_answers {
        midway.listen(run, &server.input, &thread, &id);
    }
    // Now, before anything of this turn could have touched them.
    let given = skills.iter().chain(&job.reads).filter_map(|p| p.canonicalize().ok()).collect();
    let mut turn = Turn {
        run: run.clone(),
        job: Arc::new(job),
        given,
        input: server.input.clone(),
        changes: HashMap::new(),
        gone: Arc::default(),
        allowed: Arc::default(),
    };
    while let Some(m) = server.next() {
        let (method, p) = (m["method"].as_str().unwrap_or_default(), &m["params"]);
        if !m["id"].is_null() {
            if method.is_empty() {
                midway.on_answer(run, &m);
            } else {
                turn.on_request(&m);
            }
            continue;
        }
        turn.listen(method, p);
        // One that nobody told to ask first could act on its own.
        if method == "mcpServer/startupStatus/updated" && !is_known(&servers, &p["name"]) {
            midway.end(run);
            return Err(Reason::CodexUnguarded.with(p["name"].as_str().unwrap_or_default()));
        }
        if SHOWN.contains(&method) {
            write(&m);
        }
        if method == "turn/completed" && p["threadId"] == thread {
            midway.end(run);
            return Ok(());
        }
    }
    // It left before the end: who watches sees that nothing says how it went.
    midway.end(run);
    Ok(())
}

fn is_known(servers: &Map<String, Value>, name: &Value) -> bool {
    name.as_str().is_some_and(|n| servers.contains_key(n))
}
