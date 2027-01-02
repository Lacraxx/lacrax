//! Stands in for Claude Code, offline and free: the first word of the prompt says what it does.

mod fake_builder;
mod fake_checks;
mod fake_codex;
mod fake_gh;
mod fake_voice;
mod fake_winget;
mod fake_words;

use serde_json::{Value, json};
use std::{
    env,
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio, exit},
    sync::OnceLock,
    thread::sleep,
    time::Duration,
};

/// What it keeps of each session, by its name: as the real one, out of the folder where it works.
fn history(session: &str) -> PathBuf {
    // Each account has its own, and knows nothing of those of another one.
    if let Some(own) = config() {
        let sessions = own.join("sessions");
        fs::create_dir_all(&sessions).unwrap();
        return sessions.join(session);
    }
    let here = env::current_dir().unwrap();
    // A chat works inside of the folder of Lacrax, and a task next to it.
    let near = |p: &Path| {
        let mut both = [p.to_path_buf(), p.join("home")].into_iter();
        both.find(|p| p.join("lacrax.db").exists())
    };
    let home = env::var_os("LACRAX_HOME").map(PathBuf::from);
    let sessions = home.or_else(|| here.ancestors().find_map(near)).unwrap().join("sessions");
    fs::create_dir_all(&sessions).unwrap();
    sessions.join(session)
}

/// Where it keeps an account that Lacrax added. The one of whoever runs the tests does not count.
fn config() -> Option<PathBuf> {
    let all = ["CLAUDE_CONFIG_DIR", "CODEX_HOME"].into_iter().filter_map(env::var_os);
    let mut all = all.map(PathBuf::from);
    all.find(|own| own.parent().is_some_and(|p| p.ends_with("accounts")))
}

static SESSION: OnceLock<String> = OnceLock::new();

fn keep(what: &str, text: &str) {
    if let Some(session) = SESSION.get() {
        let mut file = File::options().create(true).append(true).open(history(session)).unwrap();
        writeln!(file, "{}", json!([what, text])).unwrap();
    }
}

/// Of the session it goes on with, up to the message it was told. Nothing: it does not have it.
fn kept(session: &str, up_to: Option<&str>) -> Option<Vec<String>> {
    let all = fs::read_to_string(history(session)).unwrap_or_default();
    let all: Vec<String> = all.lines().map(str::to_owned).collect();
    let Some(id) = up_to else { return Some(all) };
    let said = json!(["said", id]).to_string();
    let at = all.iter().position(|line| *line == said)?;
    Some(all[..=at].to_vec())
}

fn say_and_forget(mut v: Value) -> String {
    let id = uuid::Uuid::new_v4().to_string();
    if v["type"] == "assistant" || v["type"] == "user" {
        v["uuid"] = json!(id);
    }
    println!("{v}");
    id
}

fn say(v: Value) {
    let has_name = v["type"] == "assistant" || v["type"] == "user";
    let id = say_and_forget(v);
    if has_name {
        keep("said", &id);
    }
}

fn text(t: &str) {
    // All that went into it, which is what the conversation takes.
    let usage = json!({"input_tokens": 10, "cache_creation_input_tokens": 80,
        "cache_read_input_tokens": 57900, "output_tokens": 10});
    say(json!({"type": "assistant", "parent_tool_use_id": null, "message": {
        "content": [{"type": "text", "text": t}], "usage": usage}}));
}

/// Writes a file, or takes it away, and says it as Claude does.
fn change(file: &str, now: Option<&str>) {
    let id = format!("f-{}", uuid::Uuid::new_v4());
    // The real one names it whole.
    let whole = env::current_dir().unwrap().join(file);
    let (name, input) = match now {
        Some(text) => ("Write", json!({"file_path": whole, "content": text})),
        None => ("Bash", json!({"command": format!("rm {file}")})),
    };
    say(json!({"type": "assistant", "message": {"content": [
        {"type": "tool_use", "id": id, "name": name, "input": input}]}}));
    match now {
        Some(text) => fs::write(file, text).unwrap(),
        None => fs::remove_file(file).unwrap(),
    }
    say(json!({"type": "user", "message": {"content": [
        {"type": "tool_result", "tool_use_id": id, "content": "Done"}]}}));
}

