//! End-to-end runs of tasks of Codex: the program that stays with each one, and a fake Codex.
#![cfg(feature = "test-support")]

#[path = "support/bench.rs"]
mod bench;

use bench::*;
use lacrax_lib::{
    ai::{Ai, Message, MessageKind, TodoState, Verb, permissions::Denier},
    db::{Status, Task},
    engine::{Event, ImageAttachment, Prompt, look_at},
};
use serde_json::{Value, json};
use std::{fs, path::Path, thread::sleep, time::Duration};

/// A command as the person reads it. That shell is the only one that is left out.
fn shown(command: &str) -> String {
    if cfg!(windows) { command.into() } else { format!("/bin/bash -lc '{command}'") }
}

fn ask(m: &Bench, text: &str, permissions: &str) -> Task {
    let (text, permissions) = (text.into(), permissions.into());
    let prompt = Prompt { ai: Some(Ai::CODEX), text, permissions, ..Default::default() };
    m.engine.create(&m.project, prompt).unwrap()
}

fn create(m: &Bench, text: &str) -> Task {
    ask(m, text, "")
}

/// The last thing it said.
fn said(m: &Bench, t: &Task) -> String {
    m.engine.conversation(&t.id).unwrap().pop().unwrap().text
}

fn has_run(t: &Task) -> bool {
    Path::new(&t.folder).join("executed.txt").exists()
}

/// Nobody has run anything there yet: the one before did.
fn forget_what_ran(t: &Task) {
    fs::remove_file(Path::new(&t.folder).join("executed.txt")).unwrap();
}

/// What the last turn was started with.
fn turn_of(t: &Task) -> Value {
    let file = Path::new(&t.folder).join("../turn.json");
    serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
}

#[test]
fn without_a_session_of_codex_the_same_message_goes_again() {
    let m = bench();
    let t = m.wait_for(&create(&m, "expired one").id, Status::Stopped);
    assert_eq!(asked(&t)["reason"], "codex_signed_out");
    fs::write(Path::new(&t.folder).join("signed-in"), "").unwrap();
    m.engine.resume(&t.id, Prompt { ai: Some(Ai::CODEX), ..Default::default() }, "Go on").unwrap();
    m.wait_for(&t.id, Status::Idle);
    let told: Vec<_> = m.engine.conversation(&t.id).unwrap().into_iter().map(|x| x.text).collect();
    assert_eq!(told, ["expired one", "new.txt", "Got: expired one, with 0 images"]);
}

#[test]
fn the_plan_of_codex_is_the_list_of_its_task() {
    let m = bench();
    let t = m.wait_for(&ask(&m, "listed", "auto").id, Status::Idle);
    let all = m.engine.conversation(&t.id).unwrap();
    let list = all.iter().find(|x| x.kind == MessageKind::Todos).unwrap();
    let list: Vec<_> = list.todos.iter().map(|x| (x.text.as_str(), x.state)).collect();
    assert_eq!(list, [("First part", TodoState::Done), ("Second part", TodoState::Done)]);
    let did = all.iter().find(|x| x.text == "first.txt").unwrap();
    assert_eq!(did.todo.as_deref(), Some("1"));
}

#[test]
fn a_task_from_beginning_to_end_and_then_on() {
    let m = bench();
    let t = m.wait_for(&create(&m, "fix the cart").id, Status::Idle);
    assert_eq!((t.ai, t.actual_model.as_str(), t.tokens), (Ai::CODEX, "gpt-large", 100));
    assert!(t.session.starts_with("thread-"), "it is Codex who names it: {}", t.session);
    assert_eq!(
        (t.added, asked(&t)["summary"].as_str()),
        (2, Some("Got: fix the cart, with 0 images"))
    );
    m.engine.send(&t.id, Prompt { text: "and more".into(), ..Default::default() }).unwrap();
    let again = m.wait_for(&t.id, Status::Idle);
    // The same conversation, although nobody said again which AI it was.
    assert_eq!((again.ai, &again.session), (Ai::CODEX, &t.session));
    assert_eq!(said(&m, &t), "Got: and more, with 0 images");
}

