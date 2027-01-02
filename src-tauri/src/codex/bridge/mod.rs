//! `lacrax codex <run>`: stays with a turn of Codex, which leaves without acting if it dies.

mod job;
mod midway;
mod requests;
mod reviewer;
mod start;

use super::{server::Server, servers};
use crate::{
    ai::Run,
    common::{Problem, Reason, Res, as_text},
};
use job::Job;
pub use job::launch;
use midway::Midway;
use requests::Turn;
use serde_json::{Map, Value, json};
use start::{input, open_thread, start_turn};
use std::{io, process::Stdio};

/// What the window reads of a turn. The rest is noise, and there is a lot of it.
const SHOWN: [&str; 8] = [
    "turn/started",
    "turn/completed",
    "turn/plan/updated",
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
    let job = Job::left_in(run)?;
    let words = io::read_to_string(io::stdin()).map_err(|e| Reason::TaskNotPrepared.with(e))?;
    let mut server = Server::open(&job.profile(), &job.folder, Stdio::inherit())?;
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
    let id = if job.compacts {
        server.ask("thread/compact/start", json!({"threadId": thread}))?
    } else {
        start_turn(&mut server, &job, &thread, input(run, &words))?
    };
    let midway = Midway::new(run);
    // What the person writes while it sums up is for the turn that comes next.
    if !job.only_answers && !job.compacts {
        midway.listen(server.input(), &thread, &id);
    }
    // Now, before anything of this turn could have touched them.
    let given = skills.iter().chain(&job.reads).filter_map(|p| p.canonicalize().ok()).collect();
    let turn = Turn::new(run, job, given, server.input());
    let ended = follow(&mut server, turn, &midway, &thread, &servers);
    midway.end();
    ended
}

/// Until its turn ends. If it leaves before, who watches sees that nothing says how it went.
fn follow(
    server: &mut Server,
    mut turn: Turn,
    midway: &Midway,
    thread: &Value,
    servers: &Map<String, Value>,
) -> Res<()> {
    while let Some(m) = server.next() {
        let (method, p) = (as_text(&m["method"]), &m["params"]);
        if !m["id"].is_null() {
            if method.is_empty() {
                midway.on_answer(&m);
            } else {
                turn.on_request(&m);
            }
            continue;
        }
        turn.listen(method, p);
        // One that nobody told to ask first could act on its own.
        if method == "mcpServer/startupStatus/updated" && !is_known(servers, &p["name"]) {
            return Err(Reason::CodexUnguarded.with(as_text(&p["name"])));
        }
        if SHOWN.contains(&method) {
            write(&m);
        }
        if method == "turn/completed" && p["threadId"] == *thread {
            break;
        }
    }
    Ok(())
}

fn is_known(servers: &Map<String, Value>, name: &Value) -> bool {
    name.as_str().is_some_and(|n| servers.contains_key(n))
}