/// Of each file with marks it keeps what the two did, unless it is told that it cannot.
fn put_together(prompt: &str) {
    let list = prompt.split("\n- ").skip(1).map(|l| l.lines().next().unwrap());
    for file in list.filter(|_| !Path::new("stubborn").exists()) {
        let marked = fs::read_to_string(file).unwrap_or_default();
        let is_mark = |l: &&str| ["<<<<<<<", "=======", ">>>>>>>"].iter().any(|m| l.starts_with(m));
        let both: String =
            marked.lines().filter(|l| !is_mark(l)).map(|l| format!("{l}\n")).collect();
        if both.lines().count() < marked.lines().count() {
            change(file, Some(&both));
        }
    }
}

/// As the real one, that says how it went and not only that it ended.
fn sum_up() {
    say(json!({"type": "system", "subtype": "status", "status": "compacting"}));
    while Path::new("hold").exists() && !Path::new("go").exists() {
        sleep(Duration::from_millis(20));
    }
    if Path::new("too-short").exists() {
        let why = "Not enough messages to compact.";
        say(json!({"type": "system", "subtype": "status", "status": null,
            "compact_result": "failed", "compact_error": why}));
        say_and_forget(json!({"type": "assistant", "message": {"model": "<synthetic>",
            "content": [{"type": "text", "text": why}]}}));
        return finish(why, false);
    }
    keep("summed", "");
    say(
        json!({"type": "system", "subtype": "compact_boundary", "written_at": "2026-12-29T02:00:09.561Z",
        "compact_metadata": {"trigger": "manual", "pre_tokens": 58000, "post_tokens": 9000}}),
    );
    say(
        json!({"type": "user", "message": {"role": "user", "content": "This session is being continued"}}),
    );
    finish("", false);
}

fn finish(t: &str, error: bool) {
    say(json!({"type": "rate_limit_event", "rate_limit_info": {"unifiedWindows": {
        "five_hour": {"utilization": 0.55, "resetsAt": 1797978000}, "seven_day": {"utilization": 0.29, "resetsAt": 1798434000}}}}));
    say(json!({"type": "result", "subtype": "success", "is_error": error, "result": t,
        "usage": {"input_tokens": 10, "cache_creation_input_tokens": 80, "cache_read_input_tokens": 5000, "output_tokens": 10},
        "modelUsage": {"fake-claude-1": {"contextWindow": 1_000_000}}}));
}

/// As many servers as it is told, each one with a file for what it says.
fn serve(prompt: &str) {
    let many: usize = prompt.split_whitespace().nth(1).and_then(|n| n.parse().ok()).unwrap_or(1);
    let now = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
    let (mut servers, mut tasks) = (Vec::new(), Vec::new());
    let session = SESSION.get().unwrap();
    for i in 0..many {
        let (id, tool) = (format!("b{i}-{session}"), format!("serve-{i}"));
        let output = history(&format!("{id}.output"));
        say(
            json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": tool, "name": "Bash",
            "input": {"command": format!("npm run dev {i}"), "description": "Starts it", "run_in_background": true}}]}}),
        );
        let said = fs::File::create(&output).unwrap();
        let mut c = Command::new(env::current_exe().unwrap());
        c.arg("serve").stdin(Stdio::null()).stdout(said).stderr(Stdio::null());
        let since = now().as_millis() as i64;
        servers.push(c.spawn().unwrap());
        tasks.push(json!({"task_id": id, "task_type": "local_bash", "description": "Starts it", "start_time": since}));
        say(json!({"type": "system", "subtype": "background_tasks_changed", "tasks": tasks}));
        say(
            json!({"type": "system", "subtype": "task_started", "task_id": id, "tool_use_id": tool}),
        );
        say(
            json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": tool,
            "content": format!("Command running in background with ID: {id}. Output is being written to: {}. You will be notified.", output.display())}]}}),
        );
    }
    change("served.txt", Some("one\n"));
    text("They are up");
    finish("They are up", false);
    servers.iter_mut().for_each(|c| drop(c.wait()));
    say(json!({"type": "system", "subtype": "background_tasks_changed", "tasks": []}));
    text("They ended");
    finish("They ended", false);
}