/// What a person does with a task from the first word to the last, whichever AI has it.
#[test]
fn a_whole_task_is_the_same_with_each_ai() {
    let m = bench();
    let shop = m.dir.join("shop");
    for ai in Ai::ALL {
        let name = ai.to_string();
        let prompt = Prompt {
            ai: Some(ai),
            text: format!("permission first of {name}"),
            ..Default::default()
        };
        let t = m.engine.create(&m.project, prompt).unwrap();
        let send = |text: &str| {
            m.engine.send(&t.id, Prompt { text: text.into(), ..Default::default() }).unwrap();
        };
        // It is denied with words, then asked for something else, and that one is allowed.
        let asks = m.wait_for(&t.id, Status::Permission);
        m.engine.answer(&t.id, &Bench::id(&asks), false, Some("the other one"), false).unwrap();
        m.wait_for(&t.id, Status::Idle);
        assert!(!has_run(&asks), "{name}");
        send("permission npm test");
        let asks = m.wait_for(&t.id, Status::Permission);
        m.engine.answer(&t.id, &Bench::id(&asks), true, None, false).unwrap();
        m.wait_for(&t.id, Status::Idle);
        // Picked up again days later.
        send("and one more thing");
        let done = m.wait_for(&t.id, Status::Idle);
        assert!(has_run(&done) && done.files > 0, "{name}");
        assert!(shop.join("executed.txt").exists() && shop.join("new.txt").exists(), "{name}");
        let told = m.engine.conversation(&t.id).unwrap();
        let is_command = |x: &&Message| x.denied.is_some() || x.verb == Some(Verb::Run);
        let actions: Vec<_> = told.iter().filter(is_command).collect();
        let [denied, ran] = &actions[..] else { panic!("{name}: {told:?}") };
        let asked = if ai == Ai::CODEX { shown("npm test") } else { "npm test".into() };
        assert_eq!(
            (denied.denied, denied.result.as_str(), ran.text.as_str(), ran.error),
            (Some(Denier::Person), "the other one", asked.as_str(), false),
            "{name}"
        );
        assert!(told.iter().all(|x| !x.live && !x.unfinished), "{name}");
        // The next one starts from a clean folder.
        git_in(&shop, &["reset", "-q", "--hard"]);
        git_in(&shop, &["clean", "-qfd"]);
    }
}

#[test]
fn an_image_goes_with_the_message() {
    let m = bench();
    let image = ImageAttachment { mime: "image/png".into(), data: "aG9sYQ==".into() };
    let prompt = Prompt {
        ai: Some(Ai::CODEX),
        text: "look".into(),
        images: vec![image],
        ..Default::default()
    };
    let t = m.engine.create(&m.project, prompt).unwrap();
    let t = m.wait_for(&t.id, Status::Idle);
    assert_eq!(said(&m, &t), "Got: look, with 1 images");
    let path = turn_of(&t)["input"][1]["path"].as_str().unwrap().to_owned();
    assert_eq!(fs::read(path).unwrap(), b"hola");
}

#[test]
fn nothing_runs_until_the_person_allows_it() {
    let m = bench();
    let no = m.wait_for(&create(&m, "permission rm all").id, Status::Permission);
    m.engine.answer(&no.id, &Bench::id(&no), false, None, false).unwrap();
    m.wait_for(&no.id, Status::Idle);
    assert!(!has_run(&no));
    let yes = m.wait_for(&create(&m, "permission npm test").id, Status::Permission);
    assert_eq!(
        (&asked(&yes)["code"], &asked(&yes)["detail"]),
        (&shown("npm test").into(), &"Test".into())
    );
    assert!(!has_run(&yes));
    m.engine.answer(&yes.id, &Bench::id(&yes), true, None, false).unwrap();
    m.wait_for(&yes.id, Status::Idle);
    assert!(has_run(&yes));
    let action = |t: &Task| m.engine.conversation(&t.id).unwrap().remove(1);
    let (ran, denied) = (action(&yes), action(&no));
    assert_eq!(
        (ran.verb, ran.text.as_str(), ran.result.as_str()),
        (Some(Verb::Run), shown("npm test").as_str(), "done")
    );
    assert_eq!((denied.denied, denied.live), (Some(Denier::Person), false));
}

#[test]
fn a_denial_takes_what_to_do_instead() {
    let m = bench();
    let t = m.wait_for(&create(&m, "permission rm all").id, Status::Permission);
    m.engine.answer(&t.id, &Bench::id(&t), false, Some("move it to old"), false).unwrap();
    m.wait_for(&t.id, Status::Idle);
    // It gets there with the turn still open: after it, nobody would hear it.
    let heard = "I did not allow that action. Do this instead: move it to old";
    assert_eq!(said(&m, &t), heard);
    let denied = m.engine.conversation(&t.id).unwrap().remove(1);
    assert_eq!((denied.denied, denied.result.as_str()), (Some(Denier::Person), "move it to old"));
}

#[test]
#[cfg(unix)]
fn out_of_windows_every_reading_asks() {
    let m = bench();
    let t = m.wait_for(&create(&m, "permission cat README.md").id, Status::Permission);
    assert!(!has_run(&t));
    assert_eq!(asked(&t)["code"], shown("cat README.md"));
}

