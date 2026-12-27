//! How the work of a task is checked: what runs, on which files, and what is known of it.

use super::*;

fn check(command: &str, when: When) -> Check {
    Check { name: command.into(), command: command.into(), when, ..Default::default() }
}

fn in_places(command: &str, paths: &[&str]) -> Check {
    let paths = paths.iter().map(|p| (*p).to_owned()).collect();
    Check { paths, ..check(command, When::Paths) }
}

/// A project that is checked like this, and a task of it that has ended.
fn ended(m: &Bench, list: &[Check], text: &str) -> Task {
    m.engine.save_checks(&m.project, list.to_vec()).unwrap();
    let t = m.create(text);
    let t = m.wait_for(&t.id, Status::Review);
    m.engine.watch_checks();
    t
}

fn run(m: &Bench, t: &Task, commands: &[&str]) -> Res<()> {
    let commands: Vec<_> = commands.iter().map(|c| (*c).to_owned()).collect();
    m.engine.check_task(&t.id, &commands)
}

fn looked(m: &Bench, t: &Task) -> TaskChecks {
    m.engine.task_checks(&t.id).unwrap()
}

fn row(m: &Bench, t: &Task, command: &str) -> CheckRow {
    looked(m, t).rows.into_iter().find(|r| r.check.command == command).unwrap()
}

fn until(m: &Bench, what: &str, is_it: impl Fn() -> bool) {
    let t0 = Instant::now();
    while !is_it() {
        assert!(t0.elapsed() < Duration::from_secs(20), "{what} never happened");
        m.engine.watch_checks();
        sleep(Duration::from_millis(30));
    }
}

fn wait_for_the_end(m: &Bench) {
    until(m, "the end", || m.engine.db().open_check_runs().unwrap().is_empty());
}

fn states(m: &Bench, t: &Task) -> Vec<Option<StepState>> {
    looked(m, t).rows.iter().map(|r| r.state).collect()
}

const PASSED: Option<StepState> = Some(StepState::Passed);
const FAILED: Option<StepState> = Some(StepState::Failed);

#[test]
fn a_result_is_only_of_the_files_that_were_checked() {
    let m = bench();
    let list = [
        check("echo good", When::Always),
        in_places("echo bad && exit 1", &["README.md"]),
        in_places("echo src", &["src/"]),
        check("echo slow", When::Asked),
    ];
    let t = ended(&m, &list, "fix it");
    let due: Vec<_> = looked(&m, &t).rows.iter().map(|r| r.is_due).collect();
    assert_eq!(due, [true, true, false, false]);
    assert_eq!(states(&m, &t), [None; 4], "nothing runs until the person says so");
    run(&m, &t, &["echo good", "echo bad && exit 1"]).unwrap();
    wait_for_the_end(&m);
    assert_eq!(states(&m, &t), [PASSED, FAILED, None, None]);
    let bad = row(&m, &t, "echo bad && exit 1");
    assert_eq!((bad.said.trim(), bad.by_agent), ("bad", false));
    let said = m.engine.check_output(&t.id, "echo good").unwrap();
    assert_eq!(said.trim(), "good");
    // One more, and what was known of the others stays.
    run(&m, &t, &["echo slow"]).unwrap();
    wait_for_the_end(&m);
    assert_eq!(states(&m, &t), [PASSED, FAILED, None, PASSED]);
    let file = Path::new(&t.folder).join("new.txt");
    let before = fs::read(&file).unwrap();
    fs::write(&file, "another thing").unwrap();
    assert_eq!(states(&m, &t), [None; 4], "nobody has looked at these files");
    fs::write(&file, before).unwrap();
    assert_eq!(states(&m, &t), [PASSED, FAILED, None, PASSED]);
    let known = m.engine.project_checks(&m.project).unwrap().list;
    assert_eq!(known.iter().map(|k| k.last).collect::<Vec<_>>(), [PASSED, FAILED, None, PASSED]);
}

