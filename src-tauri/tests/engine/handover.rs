//! Another AI goes on in the middle of a conversation.
use super::*;

fn says(m: &Bench, t: &Task, ai: Ai, text: &str) -> Task {
    let model = format!("model-of-{}", ai.as_str());
    let p = Prompt { ai: Some(ai), model, text: text.into(), ..Default::default() };
    m.engine.send(&t.id, p).unwrap();
    m.wait_for(&t.id, Status::Idle)
}

fn told(m: &Bench, t: &Task) -> String {
    let turn = m.engine.db().last_turn(&t.id).unwrap().unwrap();
    fs::read_to_string(m.dir.join("home/runs").join(turn.id).join("instruction.txt")).unwrap()
}

/// Who said that it answers from there on, and after which message.
fn switches(m: &Bench, t: &Task) -> Vec<(Ai, String)> {
    let said = m.engine.conversation(&t.id).unwrap();
    let at = said.iter().enumerate().filter(|(_, x)| x.kind == MessageKind::Switched);
    at.map(|(i, x)| (x.by.unwrap(), said[i - 1].text.clone())).collect()
}

#[test]
fn the_one_that_comes_reads_all_that_was_said_and_done() {
    let m = bench();
    let t = m.create("ran npm test");
    m.wait_for(&t.id, Status::Idle);
    let t = says(&m, &t, Ai::Codex, "what is left?");
    assert_eq!((t.ai, t.model.as_str()), (Ai::Codex, "model-of-codex"));
    let told = told(&m, &t);
    for said in [
        "# The person\n\nran npm test",
        "# Claude\n- Ran npm test",
        "It works.",
        "now:]\n\nwhat is left?",
    ] {
        assert!(told.contains(said), "{said:?} is not in:\n{told}");
    }
    assert!(!told.contains("CHANGED:"), "that line is only for Lacrax");
    // By its name, as the person knows it, and who reads this is told which one it is.
    assert!(told.starts_with("[Until now Claude has answered"), "{told}");
    assert!(told.contains("it is you, Codex") && !told.contains("another AI"), "{told}");
    // What the person wrote is as they wrote it, and there it says who answers from then on.
    let turns = m.engine.db().turns(&t.id).unwrap();
    assert_eq!(turns[1].instruction, "what is left?");
    assert_eq!(turns.iter().map(|x| x.ai).collect::<Vec<_>>(), [Ai::Claude, Ai::Codex]);
    assert_eq!(switches(&m, &t), [(Ai::Codex, "what is left?".to_owned())]);
    // What the first one said is still read as its own.
    let said = m.engine.conversation(&t.id).unwrap();
    assert!(said.iter().any(|x| x.verb == Some(Verb::Run) && x.text == "npm test"));
    // From then on it goes on with its own conversation, and is told nothing again.
    let t = says(&m, &t, Ai::Codex, "and now?");
    assert_eq!(self::told(&m, &t).trim(), "and now?");
    assert_eq!(switches(&m, &t).len(), 1);
}

#[test]
fn the_one_that_comes_back_goes_on_from_where_it_was_and_reads_what_it_missed() {
    let m = bench();
    let t = m.create("first thing");
    let session = m.wait_for(&t.id, Status::Idle).session;
    let t = says(&m, &t, Ai::Codex, "second thing");
    assert_ne!(t.session, session);
    let t = says(&m, &t, Ai::Claude, "remember");
    let told = told(&m, &t);
    assert!(told.starts_with("[Since your last answer here Codex has gone on"), "{told}");
    assert!(told.contains("it is you again, Claude") && !told.contains("another AI"), "{told}");
    assert!(told.contains("second thing") && !told.contains("first thing"), "{told}");
    // Its own conversation has what it was asked for before, and it was not told twice.
    let said = m.engine.conversation(&t.id).unwrap();
    assert!(
        said.iter().any(|x| x.text == "first thing" && x.kind == MessageKind::Text),
        "{said:#?}"
    );
    assert_eq!(switches(&m, &t).iter().map(|x| x.0).collect::<Vec<_>>(), [Ai::Codex, Ai::Claude]);
}

#[test]
fn the_window_knows_how_each_one_was_the_last_time_that_it_answered() {
    let m = bench();
    let before = |id: &str| {
        let task = m.engine.load_state().unwrap().tasks.into_iter().find(|x| x.id == id).unwrap();
        task.before.into_iter().map(|x| (x.ai, x.model, x.effort)).collect::<Vec<_>>()
    };
    let (model, effort) = ("haiku".into(), "high".into());
    let p = Prompt { model, effort, text: "first thing".into(), ..Default::default() };
    let t = m.engine.create(&m.project, p).unwrap();
    m.wait_for(&t.id, Status::Idle);
    assert!(before(&t.id).is_empty(), "nobody else has answered in it");
    let t = says(&m, &t, Ai::Codex, "second thing");
    assert_eq!(before(&t.id), [(Ai::Claude, "haiku".into(), "high".into())]);
    // The last time, and not the first one.
    let t = says(&m, &t, Ai::Claude, "third thing");
    assert_eq!(before(&t.id), [(Ai::Codex, "model-of-codex".into(), String::new())]);
    let t = says(&m, &t, Ai::Codex, "fourth thing");
    assert_eq!(before(&t.id), [(Ai::Claude, "model-of-claude".into(), String::new())]);
    // What was put aside is out of the conversation, and so is who answered there.
    let turn = m.engine.db().turns(&t.id).unwrap()[1].id.clone();
    m.engine.rewind(&t.id, &turn).unwrap();
    assert!(before(&t.id).is_empty());
}