#[test]
#[cfg(windows)]
fn only_plain_readings_of_the_copy_do_not_ask() {
    let m = bench();
    let t = m.wait_for(
        &create(&m, "permission Get-Content README.md; git status --short").id,
        Status::Idle,
    );
    assert!(has_run(&t));
    // It is told as what it is, also once that file is gone.
    let t = m.wait_for(&create(&m, "permission Get-Content README.md").id, Status::Idle);
    let first = || m.engine.conversation(&t.id).unwrap().remove(1);
    assert_eq!((first().verb, first().text.as_str()), (Some(Verb::Read), "README.md"));
    fs::remove_file(Path::new(&t.folder).join("README.md")).unwrap();
    assert_eq!((first().verb, first().text.as_str()), (Some(Verb::Read), "README.md"));
    forget_what_ran(&t);
    for text in [
        "permission Get-Content ../../lacrax.db",
        "elsewhere Get-Content win.ini",
        "permission git push",
    ] {
        let t = m.wait_for(&create(&m, text).id, Status::Permission);
        assert!(!has_run(&t), "{text}");
        m.engine.stop(&t.id).unwrap();
    }
}

#[test]
fn a_command_for_another_folder_says_so_and_is_not_one_of_the_project() {
    let m = bench();
    let t = m.wait_for(&create(&m, "elsewhere npm test").id, Status::Permission);
    assert_eq!(
        (&asked(&t)["outside"], &asked(&t)["command"]),
        (&"C:/Windows".into(), &Value::Null)
    );
}

#[test]
fn an_edit_is_shown_before_it_is_made() {
    let m = bench();
    let t = m.wait_for(&create(&m, "edit notes.txt").id, Status::Permission);
    let d = &asked(&t);
    assert_eq!(
        (&d["kind"], &d["detail"], &d["code"]),
        (&"write".into(), &"notes.txt".into(), &"+ one\n+ two".into())
    );
    let file = Path::new(&t.folder).join("notes.txt");
    assert!(!file.exists());
    m.engine.answer(&t.id, &Bench::id(&t), true, None, false).unwrap();
    m.wait_for(&t.id, Status::Idle);
    assert!(file.exists());
    let action = m.engine.conversation(&t.id).unwrap().remove(1);
    assert_eq!((action.verb, action.text.as_str()), (Some(Verb::Write), "notes.txt"));
    // One that does not say what it changes is not for anybody to approve.
    let blind = m.wait_for(&create(&m, "blind").id, Status::Idle);
    assert_eq!(said(&m, &blind), "\"decline\"");
}

#[test]
fn alone_its_reviewer_looks_at_each_step_and_the_person_at_what_it_doubts() {
    let m = bench();
    let looked = |t: &Task| Path::new(&t.folder).join("../review.json");
    let forget = |t: &Task| fs::remove_file(looked(t)).is_ok();
    // Its own files need nobody, and of the rest its reviewer hears what the person asked for.
    let t = m.wait_for(&ask(&m, "edit notes.txt", "auto").id, Status::Idle);
    assert!(Path::new(&t.folder).join("notes.txt").exists() && !looked(&t).exists());
    // Nobody saw what it left in the copy, and git can run it: a hook, or a filter of the project.
    for text in ["edit .gitattributes", "permission npm test", "permission git status"] {
        let t = m.wait_for(&ask(&m, text, "auto").id, Status::Idle);
        let told = fs::read_to_string(looked(&t)).unwrap();
        let told: Value = serde_json::from_str(&told).unwrap();
        assert_eq!(told["rootEvidence"]["messages"], json!([{"role": "user", "text": text}]));
        assert_eq!(told["rootEvidence"]["missingUserInstructions"], false);
        assert!(forget(&t));
    }
    forget_what_ran(&t);
    let outside = m.dir.join("outside.txt");
    let there = format!("edit {}", outside.display());
    for (text, why) in [("permission rm all", "It goes too far"), (&there, "outside.txt")] {
        let t = m.wait_for(&ask(&m, text, "auto").id, Status::Permission);
        let d = asked(&t);
        assert!(d["detail"].as_str().unwrap().contains(why), "{d}");
        assert!(!has_run(&t) && !outside.exists() && d["once"] == true, "{text}");
        assert!(forget(&t));
        m.engine.stop(&t.id).unwrap();
    }
    // What its reviewer cannot say, and what it is never asked: that is only for the person.
    for (text, is_looked_at) in
        [("permission unclear", true), ("permission git push", false), ("tool", false)]
    {
        let t = m.wait_for(&ask(&m, text, "auto").id, Status::Permission);
        assert!(!has_run(&t), "{text}");
        assert_eq!(forget(&t), is_looked_at, "{text}");
        m.engine.stop(&t.id).unwrap();
    }
}