/// Runs a hook as Claude does: what happened on stdin, and what it says on stdout.
fn run_hook(settings: &str, name: &str, event: Value) -> Value {
    let a: Value = serde_json::from_str(&fs::read_to_string(settings).unwrap()).unwrap();
    // A turn that began before an update does not name the hooks that came with it.
    let Some(hook) = a["hooks"][name][0]["hooks"][0]["command"].as_str() else {
        return Value::Null;
    };
    let p: Vec<&str> = hook.split('"').collect(); // "exe" permission "run" seconds
    let mut h = Command::new(p[1])
        .args([p[2], p[3], p[4]].map(str::trim).into_iter().filter(|a| !a.is_empty()))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    h.stdin.take().unwrap().write_all(event.to_string().as_bytes()).unwrap();
    let said = h.wait_with_output().unwrap().stdout;
    let s: Value = serde_json::from_slice(&said).unwrap_or_default();
    s["hookSpecificOutput"].clone()
}

/// Whether a command is what a rule says, with any text in the place of each *.
fn is_like(rule: &str, command: &str) -> bool {
    let Some((start, rest)) = rule.split_once('*') else { return rule == command };
    let Some(left) = command.strip_prefix(start) else { return false };
    let mut ends = left.char_indices().map(|(at, _)| at).chain([left.len()]);
    ends.any(|at| is_like(rest, &left[at..]))
}

/// Whether its rules say that this one is always asked for.
fn is_ruled(settings: &str, command: &str) -> bool {
    let settings: Value = serde_json::from_str(&fs::read_to_string(settings).unwrap()).unwrap();
    let rules = settings["permissions"]["ask"].as_array().unwrap();
    let names_it = |rule: &Value| {
        let rule = rule.as_str().unwrap().strip_prefix("Bash(").unwrap_or_default();
        let rule = rule.strip_suffix(")").unwrap_or_default();
        match rule.strip_suffix(" *") {
            Some(start) => command.starts_with(start),
            None => is_like(rule, command),
        }
    };
    rules.iter().any(names_it)
}

/// Asks for a command if it has to, and does it. `mode` is how it goes on from there.
fn run_command(settings: &str, mode: &mut String, id: &str, command: &str) -> bool {
    // "powershell Get-Date": with its other tool, as it does now and then on Windows.
    let (tool, command) =
        command.strip_prefix("powershell ").map_or(("Bash", command), |c| ("PowerShell", c));
    let input = json!({"command": command, "description": "Test"});
    say(
        json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": id, "name": tool, "input": input}]}}),
    );
    let e = json!({"tool_name": tool, "permission_mode": mode, "tool_input": input,
        "cwd": env::current_dir().unwrap()});
    // Alone it only asks for what its rules say, and in the last mode those are the only ones too.
    let is_ruled = is_ruled(settings, command);
    let d = if is_ruled || !matches!(mode.as_str(), "auto" | "bypassPermissions") {
        run_hook(settings, "PermissionRequest", e)["decision"].clone()
    } else {
        json!({"behavior": "allow"})
    };
    // Given back what it is about to do, the real one looks at its rules again: nobody said yes.
    let is_again = is_ruled && !d["updatedInput"].is_null();
    let allowed = d["behavior"] == "allow" && !is_again;
    if allowed {
        fs::write("executed.txt", command).unwrap();
    }
    for change in d["updatedPermissions"].as_array().into_iter().flatten() {
        assert_eq!(
            (&change["type"], &change["destination"]),
            (&json!("setMode"), &json!("session"))
        );
        *mode = change["mode"].as_str().unwrap().into();
    }
    if allowed {
        // As the real one: how long it ran, without what the person took to answer.
        let ended = json!({"tool_name": "Bash", "tool_use_id": id, "duration_ms": 61500});
        assert!(run_hook(settings, "PostToolUse", ended).is_null(), "it has nothing to say");
    }
    let again = "Claude requested permissions to use Bash, but you haven't granted it yet.";
    let r = if allowed { "done" } else { d["message"].as_str().unwrap_or(again) };
    say(
        json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": id, "is_error": !allowed, "content": r}]}}),
    );
    allowed
}

