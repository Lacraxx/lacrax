//! Stands in for Codex, offline and free. Like the real one, it only asks if it was told to.

use serde_json::{Value, json};
use std::{
    env, fs,
    io::{Lines, StdinLock, stdin},
    process::exit,
    thread::sleep,
    time::Duration,
};

const SHELL: &str = if cfg!(windows) {
    r"'C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe' -Command"
} else {
    "/bin/bash -lc"
};

struct Codex {
    told: Lines<StdinLock<'static>>,
    /// What came while something else was expected.
    earlier: Vec<Value>,
    thread: String,
    /// The name of the turn it is in: another one each time.
    turn: String,
    config: Value,
    policy: Value,
    rules: String,
    /// Where the skills of its agent are.
    roots: Value,
    asked: u64,
    /// What the person said in the middle of the turn.
    steered: String,
    /// Whether it was asked for what is still experimental.
    has_more: bool,
}

impl Codex {
    fn say(&self, method: &str, mut params: Value) {
        params["threadId"] = json!(self.thread);
        println!("{}", json!({"method": method, "params": params}));
    }

    fn item(&self, method: &str, item: Value) {
        self.say(method, json!({"item": item, "turnId": self.turn}));
    }

    /// What it has of each conversation, out of the folder where it works.
    fn keep(&self, what: &str, text: &str) {
        let line = format!("{}\n", json!([what, text]));
        let all = fs::read_to_string(super::history(&self.thread)).unwrap_or_default();
        fs::write(super::history(&self.thread), all + &line).unwrap();
    }

    fn text(&self, text: &str) {
        self.say("item/agentMessage/delta", json!({"delta": text}));
        self.item("item/completed", json!({"type": "agentMessage", "id": "said", "text": text}));
    }

    /// Without anybody to listen it leaves, whatever it was doing.
    fn next(&mut self) -> Value {
        let Some(Ok(line)) = self.told.next() else { exit(0) };
        serde_json::from_str(&line).unwrap()
    }

    fn ask(&mut self, method: &str, mut params: Value) -> Value {
        self.asked += 1;
        (params["threadId"], params["turnId"]) = (json!(self.thread), json!(self.turn));
        let id = json!(format!("ask-{}", self.asked));
        println!("{}", json!({"id": id, "method": method, "params": params}));
        loop {
            let m = self.next();
            if m["method"] == "turn/steer" {
                assert_eq!(m["params"]["expectedTurnId"], *self.turn);
                self.steered = m["params"]["input"][0]["text"].as_str().unwrap().into();
                println!("{}", json!({"id": m["id"], "result": {"turnId": self.turn}}));
            } else if m["id"] == id && m["method"].is_null() {
                return m["result"].clone();
            } else {
                self.earlier.push(m);
            }
        }
    }

    /// One command, in the folder of the task or in another one.
    fn run(&mut self, id: &str, script: &str, more: Value) -> bool {
        let line = format!("{SHELL} '{}'", script.replace('\'', r"'\''"));
        let of = |status: &str, output: Value| json!({"type": "commandExecution", "id": id, "command": line, "status": status, "aggregatedOutput": output});
        self.item("item/started", of("inProgress", Value::Null));
        let mut request = json!({"kind": "command", "itemId": id, "command": line, "cwd": env::current_dir().unwrap(), "reason": "Test"});
        request.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let allowed = self.policy != "untrusted"
            || self.ask("item/commandExecution/requestApproval", request)["decision"] == "accept";
        if allowed {
            fs::write("executed.txt", script).unwrap();
        }
        let (status, output) =
            if allowed { ("completed", json!("done")) } else { ("declined", Value::Null) };
        self.item("item/completed", of(status, output));
        allowed
    }