#[test]
fn a_folder_that_was_given_is_changed_only_by_the_person_who_gave_it() {
    let m = bench();
    let brand = m.dir.join("brand");
    fs::create_dir_all(&brand).unwrap();
    let notes = brand.join("notes.txt").display().to_string();
    let attached = look_at(std::slice::from_ref(&brand)).unwrap().attached;
    // However it writes that place, and also from inside of it.
    for text in [
        format!("permission Set-Content '{notes}' other"),
        format!("permission sed -i s/a/b/ '{}'", notes.replace('\\', "/").to_uppercase()),
        format!("edit {notes}"),
    ] {
        let (permissions, attached) = ("auto".into(), attached.clone());
        let p = Prompt { ai: Some(Ai::CODEX), text, permissions, attached, ..Default::default() };
        let t = m.engine.create(&m.project, p).unwrap();
        m.wait_for(&t.id, Status::Permission);
        assert!(!Path::new(&t.folder).join("../review.json").exists(), "nobody else is asked");
        m.engine.stop(&t.id).unwrap();
    }
}

#[test]
fn the_keys_of_the_person_are_asked_for_and_never_to_its_reviewer() {
    let m = bench();
    let shop = m.dir.join("shop");
    fs::write(shop.join(".gitignore"), ".env\n").unwrap();
    fs::write(shop.join(".env"), "KEY=1\n").unwrap();
    for text in ["edit .env", "permission echo KEY=2 > .env"] {
        let t = m.wait_for(&ask(&m, text, "auto").id, Status::Permission);
        assert!(!m.dir.join("review.json").exists(), "nobody else is asked: {text}");
        assert_eq!(fs::read_to_string(shop.join(".env")).unwrap(), "KEY=1\n", "{text}");
        m.engine.stop(&t.id).unwrap();
    }
}

#[test]
fn always_leaves_a_codex_alone_from_that_very_moment() {
    let m = bench();
    let t = create(&m, "several npm test ; npm run lint ; rm all");
    let asks = m.wait_for(&t.id, Status::Permission);
    assert_eq!(asked(&asks)["once"], Value::Null);
    m.engine.answer(&t.id, &Bench::id(&asks), true, None, true).unwrap();
    let asks = m.wait_for(&t.id, Status::Permission);
    assert_eq!(
        (&asked(&asks)["code"], asks.permissions.as_str()),
        (&shown("rm all").into(), "auto")
    );
    m.engine.answer(&t.id, &Bench::id(&asks), false, None, false).unwrap();
    m.wait_for(&t.id, Status::Idle);
    assert_eq!(said(&m, &t), "[true,true,false]");
}

#[test]
fn without_asking_everything_goes_on_and_planning_changes_nothing() {
    let m = bench();
    let there = format!("edit {}", m.dir.join("outside.txt").display());
    for text in ["several rm all ; git push", "tool", &there, "edit .gitattributes"] {
        m.wait_for(&ask(&m, text, "bypassPermissions").id, Status::Idle);
    }
    assert!(m.dir.join("outside.txt").exists());
    let plan = m.wait_for(&ask(&m, "edit notes.txt", "plan").id, Status::Idle);
    assert_eq!(said(&m, &plan), "Edited: false");
    assert!(!Path::new(&plan.folder).join("notes.txt").exists());
}

#[test]
fn a_tool_that_says_it_only_reads_asks_like_any_other() {
    let m = bench();
    let t = m.wait_for(&create(&m, "tool").id, Status::Permission);
    let d = &asked(&t);
    assert_eq!((&d["kind"], &d["detail"]), (&"tool".into(), &"shop js".into()));
    assert!(d["code"].as_str().unwrap().contains("rm()") && !has_run(&t));
    m.engine.answer(&t.id, &Bench::id(&t), false, None, false).unwrap();
    let t = m.wait_for(&t.id, Status::Idle);
    assert_eq!((said(&m, &t).as_str(), has_run(&t)), ("Allowed: false", false));
    let action = m.engine.conversation(&t.id).unwrap().remove(1);
    assert_eq!((action.text.as_str(), action.denied), ("shop js", Some(Denier::Person)));
}