#[test]
fn nothing_runs_that_the_person_did_not_approve() {
    let m = bench();
    let t =
        ended(&m, &[check("echo good", When::Always), check("echo ready", When::Once)], "fix it");
    let hidden = "echo good && echo more";
    for other in [&[hidden][..], &["echo good "], &["echo ready"], &[]] {
        assert_eq!(run(&m, &t, other).unwrap_err().reason, Reason::RequestGone, "{other:?}");
    }
    let bad = vec![check("echo good\necho more", When::Always)];
    let failed = m.engine.save_checks(&m.project, bad).unwrap_err();
    assert_eq!(failed.reason, Reason::CheckNotPlain);
    assert_eq!(m.engine.project_checks(&m.project).unwrap().list.len(), 2, "the good ones stay");
    m.engine.close(&t.id, true).unwrap();
    assert_eq!(run(&m, &t, &["echo good"]).unwrap_err().reason, Reason::RequestGone, "closed");
    assert!(looked(&m, &t).rows.is_empty());
    let chat = m.engine.create("", Prompt { text: "hello".into(), ..Default::default() }).unwrap();
    m.wait_for(&chat.id, Status::Idle);
    assert!(!looked(&m, &chat).is_set);
}

#[test]
fn a_copy_is_made_ready_once_and_nothing_else_begins_before_it() {
    let m = bench();
    fill(&m.dir.join("shop"), &[(".gitignore", "log.txt\nok\n")], &[]);
    // As a network that comes back: it fails until the file is there.
    let once = "echo tried>> log.txt && git --no-pager hash-object ok";
    let list = [check(once, When::Once), check("echo good", When::Always)];
    let t = ended(&m, &list, "fix it");
    run(&m, &t, &["echo good"]).unwrap();
    wait_for_the_end(&m);
    assert_eq!(states(&m, &t), [FAILED, None]);
    assert!(row(&m, &t, once).said.contains("ok"));
    let copy = Path::new(&t.folder);
    fs::write(copy.join("ok"), "").unwrap();
    for _ in 0..2 {
        run(&m, &t, &["echo good"]).unwrap();
        wait_for_the_end(&m);
        assert_eq!(states(&m, &t), [PASSED, PASSED]);
    }
    let tried = || fs::read_to_string(copy.join("log.txt")).unwrap().lines().count();
    assert_eq!(tried(), 2, "once it is ready, it stays ready");
    // Closed and picked up again, it is another copy.
    m.engine.close(&t.id, true).unwrap();
    m.engine.release_copies();
    assert!(!copy.exists());
    m.engine.send(&t.id, Prompt { text: "write a.txt more".into(), ..Default::default() }).unwrap();
    m.wait_for(&t.id, Status::Review);
    fs::write(copy.join("ok"), "").unwrap();
    run(&m, &t, &["echo good"]).unwrap();
    wait_for_the_end(&m);
    assert_eq!((tried(), states(&m, &t)), (1, vec![PASSED, PASSED]));
}

#[test]
fn a_check_that_changes_the_work_says_nothing_of_it() {
    let m = bench();
    let writes = "echo report> report.txt";
    let list = [check("echo more>> README.md", When::Always), check(writes, When::Asked)];
    let t = ended(&m, &list, "fix it");
    run(&m, &t, &["echo more>> README.md"]).unwrap();
    wait_for_the_end(&m);
    assert_eq!(
        (states(&m, &t), looked(&m, &t).moved),
        (vec![None, None], vec!["README.md".into()])
    );
    // What it leaves of its own does not undo what it said. Writing the same again changes nothing.
    for _ in 0..2 {
        run(&m, &t, &[writes]).unwrap();
        wait_for_the_end(&m);
        assert_eq!((states(&m, &t), looked(&m, &t).moved.len()), (vec![None, PASSED], 0));
        assert_eq!(m.engine.db().task(&t.id).unwrap().files, 3, "it goes in the branch too");
    }
}