#[test]
fn a_message_for_another_ai_waits_for_the_one_at_work_to_end() {
    let m = bench();
    let t = m.create("waits All set");
    m.wait_for(&t.id, Status::Running);
    let p = Prompt { ai: Some(Ai::Codex), text: "check it".into(), ..Default::default() };
    m.engine.send_at_work(&t.id, p).unwrap();
    let waiting = m.engine.conversation(&t.id).unwrap().pop().unwrap();
    assert!(waiting.waiting.is_some() && waiting.goes_next, "the one at work never reads it");
    fs::write(m.dir.join("shop/go"), "").unwrap();
    let t = m.wait_for(&t.id, Status::Idle);
    assert_eq!(t.ai, Ai::Codex);
    assert!(told(&m, &t).contains("All set") && told(&m, &t).ends_with("check it"));
}

#[test]
fn with_no_plan_left_another_one_goes_on_with_what_was_asked() {
    let m = bench();
    let t = m.create("limit");
    m.wait_for(&t.id, Status::Limit);
    let p = Prompt { ai: Some(Ai::Codex), ..Default::default() };
    m.engine.resume(&t.id, p, "Go on from where you left off.").unwrap();
    let t = m.wait_for(&t.id, Status::Idle);
    let told = told(&m, &t);
    assert!(told.contains("# The person\n\nlimit"), "{told}");
    assert!(told.contains("It was stopped here") && told.ends_with("left off."), "{told}");
}

#[test]
fn going_back_gives_the_conversation_back_to_whoever_had_it() {
    let m = bench();
    let p = Prompt { model: "opus".into(), text: "write a.txt one".into(), ..Default::default() };
    let t = m.engine.create(&m.project, p).unwrap();
    let before = m.wait_for(&t.id, Status::Idle);
    let t = says(&m, &t, Ai::Codex, "second thing");
    let turn = m.engine.db().turns(&t.id).unwrap()[1].id.clone();
    m.engine.rewind(&t.id, &turn).unwrap();
    let back = m.engine.db().task(&t.id).unwrap();
    assert_eq!(
        (back.ai, back.model.as_str(), &back.session),
        (Ai::Claude, "opus", &before.session)
    );
    let said = says(&m, &t, Ai::Claude, "remember");
    assert!(switches(&m, &said).is_empty());
    // And what was put aside comes back with the one that did it.
    let turn = m.engine.db().turns(&t.id).unwrap()[1].id.clone();
    m.engine.rewind(&t.id, &turn).unwrap();
    let aside = m.engine.db().rewinds(&t.id).unwrap()[0].id.clone();
    m.engine.recover(&t.id, &aside).unwrap();
    let again = m.engine.db().task(&t.id).unwrap();
    assert_eq!((again.ai, again.model.as_str()), (Ai::Codex, "model-of-codex"));
    assert_eq!(again.session, t.session);
}

#[test]
fn one_that_never_read_its_message_leaves_the_conversation_as_it_was() {
    let m = bench();
    let t = m.create("first thing");
    m.wait_for(&t.id, Status::Idle);
    let p = Prompt { ai: Some(Ai::Codex), text: "expired".into(), ..Default::default() };
    m.engine.send(&t.id, p).unwrap();
    m.wait_for(&t.id, Status::Stopped);
    // Once more to the same one: it is told all of it again, since it read nothing.
    fs::write(m.dir.join("shop/signed-in"), "").unwrap();
    let t = says(&m, &t, Ai::Codex, "once more");
    assert!(told(&m, &t).contains("first thing"), "{}", told(&m, &t));
    assert_eq!(m.engine.db().turns(&t.id).unwrap().len(), 2);
}

#[test]
fn stopped_before_it_says_anything_the_one_that_came_is_told_it_all_again() {
    let m = bench();
    let t = m.create("first thing");
    m.wait_for(&t.id, Status::Idle);
    let p = Prompt { ai: Some(Ai::Codex), text: "slow".into(), ..Default::default() };
    m.engine.send(&t.id, p).unwrap();
    let start = Instant::now();
    while !m.engine.db().task(&t.id).unwrap().session_started {
        assert!(start.elapsed() < Duration::from_secs(20), "it never began");
        m.round();
        sleep(Duration::from_millis(20));
    }
    m.engine.stop(&t.id).unwrap();
    // Nobody can say that it had written any of it down.
    let t = says(&m, &t, Ai::Codex, "once more");
    assert!(told(&m, &t).contains("first thing"), "{}", told(&m, &t));
}