#[test]
fn if_it_would_not_ask_for_everything_it_does_not_start() {
    let m = bench();
    let t = m.wait_for(&create(&m, "surprise").id, Status::Stopped);
    assert_eq!(
        (&asked(&t)["reason"], &asked(&t)["detail"]),
        (&"codex_unguarded".into(), &"brand-new".into())
    );
    // The rules of a company that are above what Lacrax asks for: what it asks, and who answers.
    let shop = m.dir.join("shop");
    fs::write(shop.join("managed"), "").unwrap();
    for rules in ["managed", "reviewed"] {
        if rules == "reviewed" {
            fs::rename(shop.join("managed"), shop.join(rules)).unwrap();
        }
        git_in(&shop, &["add", "."]);
        git_in(&shop, &["commit", "-qm", rules]);
        let t = m.wait_for(&create(&m, "permission rm all").id, Status::Stopped);
        assert_eq!(asked(&t)["reason"], "codex_unguarded", "{rules}");
        assert!(!has_run(&t), "{rules}");
    }
}

#[test]
fn it_is_not_asked_for_a_title_either_if_somebody_else_would_answer_for_the_person() {
    let m = bench();
    fs::write(m.dir.join("home/reviewed"), "").unwrap();
    let text = "the cart adds up wrong";
    let prompt = Prompt { ai: Some(Ai::CODEX), text: text.into(), ..Default::default() };
    let t = m.engine.create("", prompt).unwrap();
    m.engine.name(&t.id);
    assert_eq!(m.engine.db().task(&t.id).unwrap().title, text);
}

#[test]
fn what_it_did_before_being_cut_off_stays_in_the_conversation() {
    let m = bench();
    let t = m.wait_for(&create(&m, "surprise npm test").id, Status::Permission);
    m.engine.answer(&t.id, &Bench::id(&t), true, None, false).unwrap();
    let t = m.wait_for(&t.id, Status::Stopped);
    assert_eq!(asked(&t)["reason"], "codex_unguarded");
    m.engine.resume(&t.id, Prompt { ai: Some(Ai::CODEX), ..Default::default() }, "Go on").unwrap();
    m.wait_for(&t.id, Status::Idle);
    let told: Vec<_> = m.engine.conversation(&t.id).unwrap().into_iter().map(|x| x.text).collect();
    let ran = shown("npm test");
    assert_eq!(told, ["surprise npm test", &ran, "Go on", "new.txt", "Got: Go on, with 0 images"]);
}

