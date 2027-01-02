//! A task from the first instruction to its end: what it asks, what it says and what is seen of it.

use super::*;

#[test]
fn finishes_and_shows_changes() {
    let m = bench();
    let t = m.create("arregla el título\ncon detalle");
    let t = m.wait_for(&t.id, Status::Idle);
    assert_eq!((t.title.as_str(), t.actual_model.as_str()), ("arregla el título", "fake-claude-1"));
    assert_eq!((t.added, t.removed, t.tokens), (3, 1, 100));
    let (all, readme, new, files) = m
        .engine
        .work(&t.id, |work, own| {
            let diff = |path: &str| work.diff(&own.base, path);
            Ok((work.changes(own)?, diff("README.md")?, diff("new.txt")?, work.files()?))
        })
        .unwrap();
    let paths: Vec<_> = all.into_iter().map(|c| (c.path, c.added, c.removed)).collect();
    assert_eq!(paths, [("README.md".to_string(), 1, 1), ("new.txt".to_string(), 2, 0)]);
    assert_eq!(
        readme.iter().map(|l| (l.sign, l.n)).collect::<Vec<_>>(),
        [('@', None), ('-', None), ('+', Some(1))]
    );
    assert_eq!((new.len(), files), (2, vec!["README.md".into(), "new.txt".into()]));
    let thread = m.engine.conversation(&t.id).unwrap();
    assert_eq!(
        thread.iter().map(|x| x.kind).collect::<Vec<_>>(),
        [MessageKind::User, MessageKind::Action, MessageKind::Action, MessageKind::Text]
    );
}