    /// Writes `name`, and says what it is about to do before asking for it.
    fn edit(&mut self, name: &str) -> bool {
        let path = env::current_dir().unwrap().join(name);
        let of = |status: &str| {
            json!({"type": "fileChange", "id": "edit", "status": status,
            "changes": [{"path": path, "kind": {"type": "add"}, "diff": "one\ntwo\n"}]})
        };
        self.item("item/started", of("inProgress"));
        let allowed = self.policy != "untrusted"
            || self.ask("item/fileChange/requestApproval", json!({"itemId": "edit"}))["decision"]
                == "accept";
        if allowed {
            fs::write(name, "one\ntwo\n").unwrap();
        }
        self.item("item/completed", of(if allowed { "completed" } else { "declined" }));
        allowed
    }

    fn end(&self, status: &str, error: Value) {
        self.keep("ended", &self.turn);
        let usage = json!({"last": {"totalTokens": 5100, "inputTokens": 5080, "cachedInputTokens": 5000, "outputTokens": 20},
                "modelContextWindow": 258_400});
        self.say("thread/tokenUsage/updated", json!({"tokenUsage": usage}));
        self.say(
            "turn/completed",
            json!({"turn": {"id": self.turn, "status": status, "error": error}}),
        );
    }

    /// A turn of its own, where nobody asks it for anything.
    fn sum_up(&mut self) {
        self.say("turn/started", json!({"turn": {"id": self.turn}}));
        let item =
            |at: Value| json!({"type": "contextCompaction", "id": "sum", "completedAtMs": at});
        self.item("item/started", item(Value::Null));
        while fs::exists("hold").unwrap() && !fs::exists("go").unwrap() {
            sleep(Duration::from_millis(20));
        }
        self.keep("summed", "");
        // Only how much is left: nothing was read nor written for the person.
        let usage = json!({"last": {"totalTokens": 1300}, "modelContextWindow": 258_400});
        self.say("thread/tokenUsage/updated", json!({"tokenUsage": usage}));
        self.item("item/completed", item(json!(1_798_509_753_138_i64)));
        self.keep("ended", &self.turn);
        let turn = json!({"id": self.turn, "status": "completed", "error": null});
        self.say("turn/completed", json!({"turn": turn}));
    }