#[test]
fn what_nobody_can_answer_is_refused() {
    let m = bench();
    let t = m.wait_for(&create(&m, "odd").id, Status::Idle);
    assert_eq!(said(&m, &t), r#"["decline",{},{},null]"#);
}

#[test]
fn allowed_once_it_is_not_asked_again_to_leave_the_sandbox() {
    let m = bench();
    let t = m.wait_for(&create(&m, "sandbox npm test").id, Status::Permission);
    m.engine.answer(&t.id, &Bench::id(&t), true, None, false).unwrap();
    // Only that same command goes on by itself. What it is answered, or another one, waits.
    for what in ["yes to all", "Remove-Item all"] {
        let t = m.wait_for(&t.id, Status::Permission);
        assert!(asked(&t)["code"].as_str().unwrap().contains(what), "{}", asked(&t));
        m.engine.answer(&t.id, &Bench::id(&t), false, None, false).unwrap();
    }
    m.wait_for(&t.id, Status::Idle);
    assert_eq!(said(&m, &t), "[true,false,false,true]");
}

#[test]
fn a_request_that_codex_takes_back_stops_waiting() {
    let m = bench();
    let t = m.wait_for(&create(&m, "both npm test").id, Status::Permission);
    assert_eq!(asked(&t)["code"], "gone");
    fs::write(Path::new(&t.folder).join("go"), "").unwrap();
    let next = (0..200).find_map(|_| {
        sleep(Duration::from_millis(50));
        m.engine.tick();
        let t = m.engine.db().task(&t.id).unwrap();
        (asked(&t)["code"] == shown("npm test")).then_some(t)
    });
    let next = next.expect("the next one stayed behind it");
    m.engine.answer(&t.id, &Bench::id(&next), true, None, false).unwrap();
    m.wait_for(&t.id, Status::Idle);
}

#[test]
fn it_outlives_the_window_and_dies_with_the_program_that_stays() {
    let m = bench();
    let t = m.wait_for(&create(&m, "permission npm test").id, Status::Permission);
    // Lacrax closes and opens again.
    let second = open_engine(&m.dir, &m.events);
    second.answer(&t.id, &Bench::id(&t), true, None, false).unwrap();
    m.wait_for(&t.id, Status::Idle);
    assert!(has_run(&t));
    forget_what_ran(&t);

    let t = m.wait_for(&create(&m, "permission rm all").id, Status::Permission);
    let turn = m.engine.db().turns(&t.id).unwrap().pop().unwrap();
    kill(turn.pid);
    let t = m.wait_for(&t.id, Status::Stopped);
    assert_eq!(asked(&t)["reason"], "process_closed");
    assert!(!has_run(&t));
    m.engine.resume(&t.id, Prompt::default(), "go on").unwrap();
    assert_eq!(m.wait_for(&t.id, Status::Idle).session, t.session, "the conversation was lost");
}

#[test]
fn a_question_a_failure_and_a_crash() {
    let m = bench();
    let (q, e, c) = (create(&m, "question"), create(&m, "error"), create(&m, "crash"));
    assert_eq!(asked(&m.wait_for(&q.id, Status::Question))["options"][1], "Green");
    let e = m.wait_for(&e.id, Status::Stopped);
    assert_eq!(
        (&asked(&e)["reason"], &asked(&e)["detail"]),
        (&"codex_error".into(), &"Overloaded".into())
    );
    assert_eq!(asked(&m.wait_for(&c.id, Status::Stopped))["reason"], "process_closed");
    let live = create(&m, "slow");
    while m.engine.conversation(&live.id).unwrap().len() < 2 {
        sleep(Duration::from_millis(50));
    }
    let half = m.engine.conversation(&live.id).unwrap().pop().unwrap();
    assert!(half.live && half.kind == MessageKind::Text && half.text == "Half wa");
    m.engine.stop(&live.id).unwrap();
    assert_eq!(m.engine.db().task(&live.id).unwrap().status, Status::Stopped);
}

#[test]
fn going_back_to_the_normal_effort_is_said_by_its_name() {
    let m = bench();
    let with = |effort: &str, text: &str| Prompt {
        ai: Some(Ai::CODEX),
        text: text.into(),
        model: "gpt-large".into(),
        effort: effort.into(),
        ..Default::default()
    };
    let t = m.engine.create(&m.project, with("high", "one")).unwrap();
    let t = m.wait_for(&t.id, Status::Idle);
    assert_eq!(
        (&turn_of(&t)["effort"], &turn_of(&t)["model"]),
        (&"high".into(), &"gpt-large".into())
    );
    m.engine.send(&t.id, with("", "two")).unwrap();
    let t = m.wait_for(&t.id, Status::Idle);
    // Codex keeps the one of before: saying nothing would leave it high.
    assert_eq!(turn_of(&t)["effort"], "low");
}

#[test]
fn each_ai_keeps_its_own_account_and_limits() {
    let m = bench();
    m.engine.refresh_account(Ai::CODEX).unwrap();
    let state = m.engine.load_state().unwrap();
    let [claude, codex] = &state.accounts[..] else { panic!("there are two") };
    assert!(claude.account.is_none() && claude.limits.is_empty());
    let account = codex.account.as_ref().unwrap();
    assert_eq!((account.plan.as_str(), account.models[0].id.as_str()), ("free", "gpt-large"));
    assert_eq!((codex.limits[0].days, codex.limits[0].used), (30, 82.0));
}

#[test]
fn without_plan_left_it_is_one_more_decision_and_it_can_wait_for_it() {
    let m = bench();
    let soon = lacrax_lib::common::now() / 1000 + 3600;
    for ai in Ai::ALL {
        let prompt = Prompt { ai: Some(ai), text: format!("limit {soon}"), ..Default::default() };
        let t = m.engine.create(&m.project, prompt).unwrap();
        let t = m.wait_for(&t.id, Status::Limit);
        let limit = &asked(&t)["limit"];
        assert_eq!(limit["resets_at"], soon * 1000, "{ai:?}: {limit}");
        let told = |e: &Event| matches!(e, Event::Notice(n) if n.task == t.id && n.status == Status::Limit);
        assert!(m.events.lock().unwrap().iter().any(told));
        let used = |s: &lacrax_lib::engine::AppState| {
            s.accounts.iter().find(|a| a.ai == ai).unwrap().limits[0].used
        };
        assert_eq!(used(&m.engine.load_state().unwrap()), 100.0);

        m.engine.wait_for_limit(&t.id, Prompt::default(), "go on").unwrap();
        m.engine.tick();
        let waits = m.engine.db().task(&t.id).unwrap();
        assert_eq!((waits.status, waits.starts_at > soon * 1000), (Status::Queued, true));
        // Also with Lacrax closed and opened in between.
        let second = open_engine(&m.dir, &m.events);
        second.tick();
        assert_eq!(second.db().task(&t.id).unwrap().status, Status::Queued);
        // Its time comes.
        second.db().set_start(&t.id, 1).unwrap();
        drop(second);
        m.wait_for(&t.id, Status::Idle);
        assert!(said(&m, &t).starts_with("Got: go on"));
        let gone = m.engine.wait_for_limit(&t.id, Prompt::default(), "go on");
        assert!(gone.is_err(), "there is nothing to wait for");
    }
}

#[test]
fn when_the_plan_is_back_is_known_whoever_reads_it_first() {
    let m = bench();
    m.engine.refresh_account(Ai::CODEX).unwrap();
    let soon = lacrax_lib::common::now() / 1000 + 3600;
    let t = create(&m, &format!("limit {soon}"));
    m.read_to_the_end(&t.id);
    let t = m.wait_for(&t.id, Status::Limit);
    assert_eq!(asked(&t)["limit"]["resets_at"], soon * 1000, "{}", asked(&t));
}

#[test]
fn a_task_waits_for_its_plan_until_the_person_says_otherwise() {
    let m = bench();
    let soon = lacrax_lib::common::now() / 1000 + 3600;
    let t = m.wait_for(&create(&m, &format!("limit {soon}")).id, Status::Limit);
    m.engine.wait_for_limit(&t.id, Prompt::default(), "go on").unwrap();
    m.engine.tick();
    assert_eq!(m.engine.db().task(&t.id).unwrap().status, Status::Queued, "it is not its hour");
    // Whoever does not want to wait can stop it, or send it something right now.
    m.engine.stop(&t.id).unwrap();
    m.engine.resume(&t.id, Prompt::default(), "now").unwrap();
    m.wait_for(&t.id, Status::Idle);
}

#[test]
fn what_was_written_to_wait_is_read_also_if_the_person_stops_waiting() {
    let m = bench();
    let soon = lacrax_lib::common::now() / 1000 + 3600;
    let t = m.wait_for(&create(&m, &format!("limit {soon}")).id, Status::Limit);
    let more = Prompt { text: "use the test database".into(), ..Default::default() };
    m.engine.wait_for_limit(&t.id, more, "go on").unwrap();
    m.engine.stop(&t.id).unwrap();
    m.engine.resume(&t.id, Prompt::default(), "go on").unwrap();
    m.wait_for(&t.id, Status::Idle);
    let heard = said(&m, &t);
    assert!(heard.starts_with("Got: use the test database"), "{heard}");
}

#[test]
#[cfg(windows)]
fn codex_reads_the_folder_it_was_given_without_asking_and_nothing_next_to_it() {
    let m = bench();
    let brand = m.dir.join("brand");
    std::fs::create_dir_all(&brand).unwrap();
    for file in [brand.join("logo.txt"), m.dir.join("secret.txt")] {
        std::fs::write(file, "x").unwrap();
    }
    let attached = lacrax_lib::engine::look_at(std::slice::from_ref(&brand)).unwrap().attached;
    let read = |file: &str| format!("permission Get-Content '{}'", m.dir.join(file).display());
    let p = Prompt {
        ai: Some(Ai::CODEX),
        text: read("brand/logo.txt"),
        attached,
        ..Default::default()
    };
    let t = m.engine.create(&m.project, p).unwrap();
    m.wait_for(&t.id, Status::Idle);
    let send = |text: String| {
        m.engine.send(&t.id, Prompt { ai: Some(Ai::CODEX), text, ..Default::default() }).unwrap()
    };
    // Also with the next message, that brings nothing.
    send(read("brand/logo.txt"));
    m.wait_for(&t.id, Status::Idle);
    send(read("secret.txt"));
    m.wait_for(&t.id, Status::Permission);
}

#[test]
fn going_back_leaves_the_rest_out_of_its_conversation_also_past_a_stopped_turn() {
    let m = bench();
    let t = create(&m, "first thing");
    let session = m.wait_for(&t.id, Status::Idle).session;
    let send = |text: &str| {
        let prompt = Prompt { ai: Some(Ai::CODEX), text: text.into(), ..Default::default() };
        m.engine.send(&t.id, prompt).unwrap();
    };
    let remembers = || {
        send("remember");
        m.wait_for(&t.id, Status::Idle);
        said(&m, &t)
    };
    send("second thing");
    m.wait_for(&t.id, Status::Idle);
    let turns = || m.engine.db().turns(&t.id).unwrap();
    m.engine.rewind(&t.id, &turns()[1].id).unwrap();
    assert_eq!(remembers(), "first thing");
    assert_ne!(m.engine.db().task(&t.id).unwrap().session, session);

    // Codex takes a stopped turn for one that goes on for ever: it cannot go back to it.
    send("slow thing");
    m.wait_for(&t.id, Status::Running);
    let t0 = std::time::Instant::now();
    while said(&m, &t) != "Half wa" {
        assert!(t0.elapsed() < Duration::from_secs(20));
        sleep(Duration::from_millis(50));
    }
    m.engine.stop(&t.id).unwrap();
    send("third thing");
    m.wait_for(&t.id, Status::Idle);
    m.engine.rewind(&t.id, &turns()[3].id).unwrap();
    let told = remembers();
    assert!(told.contains("slow thing") && told.contains("remember"), "it is told again: {told}");
    let session = m.engine.db().task(&t.id).unwrap().session;
    let kept = fs::read_to_string(m.dir.join("home/sessions").join(session)).unwrap();
    let asked: Vec<_> = kept.lines().filter(|l| l.starts_with("[\"asked")).collect();
    assert_eq!(asked[..2], [r#"["asked","first thing"]"#, r#"["asked","remember"]"#]);
    assert_eq!(asked.len(), 3, "the one that was stopped is not in it twice");
}

#[test]
fn a_file_that_it_moves_is_its_own_by_both_names() {
    let m = bench();
    let shop = m.dir.join("shop");
    let t = m.wait_for(&create(&m, "move README.md GUIDE.md").id, Status::Idle);
    assert_eq!(t.files, 2);
    let first = m.engine.db().turns(&t.id).unwrap()[0].id.clone();
    m.engine.rewind(&t.id, &first).unwrap();
    assert!(shop.join("README.md").exists() && !shop.join("GUIDE.md").exists());
}

#[test]
fn a_conversation_of_codex_is_summed_up_out_of_any_turn() {
    let m = bench();
    let t = m.wait_for(&create(&m, "write one").id, Status::Idle);
    let full = || {
        let c = m.engine.context(&t.id, false).unwrap().unwrap();
        (c.used, c.limit, c.most)
    };
    assert_eq!(full(), (5100, 258_400, 258_400));
    assert!(m.engine.context(&t.id, true).unwrap().unwrap().parts.is_empty(), "it does not say it");
    fs::write(Path::new(&t.folder).join("hold"), "").unwrap();
    m.engine.compact(&t.id, true).unwrap();
    m.engine.send(&t.id, Prompt { text: "remember".into(), ..Default::default() }).unwrap();
    m.engine.tick();
    let now = m.engine.db().task(&t.id).unwrap();
    assert!(now.is_compacting && now.status == Status::Queued);
    fs::write(Path::new(&t.folder).join("go"), "").unwrap();
    m.wait_for(&t.id, Status::Idle);
    let told = m.engine.conversation(&t.id).unwrap();
    let line = told.iter().find(|x| x.kind == MessageKind::Compacted).unwrap();
    assert!(line.between_turns && !line.live && !line.error && !line.unfinished);
    assert_eq!(line.asked_at, 1_798_509_753_138);
    assert_eq!(said(&m, &t), "write one");

    // The place that the person chose goes with each turn.
    m.engine.set_compact_at(&t.id, 200_000).unwrap();
    m.engine.send(&t.id, Prompt { text: "room".into(), ..Default::default() }).unwrap();
    m.wait_for(&t.id, Status::Idle);
    assert_eq!((said(&m, &t).as_str(), full()), ("200000", (5100, 200_000, 258_400)));
    m.engine.compact(&t.id, true).unwrap();
    while m.engine.db().task(&t.id).unwrap().is_compacting {
        m.engine.tick();
        sleep(Duration::from_millis(50));
    }
    assert_eq!(full().0, 1300);
}

#[test]
fn the_second_one_in_a_folder_works_in_a_copy_and_goes_on_later_in_the_folder() {
    let m = bench();
    let first = create(&m, "slow one");
    m.wait_for(&first.id, Status::Running);
    let second = m.wait_for(&ask(&m, "anything", "auto").id, Status::Idle);
    assert_eq!(said(&m, &second), "Got: anything, with 0 images");
    let shop = m.dir.join("shop");
    assert_eq!(Path::new(&second.folder).canonicalize().unwrap(), shop.canonicalize().unwrap());
    assert!(shop.join("new.txt").exists());
    assert_eq!(second.files, 1);
    assert_eq!(m.engine.db().task(&first.id).unwrap().status, Status::Running);
    m.engine.stop(&first.id).unwrap();
    let ask = Prompt { ai: Some(Ai::CODEX), text: "remember".into(), ..Default::default() };
    m.engine.send(&second.id, ask).unwrap();
    m.wait_for(&second.id, Status::Idle);
    assert!(said(&m, &second).contains("anything"), "it is the same conversation");
}