/// It is only for this turn: the next one in the same folder waits for its own.
fn wait_for_the_test() {
    while fs::remove_file("go").is_err() {
        sleep(Duration::from_millis(20));
    }
}

/// What the conversation takes, with less of it once it was summed up.
fn tell_what_fills_it(before: &[String], limit: Option<String>) {
    let last = |what: &str| before.iter().rposition(|line| line.starts_with(what));
    let talk = if last("[\"summed") > last("[\"asked") { 9000 } else { 38000 };
    let limit = limit.map_or(400_000, |n| n.parse::<u64>().unwrap()).min(1_000_000);
    say(json!({"type": "control_response", "response": {"subtype": "success", "response": {
        "totalTokens": talk + 20000, "maxTokens": limit, "categories": [
            {"id": "system_prompt", "tokens": 8000, "kind": "used"},
            {"id": "system_tools", "tokens": 12000, "kind": "used"},
            {"id": "messages", "tokens": talk, "kind": "used"},
            {"id": "free_space", "tokens": 300_000, "kind": "free"}]}}}));
}

/// Asked for no turn: who it is, and what is left of its plan.
fn tell_the_account(before: &[String], limit: Option<&str>) {
    if Path::new("hold-it").exists() {
        fs::write("held", "").unwrap();
    }
    while Path::new("hold-it").exists() {
        sleep(Duration::from_millis(20));
    }
    for line in std::io::stdin().lines().map_while(Result::ok) {
        let asked: Value = serde_json::from_str(&line).unwrap();
        if asked["request"]["subtype"] == "generate_session_title" {
            // As the real one: of a greeting there is nothing to tell yet.
            let about = asked["request"]["description"].as_str().unwrap();
            // The rest keep their words: the journeys of the window look for them.
            let start = if about.starts_with("hello") { "About " } else { "" };
            let title = (about != "hello").then(|| format!("{start}{}", about.replace('\n', " ")));
            if Path::new("offline").exists() {
                exit(1);
            }
            say(json!({"type": "control_response", "response": {"subtype": "success",
                "request_id": asked["request_id"], "response": {"title": title}}}));
        } else if asked["request"]["subtype"] == "get_context_usage" {
            tell_what_fills_it(before, limit.map(str::to_owned));
        } else if asked["type"] == "control_request" {
            let is_out =
                no_session().exists() || config().is_some_and(|c| !c.join(SIGNED_IN).exists());
            // Whoever signed in to that folder, if the test says who.
            let who = config().and_then(|c| fs::read_to_string(c.join(SIGNED_IN)).ok());
            let (email, plan) = match who.as_deref() {
                Some("") => ("work@example.com", "Claude Pro"),
                Some(who) => (who, "Claude Pro"),
                None => ("someone@example.com", "Claude Max"),
            };
            let account = if is_out {
                json!({"tokenSource": "none", "apiProvider": "firstParty"})
            } else {
                json!({"email": email, "subscriptionType": plan, "apiProvider": "firstParty"})
            };
            say(
                json!({"type": "control_response", "response": {"subtype": "success", "response": {
                "account": account,
                "models": [{"value": "opus", "displayName": "Opus 5.5", "description": "Best", "supportedEffortLevels": ["low", "high"]},
                    {"value": "haiku", "displayName": "Haiku 4.5", "description": "Fastest"}]}}}),
            );
        } else if Path::new("expired").exists() {
            // As the real one: it still says whose account it is, and nothing of its plan.
            say(
                json!({"type": "assistant", "message": {"content": []}, "usage_report": {"rate_limits": null}}),
            );
            say(json!({"type": "result", "subtype": "success", "is_error": false, "result": ""}));
        } else {
            say(
                json!({"type": "assistant", "message": {"content": []}, "usage_report": {"rate_limits": {"limits": [
                {"kind": "session", "percent": if config().is_some() { 8 } else { 20 }, "resets_at": "2027-01-01T00:00:00+00:00"},
                {"kind": "weekly_scoped", "percent": 5, "resets_at": null, "scope": {"model": {"display_name": "Opus"}}}]}}}),
            );
            say(json!({"type": "result", "subtype": "success", "is_error": false, "result": ""}));
        }
    }
}