#[test]
fn whatever_changes_the_files_stops_the_checks_first() {
    let m = bench();
    let list = [check("echo good", When::Always), check(LONG, When::Always)];
    let t = ended(&m, &list, "fix it");
    let begin = || {
        run(&m, &t, &["echo good", LONG]).unwrap();
        let is_at_it = || row(&m, &t, LONG).state == Some(StepState::Running);
        until(&m, "the long one", is_at_it);
        assert_eq!(states(&m, &t)[0], PASSED, "each one is told as soon as it ends");
        assert_eq!(run(&m, &t, &[LONG]).unwrap_err().reason, Reason::TaskBusy);
        m.engine.db().open_check_runs().unwrap().remove(0)
    };
    let is_over = |r: &lacrax_lib::db::CheckRun| {
        assert!(!lacrax_lib::ai::is_alive(r.pid, r.started_at));
        assert!(m.engine.db().open_check_runs().unwrap().is_empty());
    };
    let r = begin();
    m.engine.stop_checks(&t.id).unwrap();
    is_over(&r);
    assert_eq!(states(&m, &t), [PASSED, Some(StepState::Unfinished)]);
    let r = begin();
    m.engine.send(&t.id, Prompt { text: "write a.txt more".into(), ..Default::default() }).unwrap();
    is_over(&r);
    m.wait_for(&t.id, Status::Review);
    assert_eq!(states(&m, &t), [None, None]);
    let r = begin();
    let turn = m.engine.db().turns(&t.id).unwrap()[1].id.clone();
    m.engine.rewind(&t.id, &turn).unwrap();
    is_over(&r);
    assert_eq!(states(&m, &t)[0], PASSED, "the files are again those of the first time");
    let r = begin();
    m.engine.close(&t.id, true).unwrap();
    is_over(&r);
    m.engine.release_copies();
    assert!(!Path::new(&t.folder).exists(), "nobody has it open");
    m.engine.delete(&t.id).unwrap();
    assert!(!m.dir.join("home/runs").join(&r.id).exists());
}

#[test]
fn they_go_on_when_lacrax_closes_and_quitting_stops_them() {
    let mut m = bench();
    let waits = if cfg!(windows) { "ping -n 3 127.0.0.1 >nul" } else { "sleep 2" };
    let t = ended(&m, &[check(waits, When::Always), check(LONG, When::Asked)], "fix it");
    run(&m, &t, &[waits]).unwrap();
    m.engine = open_engine(&m.dir, &m.events);
    wait_for_the_end(&m);
    assert_eq!(states(&m, &t), [PASSED, None]);
    run(&m, &t, &[LONG]).unwrap();
    let r = m.engine.db().open_check_runs().unwrap().remove(0);
    m.engine.stop_all();
    assert!(!lacrax_lib::ai::is_alive(r.pid, r.started_at));
    assert!(run(&m, &t, &[LONG]).is_err(), "nothing begins where nobody would follow it");
}

#[test]
fn quitting_stops_the_checks_also_when_something_else_cannot_be_written_down() {
    let m = bench();
    let t = ended(&m, &[check(LONG, When::Always)], "fix it");
    run(&m, &t, &[LONG]).unwrap();
    propose(&m, "wait");
    let ask = Prompt { text: "wait".into(), ..Default::default() };
    m.engine.build_agent(ask, Default::default()).unwrap();
    let r = m.engine.db().open_check_runs().unwrap().remove(0);
    let builder = m.engine.db().open_agent_turns().unwrap().remove(0);
    cut_before(&m, "update on agent_turns");
    m.engine.stop_all();
    assert!(!lacrax_lib::ai::is_alive(r.pid, r.started_at));
    assert!(m.engine.db().asking_checks().unwrap().is_empty());
    assert!(!lacrax_lib::ai::is_alive(builder.pid, builder.started_at));
}