#[test]
fn a_notice_is_old_once_the_person_has_answered() {
    let m = bench();
    let t = m.wait_for(&m.create("permission echo hi").id, Status::Permission);
    let told = |m: &Bench| {
        let events = m.events.lock().unwrap();
        events
            .iter()
            .filter_map(|e| match e {
                Event::Notice(n) if n.task == t.id => Some(format!("asks from {}", n.project)),
                Event::Settled(id) if *id == t.id => Some("settled".into()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(told(&m), ["settled", "asks from shop"]);
    m.engine.answer(&t.id, &Bench::id(&t), true, None, false).unwrap();
    assert_eq!(told(&m), ["settled", "asks from shop", "settled"]);
    m.wait_for(&t.id, Status::Idle);
    m.engine.delete(&t.id).unwrap();
    assert_eq!(told(&m)[3..], ["settled", "asks from shop", "settled"]);
}

#[test]
fn what_ended_is_new_until_the_person_opens_it() {
    let m = bench();
    let t = m.wait_for(&m.create("fix it").id, Status::Idle);
    assert!(!t.is_seen);
    m.events.lock().unwrap().clear();
    let see = || {
        m.engine.see(&t.id).unwrap();
        m.engine.db().task(&t.id).unwrap()
    };
    let seen = see();
    assert!(seen.is_seen && seen.since == t.since && seen.status == Status::Idle);
    see();
    assert_eq!(*m.events.lock().unwrap(), [Event::Tasks], "seen again, it says nothing");
    // Looking around does not make it old, and one more answer is new again.
    m.engine.tick();
    assert!(m.engine.db().task(&t.id).unwrap().is_seen);
    m.engine.send(&t.id, Prompt { text: "and more".into(), ..Default::default() }).unwrap();
    assert!(!m.wait_for(&t.id, Status::Idle).is_seen);
}

#[test]
fn what_the_person_let_through_is_told_apart() {
    let m = bench();
    let t = m.wait_for(&m.create("permission echo hi").id, Status::Permission);
    let action = |id: &str| {
        let all = m.engine.conversation(id).unwrap();
        all.into_iter().find(|x| x.kind == MessageKind::Action).unwrap()
    };
    assert!(!action(&t.id).allowed);
    m.engine.answer(&t.id, &Bench::id(&t), true, None, false).unwrap();
    m.wait_for(&t.id, Status::Idle);
    let done = action(&t.id);
    assert!(done.allowed && done.denied.is_none());
    let t = m.wait_for(&m.create("permission echo no").id, Status::Permission);
    m.engine.answer(&t.id, &Bench::id(&t), false, None, false).unwrap();
    m.wait_for(&t.id, Status::Idle);
    assert_eq!((action(&t.id).allowed, action(&t.id).denied), (false, Some(Denier::Person)));
}

#[test]
fn stopping_a_task_takes_away_what_it_was_asking() {
    let m = bench();
    let t = m.wait_for(&m.create("permission echo hi").id, Status::Permission);
    m.events.lock().unwrap().clear();
    m.engine.stop(&t.id).unwrap();
    // First the old one, whether or not the window lets the new one out.
    let events = m.events.lock().unwrap();
    let at = |f: &dyn Fn(&Event) -> bool| events.iter().position(f).unwrap();
    assert!(
        at(&|e| matches!(e, Event::Settled(id) if *id == t.id))
            < at(&|e| matches!(e, Event::Notice(_)))
    );
}

#[test]
fn allowing_runs_and_denying_does_not() {
    let m = bench();
    let t = m.wait_for(&m.create("permission rm all").id, Status::Permission);
    let ran = Path::new(&t.folder).join("executed.txt");
    m.engine.answer(&t.id, &Bench::id(&t), false, Some("use something else"), false).unwrap();
    m.wait_for(&t.id, Status::Idle);
    assert!(!ran.exists());
    let action = &m.engine.conversation(&t.id).unwrap()[1];
    assert_eq!(
        (action.denied, action.result.as_str()),
        (Some(Denier::Person), "use something else")
    );
    // Answering twice does not count.
    assert!(m.engine.answer(&t.id, &Bench::id(&t), true, None, false).is_err());
    let t = m.wait_for(&m.create("permission npm test").id, Status::Permission);
    assert_eq!(asked(&t)["code"], "npm test");
    // Nothing runs while there is no answer.
    assert!(!ran.exists());
    m.engine.answer(&t.id, &Bench::id(&t), true, None, false).unwrap();
    m.wait_for(&t.id, Status::Idle);
    assert_eq!(fs::read_to_string(ran).unwrap(), "npm test");
}

#[test]
fn what_leaves_the_computer_runs_once_the_person_allows_it() {
    let m = bench();
    for mode in ["default", "auto"] {
        let text = "permission git push origin".into();
        let p = Prompt { text, permissions: mode.into(), ..Default::default() };
        let t = m.engine.create(&m.project, p).unwrap();
        let t = m.wait_for(&t.id, Status::Permission);
        let ran = Path::new(&t.folder).join("executed.txt");
        assert!(!ran.exists(), "{mode}");
        m.engine.answer(&t.id, &Bench::id(&t), true, None, false).unwrap();
        m.wait_for(&t.id, Status::Idle);
        assert_eq!(fs::read_to_string(&ran).ok().as_deref(), Some("git push origin"), "{mode}");
        fs::remove_file(ran).unwrap();
    }
}

#[test]
fn always_leaves_the_task_alone_from_that_very_moment() {
    let m = bench();
    let t = m.create("several npm test ; npm run lint ; git push origin");
    let asks = m.wait_for(&t.id, Status::Permission);
    assert_eq!((&asked(&asks)["once"], &asked(&asks)["leaves"]), (&Value::Null, &Value::Null));
    m.engine.answer(&t.id, &Bench::id(&asks), true, None, true).unwrap();
    // The next one goes on, and what leaves this computer waits: then there is no "always".
    let asks = m.wait_for(&t.id, Status::Permission);
    assert_eq!(asks.permissions, "auto");
    let d = asked(&asks);
    assert_eq!(d["code"], "git push origin");
    // The window has words for it, and they are not kept with what it waits for.
    let told = m.engine.load_state().unwrap().tasks.into_iter().find(|x| x.id == t.id).unwrap();
    assert_eq!((told.wants, d["wants"].is_null()), (Some(Chore::Push), true));
    assert!(d["once"] == true && d["leaves"] == true, "{d}");
    m.engine.answer(&t.id, &Bench::id(&asks), false, None, false).unwrap();
    m.wait_for(&t.id, Status::Idle);
    assert_eq!(m.engine.conversation(&t.id).unwrap().last().unwrap().text, "[true,true,false]");
    assert!(m.engine.db().allowed().unwrap().is_empty(), "nothing is kept for other tasks");
}

#[test]
#[cfg(windows)]
fn what_only_looks_is_never_asked_for() {
    let m = bench();
    fs::write(m.dir.join("shop/.env"), "KEY=1").unwrap();
    let looks = "powershell Get-Date -Format \"HH:mm\"; (Get-TimeZone).DisplayName ; \
        powershell node --version ; powershell Get-Content .env";
    for how in ["default", "plan"] {
        let text = format!("several {looks} ; powershell Remove-Item .env");
        let prompt = Prompt { text, permissions: how.into(), ..Default::default() };
        let t = m.engine.create(&m.project, prompt).unwrap();
        let asks = m.wait_for(&t.id, Status::Permission);
        assert_eq!(asked(&asks)["code"], "Remove-Item .env", "{how}");
        m.engine.answer(&t.id, &Bench::id(&asks), false, None, false).unwrap();
        m.wait_for(&t.id, Status::Idle);
        let said = m.engine.conversation(&t.id).unwrap();
        assert!(said.iter().any(|x| x.text == "[true,true,true,false]"), "{how}");
        // Nobody allowed them, and it is not told that they did.
        assert!(!said.iter().any(|x| x.allowed));
    }
}

#[test]
fn each_mode_asks_for_what_it_says() {
    let m = bench();
    let begin = |how: &str| {
        let text = "several npm test ; git push origin".into();
        let p = Prompt { text, permissions: how.into(), ..Default::default() };
        m.engine.create(&m.project, p).unwrap().id
    };
    for (how, first) in [("", "npm test"), ("default", "npm test"), ("auto", "git push origin")] {
        let asks = m.wait_for(&begin(how), Status::Permission);
        assert_eq!(asked(&asks)["code"], first, "{how}");
        m.engine.stop(&asks.id).unwrap();
    }
    let free = begin("bypassPermissions");
    m.wait_for(&free, Status::Idle);
    assert_eq!(m.engine.conversation(&free).unwrap().last().unwrap().text, "[true,true]");
}

#[test]
fn a_plan_never_leaves_a_task_alone() {
    let m = bench();
    let text = "permission npm test".into();
    let p = Prompt { text, permissions: "plan".into(), ..Default::default() };
    let t = m.wait_for(&m.engine.create(&m.project, p).unwrap().id, Status::Permission);
    assert_eq!(asked(&t)["once"], true);
    // Whatever a window says.
    m.engine.answer(&t.id, &Bench::id(&t), true, None, true).unwrap();
    assert_eq!(m.wait_for(&t.id, Status::Idle).permissions, "plan");
}

#[test]
fn a_command_that_was_allowed_for_good_still_is_and_only_that_one() {
    let m = bench();
    let history = rusqlite::Connection::open(m.dir.join("home/lacrax.db")).unwrap();
    history.execute("insert into allowed values (?1, 'npm test')", [&m.project]).unwrap();
    let normalize = m.create("permission npm test");
    m.wait_for(&normalize.id, Status::Idle);
    assert!(Path::new(&normalize.folder).join("executed.txt").exists());
    let other = m.create("permission npm test && rm all");
    m.wait_for(&other.id, Status::Permission);
}

#[test]
fn question_and_answer_share_the_session() {
    let m = bench();
    let t = m.create("question color");
    let t = m.wait_for(&t.id, Status::Question);
    assert_eq!(asked(&t)["options"][1], "Green");
    assert_eq!(m.engine.conversation(&t.id).unwrap()[1].text, "I need to know something.");
    m.engine.send(&t.id, Prompt { text: "Green".into(), ..Default::default() }).unwrap();
    m.wait_for(&t.id, Status::Idle);
    let c = m.engine.conversation(&t.id).unwrap();
    assert_eq!(c.last().unwrap().text, "Got: Green");
}

#[test]
fn errors_and_crashes_end_stopped() {
    let m = bench();
    let (e, c, engine) = (m.create("error"), m.create("crash"), m.create("silent"));
    assert_eq!(asked(&m.wait_for(&e.id, Status::Stopped))["detail"], "Overloaded");
    assert_eq!(asked(&m.wait_for(&c.id, Status::Stopped))["reason"], "process_closed");
    assert_eq!(asked(&m.wait_for(&engine.id, Status::Stopped))["detail"], "Invalid API key");
    let chosen = Prompt { model: "haiku".into(), ..Default::default() };
    m.engine.resume(&c.id, chosen, "Go on").unwrap();
    assert_eq!(m.wait_for(&c.id, Status::Idle).model, "haiku");
    assert_eq!(m.engine.conversation(&c.id).unwrap().last().unwrap().text, "Got: Go on");
}

#[test]
fn what_an_agent_writes_is_seen_live_and_stays_if_it_is_stopped() {
    let m = bench();
    let a = m.create("slow");
    let t0 = Instant::now();
    while m.engine.conversation(&a.id).unwrap().len() < 2 {
        assert!(t0.elapsed() < Duration::from_secs(10));
        sleep(Duration::from_millis(50));
    }
    let live = m.engine.conversation(&a.id).unwrap().pop().unwrap();
    assert!(live.live && live.text == "Half wa");
    m.engine.stop(&a.id).unwrap();
    assert_eq!(m.engine.db().task(&a.id).unwrap().status, Status::Stopped);
    let rest_message = m.engine.conversation(&a.id).unwrap().pop().unwrap();
    assert!(!rest_message.live && rest_message.text == "Half wa");
}

#[test]
fn a_working_task_says_what_it_is_on_and_an_ended_one_nothing() {
    let m = bench();
    let t = m.create("busy");
    let doing = || {
        let tasks = m.engine.load_state().unwrap().tasks;
        tasks[0].doing.clone().map(|d| (d.verb, d.text))
    };
    let t0 = Instant::now();
    while doing().is_none() {
        assert!(t0.elapsed() < Duration::from_secs(20));
        m.events.lock().unwrap().clear();
        m.engine.tick();
        sleep(Duration::from_millis(50));
    }
    assert_eq!(doing(), Some((Verb::Edit, "src/cart.rs".to_owned())));
    assert!(m.events.lock().unwrap().contains(&Event::Tasks), "the window was not told");
    m.events.lock().unwrap().clear();
    m.engine.tick();
    assert!(m.events.lock().unwrap().is_empty(), "nothing new, nothing to tell");
    m.engine.stop(&t.id).unwrap();
    assert_eq!(doing(), None);
}

#[test]
fn counts_the_changes_while_it_waits_for_a_permission() {
    let m = bench();
    let t = m.create("draft npm test");
    let t = m.wait_for(&t.id, Status::Permission);
    assert_eq!((t.added, t.removed), (2, 0));
}

#[test]
fn hostile_input_is_refused() {
    let m = bench();
    let img = |mime: &str| Prompt {
        text: "look".into(),
        images: vec![ImageAttachment { mime: mime.into(), data: "aG9sYQ==".into() }],
        ..Default::default()
    };
    assert!(m.engine.create(&m.project, img("image/svg+xml")).is_err());
    let t = m.engine.create(&m.project, img("image/png")).unwrap();
    let t = m.wait_for(&t.id, Status::Idle);
    assert!(told(&m, &t.id).last().unwrap().1.contains("1.png"));
    assert!(Work(Path::new(&t.folder)).read("../../../lacrax.db").is_err());
    let shop = m.dir.join("shop");
    for (path, reason) in [
        (shop.join("README.md"), Reason::FolderGone),
        (shop.join("gone"), Reason::FolderGone),
        (shop.ancestors().last().unwrap().into(), Reason::FolderTooWide),
    ] {
        assert_eq!(m.engine.add_project(&path).unwrap_err().reason, reason, "{}", path.display());
    }
    assert!(
        m.engine
            .create(
                &m.project,
                Prompt { text: "x".into(), permissions: "anything".into(), ..Default::default() }
            )
            .is_err()
    );
}

#[test]
fn the_images_of_a_message_are_seen_again_also_while_it_waits() {
    let m = bench();
    let image = |data: &str| ImageAttachment { mime: "image/png".into(), data: data.into() };
    let with = |text: &str, images| Prompt { text: text.into(), images, ..Default::default() };
    let t = m.engine.create(&m.project, with("waits", vec![image("b25l"), image("dHdv")])).unwrap();
    m.wait_for(&t.id, Status::Running);
    m.engine.send_at_work(&t.id, with("and this", vec![image("dGhyZWU=")])).unwrap();
    let all = m.engine.conversation(&t.id).unwrap();
    let seen = |x: &lacrax_lib::ai::Message| -> Vec<String> {
        let kept = m.engine.pictures(x.kept_in.as_deref().unwrap(), x.waiting.as_deref());
        kept.into_iter().map(|image| image.data).collect()
    };
    assert_eq!(seen(&all[0]), ["b25l", "dHdv"]);
    let last = all.last().unwrap();
    assert!(last.waiting.is_some());
    assert_eq!(seen(last), ["dGhyZWU="]);
    // What names no turn is not looked for out of there.
    for turn in ["../runs", "", "C:/"] {
        assert!(m.engine.pictures(turn, None).is_empty());
    }
    fs::write(Path::new(&t.folder).join("go"), "").unwrap();
    m.wait_for(&t.id, Status::Idle);
}

#[test]
fn asking_claude_writes_nothing() {
    let fake = Profile { path: env!("CARGO_BIN_EXE_fake-claude").into(), home: None };
    let before = fs::read_dir(".").unwrap().count();
    assert_eq!(lacrax_lib::claude::version(&fake).unwrap(), "0.0.0");
    assert_eq!(fs::read_dir(".").unwrap().count(), before);
}

#[test]
fn how_long_a_command_of_claude_took_is_told_also_when_it_is_read_again() {
    let m = bench();
    let t = m.wait_for(&m.create("permission npm test").id, Status::Permission);
    let took = |engine: &Engine| {
        let all = engine.conversation(&t.id).unwrap();
        all.into_iter().find(|x| x.verb == Some(Verb::Run)).unwrap().took
    };
    assert_eq!(took(&m.engine), None, "nobody knows it yet");
    m.engine.answer(&t.id, &Bench::id(&t), true, None, false).unwrap();
    m.wait_for(&t.id, Status::Idle);
    assert_eq!(took(&m.engine), Some(61500));
    assert_eq!(took(&open_engine(&m.dir, &m.events)), Some(61500));
}

#[test]
fn the_list_of_a_task_goes_on_in_its_next_turn_by_the_names_that_it_had() {
    let m = bench();
    let t = m.wait_for(&m.create("listed").id, Status::Question);
    // By turns: its list, and what was done for each part of it.
    let told = |engine: &Engine| {
        let mut turns: Vec<(Vec<_>, Vec<_>)> = Vec::new();
        for x in engine.conversation(&t.id).unwrap() {
            match x.kind {
                MessageKind::User => turns.push(Default::default()),
                MessageKind::Todos => {
                    let list = x.todos.into_iter().map(|x| (x.id, x.text, x.state));
                    turns.last_mut().unwrap().0 = list.collect();
                }
                MessageKind::Action => turns.last_mut().unwrap().1.push((x.text, x.todo.unwrap())),
                _ => {}
            }
        }
        turns
    };
    let of = |id: &str, text: &str, state: TodoState| (id.to_owned(), text.to_owned(), state);
    let did = |text: &str, of: &str| (text.to_owned(), of.to_owned());
    let (done, now, next) = (TodoState::Done, TodoState::Now, TodoState::Next);
    let first = (
        vec![of("1", "First part", done), of("2", "Second part", now), of("3", "Third part", next)],
        vec![did("first.txt", "1")],
    );
    assert_eq!(told(&m.engine), std::slice::from_ref(&first));
    m.engine.send(&t.id, Prompt { text: "listed again".into(), ..Default::default() }).unwrap();
    m.wait_for(&t.id, Status::Idle);
    // What was done in the first turn is not here again, and nobody said the names of the rest.
    let then = vec![of("2", "Second part", done), of("3", "Third part", done)];
    let rest = (then, vec![did("second.txt", "2"), did("third.txt", "3")]);
    assert_eq!(told(&m.engine), [first.clone(), rest.clone()]);
    assert_eq!(told(&open_engine(&m.dir, &m.events)), [first, rest]);
}

#[test]
fn an_action_that_never_ended_is_not_told_as_done() {
    let m = bench();
    let t = m.wait_for(&m.create("permission rm all").id, Status::Permission);
    let action = || m.engine.conversation(&t.id).unwrap().pop().unwrap();
    assert!(action().live && !action().unfinished);
    m.engine.stop(&t.id).unwrap();
    assert!(!action().live && action().unfinished);
    let t = m.wait_for(&m.create("permission ls").id, Status::Permission);
    m.engine.answer(&t.id, &Bench::id(&t), true, None, false).unwrap();
    m.wait_for(&t.id, Status::Idle);
    let all = m.engine.conversation(&t.id).unwrap();
    assert!(all.iter().all(|x| !x.live && !x.unfinished));
}

#[test]
fn what_is_attached_is_read_from_the_first_message_to_the_last() {
    let m = bench();
    let (own, brand) = (m.dir.join("own"), m.dir.join("brand"));
    fs::create_dir_all(&own).unwrap();
    fs::create_dir_all(&brand).unwrap();
    fs::write(own.join("invoice.txt"), "as it was").unwrap();
    let looked = |paths: &[&Path]| {
        look_at(&paths.iter().map(|p| p.to_path_buf()).collect::<Vec<_>>()).unwrap().attached
    };
    let with = |text: &str, paths: &[&Path]| Prompt {
        text: text.into(),
        attached: looked(paths),
        ..Default::default()
    };
    // Its agent never opens: what it was given goes again with the next message.
    let first = with("silent one", &[&own.join("invoice.txt"), &brand]);
    let t = m.engine.create(&m.project, first).unwrap();
    m.wait_for(&t.id, Status::Stopped);
    fs::write(own.join("invoice.txt"), "changed later").unwrap();
    let more = with("", &[&own.join("invoice.txt")]);
    m.engine.resume(&t.id, more, "Go on").unwrap();
    m.wait_for(&t.id, Status::Stopped);
    let turn = m.engine.db().turns(&t.id).unwrap().pop().unwrap();
    let names: Vec<_> = turn.attached.iter().map(|x| x.name.as_str()).collect();
    assert_eq!(names, ["invoice.txt", "brand", "invoice-2.txt"]);
    let files = m.dir.join("home/runs").join(&turn.id).join("files");
    let read = |name: &str| fs::read_to_string(files.join(name)).unwrap();
    assert_eq!([read("invoice.txt"), read("invoice-2.txt")], ["as it was", "changed later"]);
    let shown = &m.engine.conversation(&t.id).unwrap()[0];
    assert_eq!((shown.attached.len(), shown.text.contains("Attached")), (3, false));
    // Two more messages, with nothing: it can still go back to all of it, and only to read.
    let first = with("anything", &[&own.join("invoice.txt"), &brand]);
    let t = m.engine.create(&m.project, first).unwrap();
    m.wait_for(&t.id, Status::Idle);
    let turn = m.engine.db().turns(&t.id).unwrap().pop().unwrap();
    m.engine.send(&t.id, with("given", &[])).unwrap();
    m.wait_for(&t.id, Status::Idle);
    let said = m.engine.conversation(&t.id).unwrap().pop().unwrap().text;
    let rules: Value = serde_json::from_str(&said).unwrap();
    let place = m.dir.file_name().unwrap().to_string_lossy();
    for folder in [format!("home/runs/{}/files", turn.id), "brand".into()] {
        let end = format!("{place}/{folder}/**)");
        for (what, tool) in [("allow", "Read("), ("ask", "Edit(")] {
            let all = rules[what].as_array().unwrap().iter().filter_map(|r| r.as_str());
            let is_there = |r: &str| r.starts_with(tool) && r.ends_with(&end);
            assert!(all.clone().any(is_there), "{what} {end}: {rules}");
            // What is asked for in any case is only about commands.
            let mut of_files =
                all.filter(|r| !r.starts_with("Bash(") && !r.starts_with("PowerShell("));
            assert!(of_files.all(|r| r.starts_with(tool)), "{rules}");
        }
    }
    // A command can change them without that rule: those that name the folder of the person ask.
    let asks: Vec<_> = rules["ask"].as_array().unwrap().iter().filter_map(|r| r.as_str()).collect();
    let naming = |name: &str| asks.iter().any(|r| r.starts_with("Bash(*") && r.contains(name));
    assert!(naming(&format!("{place}/brand*)")) && !naming("/files"), "{rules}");
    let gone = Prompt { attached: looked(&[&brand]), ..with("anything", &[]) };
    fs::remove_dir(&brand).unwrap();
    assert_eq!(m.engine.send(&t.id, gone).unwrap_err().reason, Reason::FileUnreadable);
}