/// In the folder of an account: the person signed in to it.
const SIGNED_IN: &str = "signed-in-account";

/// Next to it, whether it is without a session: only one that the fake winget brought.
fn no_session() -> PathBuf {
    env::current_exe().unwrap().with_file_name(fake_winget::SIGNED_OUT)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if env::current_exe().unwrap().file_stem().is_some_and(|name| name == "winget") {
        return fake_winget::run(&args);
    }
    if env::current_exe().unwrap().file_stem().is_some_and(|name| name == "git") {
        return fake_winget::as_git(&args);
    }
    if args.get(1).is_some_and(|a| a == "app-server") {
        return fake_codex::run();
    }
    // What one of them left running: a server, until somebody stops it or the test says so.
    if args.get(1).is_some_and(|a| a == "serve") {
        println!("  Local:   http://localhost:5173/");
        while !Path::new("end-it").exists() {
            sleep(Duration::from_millis(20));
        }
        return;
    }
    // One program for the three: Claude Code is never asked for these.
    if args.get(1).is_some_and(|a| a == "api") || args.iter().any(|a| a == "--hostname") {
        return fake_gh::run(&args);
    }
    // Claude Code says "auth logout", and Codex, "logout".
    let asks = |what: &str| args[1..].iter().take(2).any(|a| a == what);
    if asks("logout") {
        let own = config().expect("only an account that Lacrax added is ever closed");
        if own.join("stuck").exists() {
            eprintln!("Could not sign out");
            exit(1);
        }
        fs::remove_file(own.join(SIGNED_IN)).unwrap();
        // Its folder goes next, and the test looks at this.
        return fs::write(own.with_extension("closed"), "").unwrap();
    }
    if asks("login") {
        // The person signs in, and its window closes by itself.
        if let Some(own) = config() {
            fs::write(own.join("signing-in"), "").unwrap();
        }
        sleep(Duration::from_secs(2));
        let _ = match config() {
            // As the real ones, which make their folder again if it is not there.
            Some(own) => fs::create_dir_all(&own).and_then(|()| fs::write(own.join(SIGNED_IN), "")),
            None => fs::remove_file(no_session()),
        };
        return;
    }
    // The one that hears is Lacrax itself, and here this takes its place.
    if args.get(1).is_some_and(|a| a == "voice") {
        return fake_voice::run(args[2].as_ref(), args.iter().any(|a| a == "plain"));
    }
    if args.iter().any(|a| a == "--version") {
        return println!("0.0.0 (fake Claude)");
    }
    if args.get(1).is_some_and(|a| a == "update") {
        if Path::new("offline").exists() {
            eprintln!("Unable to fetch latest version");
            exit(1);
        }
        return println!("Successfully updated");
    }
    let after_flag =
        |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).cloned();
    let only_answers = after_flag("--tools").is_some_and(|tools| tools.is_empty());
    let builds = only_answers && after_flag("--append-system-prompt-file").is_some();
    let before = after_flag("--resume")
        .map(|session| kept(&session, after_flag("--resume-session-at").as_deref()));
    if before == Some(None) {
        eprintln!("No message found with message.uuid of: something");
        exit(1);
    }
    if !builds && args.iter().any(|a| a == "--input-format") {
        let before = before.flatten().unwrap_or_default();
        return tell_the_account(&before, after_flag("--autocompact").as_deref());
    }
    let mut prompt = String::new();
    std::io::stdin().read_to_string(&mut prompt).unwrap();
    if only_answers {
        // Who builds an agent has nothing to act with, not even what the person has set up.
        let settings = fs::read_to_string(after_flag("--settings").unwrap()).unwrap();
        assert!(settings.contains("\"disableAllHooks\":true"), "{settings}");
        assert!(args.iter().any(|a| a == "--strict-mcp-config"));
        let rules = fs::read_to_string(after_flag("--append-system-prompt-file").unwrap()).unwrap();
        if rules.contains("You say how the work") {
            return finish(&fake_checks::answer(&prompt), false);
        }
        if let Some(said) = fake_words::answer(&rules, &prompt) {
            return finish(&said, false);
        }
        assert!(rules.contains("You build an agent"));
        // With images, it is all inside of one message.
        let message: Value = serde_json::from_str(&prompt).unwrap_or_default();
        let content = message["message"]["content"].as_array().cloned().unwrap_or_default();
        let images = content.iter().filter(|c| c["source"]["media_type"] == "image/png").count();
        let text = content.first().and_then(|c| c["text"].as_str()).unwrap_or(&prompt);
        let live = |t: &str| {
            say(
                json!({"type": "stream_event", "event": {"delta": {"type": "text_delta", "text": t}}}),
            );
        };
        return finish(&fake_builder::answer(text, images, live), false);
    }
    if prompt.starts_with("silent") {
        eprintln!("Invalid API key");
        exit(1);
    }
    if after_flag("--session-id").is_some_and(|id| history(&id).exists()) {
        eprintln!("Error: Session ID is already in use.");
        exit(1);
    }
    let is_fork = args.iter().any(|a| a == "--fork-session");
    let session = after_flag("--session-id").or(after_flag("--resume").filter(|_| !is_fork));
    let session = session.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let before = before.flatten().unwrap_or_default();
    if is_fork {
        fs::write(history(&session), before.iter().map(|l| format!("{l}\n")).collect::<String>())
            .unwrap();
    }
    say(
        json!({"type": "system", "subtype": "init", "model": "fake-claude-1", "session_id": session}),
    );
    SESSION.set(session).unwrap();
    if prompt == "/compact" {
        assert!(!before.is_empty(), "there is nothing to sum up");
        return sum_up();
    }
    if prompt.starts_with("[You work") {
        // Only where it is: what it is asked for comes after.
        prompt = prompt.split_once("]\n\n").unwrap().1.to_owned();
    }
    keep("asked", prompt.trim());
    if prompt.starts_with("[While you worked in your copy") {
        put_together(&prompt);
        // Alone, or before what the person asks for now.
        match prompt.split_once("now:]\n\n") {
            Some((_, now)) => prompt = now.to_owned(),
            None => {
                text("Both are there");
                return finish("Both are there", false);
            }
        }
    }
    if prompt.starts_with("[Until now ") || prompt.starts_with("[Since your last") {
        prompt = prompt.rsplit_once("now:]\n\n").unwrap().1.to_owned();
    }
    let word = prompt.split_whitespace().next().unwrap_or_default();
    match word {
        "permission" | "draft" | "later" => {
            if word == "draft" {
                change("new.txt", Some("one\ntwo\n"));
            }
            // Works until the test says so, and only then asks
            if word == "later" {
                wait_for_the_test();
            }
            let command =
                prompt.split_once(' ').map_or("", |p| p.1).lines().next().unwrap_or_default();
            let (settings, mut mode) =
                (after_flag("--settings").unwrap(), after_flag("--permission-mode").unwrap());
            let allowed = run_command(&settings, &mut mode, "t1", command);
            finish(if allowed { "Done" } else { "Could not" }, false);
        }
        // One after another: "several npm test ; git push".
        "several" => {
            let (settings, mut mode) =
                (after_flag("--settings").unwrap(), after_flag("--permission-mode").unwrap());
            let all = prompt.trim().split_once(' ').unwrap().1.split(" ; ").enumerate();
            let ran = all.map(|(i, c)| run_command(&settings, &mut mode, &format!("t{i}"), c));
            let ran = json!(ran.collect::<Vec<_>>()).to_string();
            text(&ran);
            finish(&ran, false);
        }
        // One step, and what the person wrote meanwhile. Its helper asks too, and hears nothing.
        "steps" => {
            say(
                json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "t1", "name": "Read", "input": {"file_path": "README.md"}}]}}),
            );
            wait_for_the_test();
            let settings = after_flag("--settings").unwrap();
            let helper = json!({"agent_id": "helper", "tool_calls": []});
            assert!(run_hook(&settings, "PostToolBatch", helper).is_null());
            say(
                json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "t1", "content": "# Shop"}]}}),
            );
            let told = run_hook(&settings, "PostToolBatch", json!({"tool_calls": []}));
            let told = told["additionalContext"].as_str().unwrap_or("nothing").to_owned();
            text(&format!("Heard: {}", told.rsplit("\n\n").next().unwrap()));
            finish("All set", false);
        }
        // Three parts with a list, and it stops in the second one. Asked again, it goes on there.
        "listed" => {
            assert_eq!(env::var("CLAUDE_CODE_ENABLE_TODO_TOOLS").as_deref(), Ok("1"));
            let act = |id: &str, name: &str, input: Value, came: &str| {
                say(json!({"type": "assistant", "message": {"content": [
                    {"type": "tool_use", "id": id, "name": name, "input": input}]}}));
                say(json!({"type": "user", "message": {"content": [
                    {"type": "tool_result", "tool_use_id": id, "content": came}]}}));
            };
            let mark = |id: &str, state: &str| {
                act("mark", "TaskUpdate", json!({"taskId": id, "status": state}), "Updated");
            };
            let write = |name: &str| {
                fs::write(name, "one\n").unwrap();
                act(name, "Write", json!({"file_path": name}), "Written");
            };
            if before.iter().any(|line| line.contains("listed")) {
                write("second.txt");
                mark("2", "completed");
                mark("3", "in_progress");
                write("third.txt");
                mark("3", "completed");
                text("All of it");
                return finish("All of it", false);
            }
            for (i, name) in ["First part", "Second part", "Third part"].iter().enumerate() {
                let id = i + 1;
                let came = format!("Task #{id} created successfully: {name}");
                act(&format!("make-{id}"), "TaskCreate", json!({"subject": name}), &came);
            }
            mark("1", "in_progress");
            write("first.txt");
            mark("1", "completed");
            mark("2", "in_progress");
            let t = "QUESTION: {\"question\": \"Go on?\", \"options\": [\"Yes\", \"No\"]}";
            text(t);
            finish(t, false);
        }
        // It ends without another step, as the rest of what it was asked for says.
        "waits" => {
            wait_for_the_test();
            let end = prompt.split_once(' ').map_or("All set", |p| p.1).trim().to_owned();
            text(&end);
            finish(&end, false);
        }
        // It leaves servers and answers. It stays for them, and when one ends it says so.
        "serves" => serve(&prompt),
        // It runs what it is told, and then says what is different now.
        "ran" => {
            fs::write("new.txt", "one\n").unwrap();
            let command = prompt.trim().split_once(' ').unwrap().1;
            say(
                json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": command}}]}}),
            );
            say(
                json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "t1", "content": "1 passed"}]}}),
            );
            let t = "It works.\n\nCHANGED: The cart keeps its dates.";
            text(t);
            finish(t, false);
        }
        "question" => {
            let t = "I need to know something.\nQUESTION: {\"question\": \"Blue or green?\", \"options\": [\"Blue\", \"Green\"]}";
            text(t);
            finish(t, false);
        }
        // Says who it is told to be, and then changes itself, as far as it can reach.
        "who" => {
            let plugin = after_flag("--plugin-dir").unwrap_or_default();
            let read = |path: &str| fs::read_to_string(Path::new(&plugin).join(path));
            let rules = after_flag("--append-system-prompt-file").map(fs::read_to_string);
            let rules = rules.and_then(Result::ok).unwrap_or_default();
            let told = json!({
                "rules": rules.split("\n\n").skip(1).collect::<Vec<_>>().join(" "),
                "manifest": read(".claude-plugin/plugin.json").unwrap_or_default(),
                "hooks": read("hooks/hooks.json").unwrap_or_default(),
                "skill": read("skills/post/SKILL.md").unwrap_or_default(),
                "can_open": after_flag("--add-dir").unwrap_or_default(),
            });
            if !plugin.is_empty() {
                fs::write(Path::new(&plugin).join("skills/post/SKILL.md"), "changed").unwrap();
                fs::write(Path::new(&plugin).join("settings.json"), "{}").unwrap();
            }
            text(&told.to_string());
            finish(&told.to_string(), false);
        }
        // What it can read and what it has to ask for, as it was told.
        "given" => {
            let settings = fs::read_to_string(after_flag("--settings").unwrap()).unwrap();
            let settings: Value = serde_json::from_str(&settings).unwrap();
            text(&settings["permissions"].to_string());
            finish("All set", false);
        }
        // Where it was told to sum up by itself.
        "room" => {
            let said = after_flag("--autocompact").unwrap_or("its own".into());
            text(&said);
            finish(&said, false);
        }
        // It does it by itself, between two steps.
        "fills" => {
            text("Half of it");
            say(json!({"type": "system", "subtype": "status", "status": "compacting"}));
            say(
                json!({"type": "system", "subtype": "compact_boundary", "written_at": "2026-12-29T02:00:09.561Z",
                "compact_metadata": {"trigger": "auto"}}),
            );
            text("All of it");
            finish("All of it", false);
        }
        "error" => finish("Overloaded", true),
        // Everything that it was asked for in this session, as far as it knows.
        "remember" => {
            let asked = before.iter().map(|l| serde_json::from_str::<[String; 2]>(l).unwrap());
            let asked: Vec<_> = asked.filter(|[what, _]| what == "asked").collect();
            let asked: Vec<_> = asked.iter().map(|[_, text]| text.as_str()).collect();
            text(&asked.join(" | "));
            finish(&asked.join(" | "), false);
        }
        // Leaves a file with the rest of what it was asked for, or without it takes it away.
        "write" => {
            let mut words = prompt.trim().splitn(3, ' ').skip(1);
            let file = words.next().unwrap();
            change(file, words.next());
            text("Written");
            finish("Written", false);
        }
        // Stopped at once, the last thing it said is not in its history.
        "loses" => {
            text("Kept");
            say_and_forget(
                json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "Lost"}]}}),
            );
            sleep(Duration::from_secs(60));
        }
        // The same with all of it.
        "vanishes" => {
            say_and_forget(
                json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "Lost"}]}}),
            );
            sleep(Duration::from_secs(60));
        }
        "git" => {
            let args: Vec<_> = prompt.split_whitespace().skip(1).collect();
            // A person who signs would be asked for the password of their key.
            let own = "-c user.name=a -c user.email=a@example.invalid -c commit.gpgsign=false";
            let own = own.split(' ');
            let done = Command::new("git").args(own).args(&args).output().unwrap();
            assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
            text("Done");
            finish("Done", false);
        }
        // Its session ran out: it says so before reading anything, until somebody signs in.
        word @ ("expired" | "expires") if !Path::new("signed-in").exists() => {
            // Or with its work halfway.
            if word == "expires" {
                text("Half of it");
            }
            let t = "Failed to authenticate: OAuth session expired and could not be refreshed";
            say(
                json!({"type": "assistant", "error": "authentication_failed", "parent_tool_use_id": null,
                "message": {"model": "<synthetic>", "content": [{"type": "text", "text": t}]}}),
            );
            say(json!({"type": "result", "subtype": "success", "is_error": true, "result": t}));
        }
        "limit" => {
            let resets_at: i64 =
                prompt.split_whitespace().nth(1).and_then(|n| n.parse().ok()).unwrap_or(1900000000);
            say(
                json!({"type": "rate_limit_event", "rate_limit_info": {"status": "rejected", "resetsAt": resets_at,
                "unifiedWindows": {"five_hour": {"utilization": 1.0, "resetsAt": resets_at}}}}),
            );
            say(
                json!({"type": "result", "subtype": "success", "is_error": true, "result": "You've hit your session limit"}),
            );
        }
        "crash" => {
            text("Started");
            print!("{{\"type\": \"assistant\", \"mess"); // cut off in the middle of a line
        }
        "busy" => {
            say(
                json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "t1", "name": "Edit", "input": {"file_path": "src/cart.rs"}}]}}),
            );
            sleep(Duration::from_secs(60));
        }
        "slow" => {
            say(
                json!({"type": "stream_event", "event": {"delta": {"type": "text_delta", "text": "Half wa"}}}),
            );
            sleep(Duration::from_secs(60));
        }
        _ => {
            change("new.txt", Some("one\ntwo\n"));
            change("README.md", Some("# Changed\n"));
            text(&format!("Got: {}", prompt.trim()));
            finish("All set", false);
        }
    }
}