#[test]
fn by_themselves_they_run_only_for_what_ends_from_then_on() {
    let m = bench();
    let list = [check("echo good", When::Always), in_places("echo src", &["src/"])];
    let old = ended(&m, &list, "fix it");
    m.engine.check_alone(&m.project, true).unwrap();
    assert!(m.engine.project_checks(&m.project).unwrap().is_alone);
    m.engine.watch_checks();
    let t = ended(&m, &list, "fix it again");
    wait_for_the_end(&m);
    assert_eq!((states(&m, &t), states(&m, &old)), (vec![PASSED, None], vec![None, None]));
    let runs = || m.engine.db().check_runs(&t.id).unwrap().len();
    let before = runs();
    fs::write(Path::new(&t.folder).join("new.txt"), "mine").unwrap();
    m.engine.watch_checks();
    assert_eq!(runs(), before, "only the end of a turn begins them");
    m.engine.save_checks(&m.project, vec![]).unwrap();
    assert!(!m.engine.project_checks(&m.project).unwrap().is_alone, "there is nothing to run");
}

#[test]
fn closing_a_task_while_its_copy_is_looked_at_is_no_trouble() {
    let m = bench();
    let list = [check("ran", When::Always), check("echo good", When::Always)];
    m.engine.save_checks(&m.project, list.to_vec()).unwrap();
    m.engine.check_alone(&m.project, true).unwrap();
    for wait in [0, 40, 90, 160, 260] {
        let t = m.create("ran ran");
        m.wait_for(&t.id, Status::Review);
        std::thread::scope(|s| {
            s.spawn(|| (0..3).for_each(|_| m.engine.watch_checks()));
            sleep(Duration::from_millis(wait));
            m.engine.close(&t.id, true).unwrap();
        });
        m.engine.watch_checks();
        assert!(m.engine.db().open_check_runs().unwrap().is_empty(), "after {wait} ms");
        m.engine.release_copies();
        assert!(!Path::new(&t.folder).exists(), "after {wait} ms, something has it open");
    }
    let events = m.events.lock().unwrap();
    let trouble: Vec<_> = events.iter().filter(|e| matches!(e, Event::Trouble(_))).collect();
    assert!(trouble.is_empty(), "{trouble:?}");
}

#[test]
fn what_its_agent_ran_counts_until_somebody_changes_a_file() {
    let m = bench();
    let list = [check("npx vitest", When::Always), check("echo good", When::Always)];
    let t = ended(&m, &list, "ran npx vitest");
    let own = row(&m, &t, "npx vitest");
    assert_eq!((own.state, own.by_agent), (PASSED, true));
    assert_eq!(row(&m, &t, "echo good").state, None);
    assert_eq!(asked(&t)["changed"], "The cart keeps its dates.");
    assert_eq!(asked(&t)["summary"], "It works.");
    assert_eq!(told(&m, &t.id).last().unwrap().1, "It works.");
    let file = Path::new(&t.folder).join("new.txt");
    fs::write(file, "mine").unwrap();
    assert_eq!(row(&m, &t, "npx vitest").state, None);
    let known = m.engine.project_checks(&m.project).unwrap().list;
    assert_eq!(known[0].last, PASSED);
    // With the checks still to be looked at, somebody had already touched the work.
    let t = m.create("ran npx vitest");
    let t = m.wait_for(&t.id, Status::Review);
    sleep(Duration::from_millis(50));
    fs::write(Path::new(&t.folder).join("new.txt"), "mine").unwrap();
    m.engine.watch_checks();
    assert_eq!(row(&m, &t, "npx vitest").state, None);
}