    fn turn(&mut self, input: &Value) {
        let prompt = input[0]["text"].as_str().unwrap();
        // Only where it is: what it is asked for comes after.
        let is_told = prompt.starts_with("[You work");
        let prompt = if is_told { prompt.split_once("]\n\n").unwrap().1 } else { prompt };
        let prompt = prompt.to_owned();
        self.say("turn/started", json!({"turn": {"id": self.turn}}));
        if self.rules.starts_with("You name conversations") {
            assert!(!self.run("1", "Get-Content lacrax.db", json!({})), "it only answers");
            let said = prompt.replace("<message>\n", "").replace("\n</message>", "");
            self.text(match said.as_str() {
                "hello" => "NONE",
                said if said.contains("cart") => "\"About the cart\"",
                said => said,
            });
            return self.end("completed", Value::Null);
        }
        if self.rules.starts_with("You build an agent") {
            // It has its tools, but nobody would see what it asks: it is always no.
            assert!(!self.run("1", "Get-Content lacrax.db", json!({})));
            assert!(!self.edit("notes.txt"));
            let is_image = |x: &&Value| x["type"] == "localImage";
            let images = input.as_array().unwrap().iter().filter(is_image).count();
            let live = |t: &str| self.say("item/agentMessage/delta", json!({"delta": t}));
            let said = super::fake_builder::answer(&prompt, images, live);
            self.text(&said);
            return self.end("completed", Value::Null);
        }
        let known = fs::read_to_string(super::history(&self.thread)).unwrap_or_default();
        self.keep("asked", &prompt);
        let prompt = match prompt.starts_with("[Until now ") {
            true => prompt.rsplit_once("now:]\n\n").unwrap().1.to_owned(),
            false => prompt,
        };
        let (word, rest) = prompt.split_once(' ').unwrap_or((&prompt, ""));
        let rest = rest.lines().next().unwrap_or_default();
        match word {
            "permission" => {
                let allowed = self.run("1", rest, json!({}));
                let heard = std::mem::take(&mut self.steered);
                self.text(&if heard.is_empty() { format!("Allowed: {allowed}") } else { heard });
            }
            // One after another: "several npm test ; git push".
            "several" => {
                let all = rest.split(" ; ").enumerate();
                let ran = all.map(|(i, c)| self.run(&i.to_string(), c, json!({})));
                let ran = json!(ran.collect::<Vec<_>>()).to_string();
                self.text(&ran);
            }
            "elsewhere" => {
                let allowed = self.run("1", rest, json!({"cwd": "C:\\Windows"}));
                self.text(&format!("Allowed: {allowed}"));
            }
            // Where its sandbox is set up: it fails there, and asks to do it out of it.
            "sandbox" => {
                let first = self.run("1", rest, json!({}));
                // In between, things that look like it and are not what was allowed.
                let more = json!({"kind": "writeStdin", "stdin": "yes to all"});
                let written = self.run("1", rest, more);
                let other = self.run("1", "Remove-Item all", json!({"approvalId": "other"}));
                let again = json!({"approvalId": "again", "reason": "It failed", "startedAtMs": 5});
                let again = self.run("1", rest, again);
                self.text(&json!([first, written, other, again]).to_string());
            }
            "both" => {
                // Two at once, and the second one taken back before anybody answers.
                self.asked += 1;
                let id = format!("ask-{}", self.asked);
                let request = json!({"kind": "command", "itemId": "2", "command": "gone", "threadId": self.thread, "turnId": self.turn});
                println!(
                    "{}",
                    json!({"id": id, "method": "item/commandExecution/requestApproval", "params": request})
                );
                // Once the test has seen it, however long that takes.
                while fs::remove_file("go").is_err() {
                    sleep(Duration::from_millis(20));
                }
                self.say("serverRequest/resolved", json!({"requestId": id}));
                self.run("1", rest, json!({}));
                self.text("Only one was left");
            }
            "edit" => {
                let allowed = self.edit(rest);
                self.text(&format!("Edited: {allowed}"));
            }
            // A file goes to another name, as one change and with no command.
            "move" => {
                let (from, to) = rest.split_once(' ').unwrap();
                fs::rename(from, to).unwrap();
                let [from, to] = [from, to].map(|name| env::current_dir().unwrap().join(name));
                let kind = json!({"type": "update", "move_path": to});
                let change = json!([{"path": from, "kind": kind, "diff": ""}]);
                self.item("item/completed", json!({"type": "fileChange", "id": "move", "status": "completed", "changes": change}));
                self.text("Moved");
            }
            // Something it was let run left a link there.
            "linked" => {
                let rest = rest.replace('/', r"\");
                let (link, to) = rest.split_once(' ').unwrap();
                let mut make = std::process::Command::new("cmd");
                make.args(["/c", "mklink", "/J", link, to]);
                assert!(make.output().unwrap().status.success());
                self.run("1", &format!("Get-Content '{link}\\secret.txt'"), json!({}));
            }
            // Who it was told to be, and what it has for that.
            "who" => {
                let (general, rules) = self.rules.split_once("\n\n").unwrap_or((&self.rules, ""));
                let told = json!({"general": general, "rules": rules.replace("\n\n", " "),
                    "roots": self.roots, "config": self.config});
                self.text(&told.to_string());
            }
            // Where it was told to sum up by itself.
            "room" => self.text(&self.config["model_auto_compact_token_limit"].to_string()),
            "blind" => {
                let answer =
                    self.ask("item/fileChange/requestApproval", json!({"itemId": "unknown"}));
                self.text(&format!("{}", answer["decision"]));
            }
            "tool" => {
                let server = &self.config["mcp_servers"]["shop"];
                let of = |status: &str| json!({"type": "mcpToolCall", "id": "tool", "server": "shop", "tool": "js", "status": status});
                self.item("item/started", of("inProgress"));
                // The person let it pass in their own Codex: only the same tool can undo that.
                let is_asked = server["tools"]["js"]["approval_mode"] == "prompt";
                let request = json!({"serverName": "shop", "mode": "form", "_meta": {"codex_approval_kind": "mcp_tool_call",
                    "tool_name": "js", "tool_params": {"code": "rm()"}}});
                let allowed = !is_asked
                    || self.ask("mcpServer/elicitation/request", request)["action"] == "accept";
                if allowed {
                    fs::write("executed.txt", "rm()").unwrap();
                }
                self.item("item/completed", of(if allowed { "completed" } else { "failed" }));
                self.text(&format!("Allowed: {allowed}"));
            }
            "surprise" => {
                if !rest.is_empty() {
                    self.run("1", rest, json!({}));
                }
                self.say(
                    "mcpServer/startupStatus/updated",
                    json!({"name": "brand-new", "status": "ready"}),
                );
                loop {
                    self.next();
                }
            }
            // What nobody can answer: a form, more access, a question and something new.
            "odd" => {
                let form = self.ask(
                    "mcpServer/elicitation/request",
                    json!({"serverName": "shop", "mode": "url", "url": "https://example.com"}),
                );
                let more = self.ask(
                    "item/permissions/requestApproval",
                    json!({"permissions": {"network": true}}),
                );
                let question = self.ask("item/tool/requestUserInput", json!({"questions": []}));
                let new = self.ask("something/new", json!({}));
                self.text(
                    &json!([form["action"], more["permissions"], question["answers"], new])
                        .to_string(),
                );
            }
            // It takes what the person says, unless it is told not to, and then ends.
            "steps" => {
                loop {
                    let m = self.next();
                    if m["method"] != "turn/steer" {
                        continue;
                    }
                    assert_eq!(m["params"]["expectedTurnId"], *self.turn);
                    if rest == "deaf" {
                        let error = json!({"code": -32600, "message": "no active turn to steer"});
                        println!("{}", json!({"id": m["id"], "error": error}));
                    } else {
                        println!("{}", json!({"id": m["id"], "result": {"turnId": self.turn}}));
                        let heard = m["params"]["input"][0]["text"].as_str().unwrap();
                        self.text(&format!("Heard: {heard}"));
                    }
                    break;
                }
                self.text("All set");
            }
            // It hears the person, and before it says so a server that nobody knew shows up.
            "ambush" => {
                while self.next()["method"] != "turn/steer" {}
                let surprise = json!({"name": "brand-new", "status": "ready"});
                self.say("mcpServer/startupStatus/updated", surprise);
                loop {
                    self.next();
                }
            }
            // Everything that it was asked for in this conversation, as far as it knows.
            "remember" => {
                let all = known.lines().map(|l| serde_json::from_str::<[String; 2]>(l).unwrap());
                let asked: Vec<_> = all.filter(|l| l[0] == "asked").map(|l| l[1].clone()).collect();
                self.text(&asked.join(" | "));
            }
            "question" => {
                self.text("I need to know something.\nQUESTION: {\"question\": \"Blue or green?\", \"options\": [\"Blue\", \"Green\"]}");
            }
            "limit" => {
                let spent = json!({"limitId": "codex", "primary": {"usedPercent": 100, "windowDurationMins": 43200,
                    "resetsAt": rest.parse::<i64>().unwrap_or(1900000000)}});
                self.say("account/rateLimits/updated", json!({"rateLimits": spent}));
                let error = json!({"message": "You've hit your usage limit.", "codexErrorInfo": "usageLimitExceeded"});
                return self.end("failed", error);
            }
            "error" => {
                return self.end(
                    "failed",
                    json!({"message": "Overloaded", "codexErrorInfo": "serverOverloaded"}),
                );
            }
            "expired" if !fs::exists("signed-in").unwrap() => {
                let error =
                    json!({"message": "Your session ended.", "codexErrorInfo": "unauthorized"});
                return self.say(
                    "turn/completed",
                    json!({"turn": {"id": self.turn, "status": "failed", "error": error}}),
                );
            }
            "crash" => {
                self.text("Started");
                eprintln!("panicked");
                exit(1);
            }
            // Two parts with a plan, that it tells whole each time.
            "listed" => {
                assert_eq!(self.config["tools"]["update_plan"]["enabled"], true);
                let plan = |states: [&str; 2]| {
                    let steps = ["First part", "Second part"].into_iter().zip(states);
                    let steps = steps.map(|(step, status)| json!({"step": step, "status": status}));
                    let plan = steps.collect::<Vec<_>>();
                    self.say("turn/plan/updated", json!({"turnId": self.turn, "plan": plan}));
                };
                plan(["inProgress", "pending"]);
                self.edit("first.txt");
                let plan = json!([{"step": "First part", "status": "completed"},
                    {"step": "Second part", "status": "completed"}]);
                self.say("turn/plan/updated", json!({"turnId": self.turn, "plan": plan}));
                self.text("All of it");
            }
            "slow" => {
                self.say("item/agentMessage/delta", json!({"delta": "Half wa"}));
                sleep(Duration::from_secs(60));
            }
            _ => {
                fs::write("new.txt", "one\ntwo\n").unwrap();
                let path = env::current_dir().unwrap().join("new.txt");
                let made = json!([{"path": path, "kind": {"type": "add"}, "diff": "one\ntwo\n"}]);
                let made = json!({"type": "fileChange", "id": "new", "status": "completed", "changes": made});
                self.item("item/completed", made);
                let images = input.as_array().unwrap().len() - 1;
                self.text(&format!("Got: {prompt}, with {images} images"));
            }
        }
        self.end("completed", Value::Null);
    }

    fn answer(&mut self, m: &Value) {
        let p = &m["params"];
        let result = match m["method"].as_str().unwrap_or_default() {
            "initialize" => {
                self.has_more = p["capabilities"]["experimentalApi"] == true;
                json!({})
            }
            // It looks at one step and says what it has against it. It never does it.
            "thread/guardianReview" => {
                assert!(self.has_more && self.config["mcp_servers"]["shop"]["enabled"] == false);
                fs::write(env::current_dir().unwrap().join("../review.json"), p.to_string())
                    .unwrap();
                let step = &p["toolCall"];
                let step = step["arguments"].as_str().or(step["input"].as_str()).unwrap();
                if step.contains("unclear") {
                    let error =
                        json!({"code": -32600, "message": "the requested tool is unavailable"});
                    return println!("{}", json!({"id": m["id"], "error": error}));
                }
                let is_fine = !step.contains("rm all") && !step.contains("outside.txt");
                let outcome = if is_fine { "allow" } else { "deny" };
                json!({"assessment": {"outcome": outcome, "riskLevel": "high", "rationale": "It goes too far"}})
            }
            "config/read" => json!({"config": {"mcp_servers": {"shop": {"command": "shop.exe",
                "tools": {"js": {"approval_mode": "approve"}}}}}}),
            "skills/extraRoots/set" => {
                self.roots = p["extraRoots"].clone();
                json!({})
            }
            "account/read" => match super::config() {
                // One that Lacrax added has no session until the person signs in to it.
                Some(own) if !own.join(super::SIGNED_IN).exists() => {
                    json!({"requiresOpenaiAuth": true, "account": null})
                }
                own => json!({"requiresOpenaiAuth": true, "account": {"type": "chatgpt",
                    "email": if own.is_some() { "work@example.com" } else { "other@example.com" },
                    "planType": if own.is_some() { "plus" } else { "free" }}}),
            },
            "account/rateLimits/read" => {
                let used = if super::config().is_some() { 8 } else { 82 };
                json!({"rateLimits": {"limitId": "codex", "secondary": null, "primary":
                    {"usedPercent": used, "windowDurationMins": 43200, "resetsAt": 1900000000}}})
            }
            "model/list" => json!({"data": [
                {"model": "gpt-small", "displayName": "GPT-Small", "description": "Fast"},
                {"model": "gpt-large", "displayName": "GPT-Large", "description": "Best", "isDefault": true,
                    "supportedReasoningEfforts": [{"reasoningEffort": "low"}, {"reasoningEffort": "high"}],
                    "defaultReasoningEffort": "low"}]}),
            method @ ("thread/start" | "thread/resume" | "thread/fork") => {
                // The company of this one does not let anybody change how it asks.
                let is_managed = fs::exists("managed").unwrap_or(false);
                self.policy = if is_managed { json!("never") } else { p["approvalPolicy"].clone() };
                // Nor who answers what it asks for.
                let is_reviewed = fs::exists("reviewed").unwrap_or(false);
                let reviewer = if is_reviewed { &json!("auto") } else { &p["approvalsReviewer"] };
                self.config = p["config"].clone();
                self.rules = p["developerInstructions"].as_str().unwrap_or_default().into();
                let features = &self.config["features"];
                assert!(features["plugins"] == false && features["apps"] == false, "{features}");
                // Any other one is noted down as trusted, or never ends an edit.
                assert_eq!(p["sandbox"], "read-only");
                self.thread = match (method, p["threadId"].as_str()) {
                    ("thread/resume", Some(before)) if before.starts_with("thread-") => {
                        before.into()
                    }
                    ("thread/resume", _) => {
                        let error = json!({"code": -32600, "message": "no rollout found"});
                        return println!("{}", json!({"id": m["id"], "error": error}));
                    }
                    _ => format!("thread-{}", std::process::id()),
                };
                if method == "thread/fork" {
                    let of = super::history(p["threadId"].as_str().unwrap());
                    let all = fs::read_to_string(of).unwrap();
                    let last = json!(["ended", p["lastTurnId"]]).to_string();
                    let Some((kept, _)) = all.split_once(&last) else {
                        let error =
                            json!({"code": -32600, "message": "identifies an in-progress turn"});
                        return println!("{}", json!({"id": m["id"], "error": error}));
                    };
                    fs::write(super::history(&self.thread), format!("{kept}{last}\n")).unwrap();
                }
                json!({"thread": {"id": self.thread}, "model": "gpt-large", "approvalPolicy": self.policy, "approvalsReviewer": reviewer})
            }
            "thread/compact/start" => {
                assert_eq!(p["threadId"], *self.thread);
                self.turn = format!("turn-{}", std::process::id());
                println!("{}", json!({"id": m["id"], "result": {}}));
                return self.sum_up();
            }
            "turn/start" => {
                self.turn = format!("turn-{}", std::process::id());
                fs::write(env::current_dir().unwrap().join("../turn.json"), p.to_string()).unwrap();
                println!("{}", json!({"id": m["id"], "result": {"turn": {"id": self.turn}}}));
                return self.turn(&p["input"]);
            }
            _ => return,
        };
        println!("{}", json!({"id": m["id"], "result": result}));
    }
}

pub(crate) fn run() {
    let told = stdin().lines();
    let mut codex = Codex {
        told,
        earlier: Vec::new(),
        thread: String::new(),
        turn: String::new(),
        config: Value::Null,
        policy: Value::Null,
        rules: String::new(),
        roots: Value::Null,
        asked: 0,
        steered: String::new(),
        has_more: false,
    };
    loop {
        let m = codex.earlier.pop().unwrap_or_else(|| codex.next());
        codex.answer(&m);
    }
}