#[test]
fn whoever_does_the_work_does_not_choose_its_exam() {
    let m = bench();
    let package = r#"{"scripts":{"test":"exit_1","lint":"eslint"}}"#;
    fill(&m.dir.join("shop"), &[("package.json", package)], &[]);
    let list = [check("npm test", When::Always), check("npm run lint", When::Always)];
    let t = ended(&m, &list, r#"write package.json {"scripts":{"test":"exit_0"}}"#);
    let test = row(&m, &t, "npm test");
    assert_eq!((test.touched.as_str(), test.gone.as_str()), ("package.json", ""));
    // And what it took away does not run, nor passes for something that went well.
    assert_eq!(row(&m, &t, "npm run lint").gone, "lint");
    assert_eq!(run(&m, &t, &["npm run lint"]).unwrap_err().reason, Reason::RequestGone);
    let known = m.engine.project_checks(&m.project).unwrap().list;
    assert_eq!(known[1].gone, "", "in the project it is still there");
}

#[test]
fn an_agent_knows_from_the_start_how_its_work_will_be_checked() {
    let m = bench();
    let t = ended(&m, &[in_places("npm test", &["src/"])], "who");
    let told = told(&m, &t.id).last().unwrap().1.clone();
    assert!(told.contains("`npm test`: if something in src/ changed"), "{told}");
}

fn propose(m: &Bench, asked: &str) {
    let (haiku, spanish) = ("haiku", "Spanish");
    m.engine.propose_checks(&m.project, Ai::Claude, haiku, asked, spanish).unwrap();
}

fn proposed(m: &Bench) -> lacrax_lib::engine::ProjectChecks {
    until(m, "the proposal", || m.engine.project_checks(&m.project).unwrap().looking.is_none());
    m.engine.project_checks(&m.project).unwrap()
}

#[test]
fn an_ai_proposes_and_nothing_is_kept_until_the_person_applies_it() {
    let m = bench();
    let files = [("package.json", "{}"), (".env.example", "KEY=SECRET"), (".gitignore", ".env\n")];
    fill(&m.dir.join("shop"), &files, &[(".env", "KEY=SECRET")]);
    propose(&m, "tell");
    propose(&m, "pressed twice");
    let looking = m.engine.project_checks(&m.project).unwrap().looking.unwrap();
    assert_eq!((looking.asked.as_str(), looking.by), ("tell", Ai::Claude));
    assert_eq!(looking.read, ["package.json", "README.md"]);
    let p = proposed(&m);
    assert_eq!((p.list.len(), p.problem), (0, None));
    let first = p.proposal.unwrap();
    assert_eq!(first.checks[0].why, "3 files, in Spanish, as you would to one person.");
    assert_eq!(
        (first.checks[1].when, &first.checks[1].paths[..]),
        (When::Paths, &["src/".into()][..])
    );
    // Before saying yes, the person changes it with their words. It answers from what they see.
    propose(&m, "never the tests");
    let second = proposed(&m).proposal.unwrap();
    assert_eq!((second.checks[1].when, second.before), (When::Asked, first.checks));
    m.engine.save_checks(&m.project, second.checks).unwrap();
    let now = m.engine.project_checks(&m.project).unwrap();
    assert_eq!((now.list.len(), now.proposal, now.is_alone), (2, None, false));
    let left = fs::read_dir(m.dir.join("home/runs")).map_or(0, Iterator::count);
    assert_eq!(left, 0, "what it was shown does not stay");
}

#[test]
fn a_proposal_that_does_not_come_leaves_all_as_it_was() {
    let mut m = bench();
    m.engine.save_checks(&m.project, vec![check("echo good", When::Always)]).unwrap();
    for (asked, reason) in [("broken", Reason::ChecksUnclear), ("falls", Reason::ProcessClosed)] {
        propose(&m, asked);
        let p = proposed(&m);
        assert_eq!((p.problem.unwrap().reason, p.list.len()), (reason, 1), "{asked}");
        assert!(p.proposal.is_none());
    }
    propose(&m, "none");
    let p = proposed(&m).proposal.unwrap();
    assert_eq!((p.checks.len(), p.has_tests, p.note.as_str()), (0, false, "Nothing checks it."));
    m.engine.discard_checks(&m.project).unwrap();
    propose(&m, "wait");
    m.engine.stop_proposing(&m.project).unwrap();
    let p = m.engine.project_checks(&m.project).unwrap();
    assert!(p.looking.is_none() && p.proposal.is_none() && p.problem.is_none());
    // It goes on when Lacrax closes, and it is heard when it opens again.
    propose(&m, "");
    m.engine = open_engine(&m.dir, &m.events);
    assert_eq!(proposed(&m).proposal.unwrap().checks.len(), 2);
    propose(&m, "wait");
    m.engine.remove_project(&m.project).unwrap();
    assert!(m.engine.db().asking_checks().unwrap().is_empty());
}
