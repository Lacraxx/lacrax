use super::*;
use crate::{
    ai::Ai,
    common::TestFolder,
    db::{Status, TaskCopy},
};
use std::path::PathBuf;

/// Version 1 as it was published, written out: it must not follow the code of today.
const VERSION_1: &str = "
    create table projects (id text primary key, name text not null, path text not null unique);
    create table tasks (
      id text primary key, project text not null references projects (id), title text not null,
      status text not null, decision text not null default 'null', branch text not null, folder text not null,
      base text not null, session text not null, session_started integer not null default 0, model text not null,
      actual_model text not null default '', effort text not null, permissions text not null,
      added integer not null default 0, removed integer not null default 0, created_at integer not null, since integer not null);
    create table turns (
      n integer primary key autoincrement, id text not null unique, task text not null references tasks (id),
      instruction text not null, images integer not null default 0, pid integer not null default 0,
      started_at integer not null default 0, closed integer not null default 0, tokens integer not null default 0);
    create table allowed (project text not null references projects (id), command text not null, primary key (project, command));
    create table data (name text primary key, value text not null);
    insert into projects values ('p1', 'shop', 'C:/shop');
    insert into tasks (id, project, title, status, branch, folder, base, session, model, effort, permissions, created_at, since)
      values ('t1', 'p1', 'Fix the cart', 'review', 'lacrax/fix', 'C:/w', 'abc', 's1', 'opus', '', 'default', 1, 1);
    insert into turns (id, task, instruction, tokens) values ('r1', 't1', 'Fix the cart', 42);
    insert into allowed values ('p1', 'pnpm test');
    insert into data values ('settings', '{\"theme\":\"light\"}');";

const ADD_NOTE: &str = "alter table tasks add column note text not null default 'none';";

struct History(TestFolder);

impl History {
    fn empty() -> Self {
        Self(TestFolder::new())
    }
    fn version_1(number: u32) -> Self {
        let h = Self::empty();
        let c = Connection::open(h.path()).unwrap();
        c.execute_batch("pragma journal_mode = wal;").unwrap();
        c.execute_batch(VERSION_1).unwrap();
        c.pragma_update(None, "user_version", number).unwrap();
        h
    }
    fn path(&self) -> PathBuf {
        self.0.join("lacrax.db")
    }
    fn open(&self, steps: &[&str]) -> Res<Db> {
        Db::open_with(&self.path(), steps)
    }
    fn files(&self) -> Vec<String> {
        let mut v: Vec<_> = fs::read_dir(&*self.0)
            .unwrap()
            .map(|x| x.unwrap().file_name().into_string().unwrap())
            .collect();
        v.sort();
        v
    }
}

fn version(c: &Connection) -> u32 {
    c.pragma_query_value(None, "user_version", |r| r.get(0)).unwrap()
}

fn has_note(c: &Connection) -> bool {
    c.prepare("select note from tasks").is_ok()
}

fn assert_nothing_lost(db: &Db) {
    // With its own words: a history of before has not the columns of today.
    let ask =
        "select title, status, (select sum(tokens) from turns where task = tasks.id) from tasks";
    let read = |r: &rusqlite::Row| Ok((r.get(0)?, r.get(1)?, r.get(2)?));
    let t: (String, String, u32) = db.0.query_row(ask, [], read).unwrap();
    // The last step leaves at rest whatever had ended.
    let status = if version(&db.0) as usize == MIGRATIONS.len() { "idle" } else { "review" };
    assert_eq!(t, ("Fix the cart".into(), status.into(), 42));
    let path = "select path from projects where id = 'p1'";
    let path: String = db.0.query_row(path, [], |r| r.get(0)).unwrap();
    assert_eq!(path, "C:/shop");
    assert_eq!(db.allowed().unwrap()[0].command, "pnpm test");
    assert_eq!(db.settings().theme, "light");
}

#[test]
fn a_new_history_is_born_in_the_last_version() {
    let h = History::empty();
    for _ in 0..2 {
        let db = h.open(&[MIGRATIONS[0], ADD_NOTE]).unwrap();
        assert_eq!((version(&db.0), has_note(&db.0)), (2, true));
    }
    assert_eq!(h.files(), ["lacrax.db"], "there was nothing to back up");
}

#[test]
fn version_1_opens_with_the_program_of_today() {
    for number in [0, 1] {
        let h = History::version_1(number);
        let db = Db::open(&h.path()).unwrap();
        assert_eq!(version(&db.0) as usize, MIGRATIONS.len());
        assert_nothing_lost(&db);
        let t = db.task("t1").unwrap();
        // Of when there was only one AI, and nothing to wait for.
        assert_eq!((t.ai, t.starts_at), (Ai::CLAUDE, 0));
        // And before there were agents, or anything to repeat.
        assert!(t.agent.is_empty() && db.plugin_of("t1").unwrap().is_empty());
        assert!(db.agents().unwrap().is_empty() && db.saved_tasks().unwrap().is_empty());
        // And before anything but an image could be attached.
        assert!(db.turns("t1").unwrap()[0].attached.is_empty());
        // And before anybody could say something of a line, or have seen a file.
        assert!(db.turns("t1").unwrap()[0].comments.is_empty());
        assert!(db.comments("t1").unwrap().is_empty() && db.seen_files("t1").unwrap().is_empty());
    }
}

#[test]
fn an_agent_of_before_goes_on_with_claude() {
    let h = History::version_1(1);
    // The version where agents were born, and only Claude could be one of them.
    let old = h.open(&MIGRATIONS[..6]).unwrap();
    let sql = "insert into agents (id, name, job, about, face, model, effort, permissions, is_draft, created_at)
         values ('a1', 'Mara', 'Texts', '', 'a1', 'haiku', 'low', 'plan', 0, 1)";
    old.0.execute(sql, []).unwrap();
    drop(old);
    let db = Db::open(&h.path()).unwrap();
    assert_nothing_lost(&db);
    let a = db.agent("a1").unwrap().unwrap();
    assert_eq!((a.ai, a.name.as_str(), a.model.as_str()), (Ai::CLAUDE, "Mara", "haiku"));
    assert_eq!((a.effort.as_str(), a.permissions.as_str(), a.is_draft), ("low", "plan", false));
}

#[test]
fn who_accepted_edits_before_asks_and_nobody_is_left_alone() {
    let h = History::version_1(1);
    let old = h.open(&MIGRATIONS[..15]).unwrap();
    old.0
        .execute_batch(
            "insert into agents (id, name, job, about, face, model, effort, permissions, is_draft, created_at)
               values ('a1', 'Mara', '', '', '', '', '', 'acceptEdits', 0, 1), ('a2', 'Leo', '', '', '', '', '', 'plan', 0, 1);
             update tasks set permissions = 'acceptEdits';
             update data set value = '{\"theme\":\"light\",\"permissions\":\"acceptEdits\"}' where name = 'settings';",
        )
        .unwrap();
    drop(old);
    let db = Db::open(&h.path()).unwrap();
    assert_nothing_lost(&db);
    let how = |id: &str| db.agent(id).unwrap().unwrap().permissions;
    assert_eq!((how("a1"), how("a2")), ("default".into(), "plan".into()));
    let settings = db.settings();
    assert_eq!([db.task("t1").unwrap().permissions, settings.permissions], ["default"; 2]);
}

#[test]
fn only_who_begins_now_begins_with_tasks_that_work_alone() {
    let how = |h: &History| h.open(MIGRATIONS).unwrap().settings().permissions;
    assert_eq!(how(&History::empty()), "auto");
    // With tasks of before, whether or not a setting was ever changed, or that one was there.
    for change in
        ["select 1", "delete from data", "update data set value = '{\"permissions\":\"default\"}'"]
    {
        let h = History::version_1(1);
        Connection::open(h.path()).unwrap().execute_batch(change).unwrap();
        assert_eq!(how(&h), "default", "{change}");
    }
    let h = History::version_1(1);
    let plan = "update data set value = '{\"permissions\":\"plan\"}'";
    Connection::open(h.path()).unwrap().execute_batch(plan).unwrap();
    assert_eq!(how(&h), "plan");
}

#[test]
fn what_was_finished_before_still_waits_to_be_seen() {
    for (status, is_seen) in [("review", false), ("done", true), ("idle", true)] {
        let h = History::version_1(1);
        let c = Connection::open(h.path()).unwrap();
        c.execute("update tasks set status = ?1", [status]).unwrap();
        drop(c);
        let db = Db::open(&h.path()).unwrap();
        assert_eq!(db.task("t1").unwrap().is_seen, is_seen, "{status}");
    }
}

#[test]
fn what_was_asked_to_build_an_agent_before_is_still_there() {
    let h = History::version_1(1);
    drop(h.open(&MIGRATIONS[..10]).unwrap());
    let c = Connection::open(h.path()).unwrap();
    c.execute_batch(
        "insert into agents (id, name, job, about, face, ai, model, effort, permissions, created_at)
           values ('a1', 'Mara', '', '', 'a1', 'claude', '', '', 'default', 1);
         insert into agent_turns (id, agent, ai, instruction, pid, started_at, closed, answer)
           values ('r1', 'a1', 'claude', 'Writes for the shop', 1, 1, 1, 'Here she is.');",
    )
    .unwrap();
    drop(c);
    let turns = Db::open(&h.path()).unwrap().agent_turns("a1").unwrap();
    let [turn] = &turns[..] else { panic!("{turns:?}") };
    assert_eq!(
        (turn.instruction.as_str(), turn.answer.as_str()),
        ("Writes for the shop", "Here she is.")
    );
    assert_eq!((turn.asked_at, turn.images, turn.attached.len()), (0, 0, 0));
}

#[test]
fn what_was_there_before_is_in_its_place_and_nothing_is_pinned() {
    let h = History::version_1(1);
    let old = h.open(&MIGRATIONS[..11]).unwrap();
    let sql = "insert into agents (id, name, job, about, face, model, effort, permissions, is_draft, created_at)
         values ('a1', 'Mara', 'Texts', '', 'a1', 'haiku', 'low', 'plan', 0, 1)";
    old.0.execute(sql, []).unwrap();
    drop(old);
    let db = Db::open(&h.path()).unwrap();
    assert_nothing_lost(&db);
    let is_pinned = [
        db.project("p1").unwrap().is_pinned,
        db.agent("a1").unwrap().unwrap().is_pinned,
        db.task("t1").unwrap().is_pinned,
    ];
    assert_eq!(is_pinned, [false; 3]);
}

#[test]
fn a_conversation_of_before_is_whole_and_has_nothing_to_go_back_to() {
    let h = History::version_1(1);
    drop(h.open(&MIGRATIONS[..12]).unwrap());
    let db = Db::open(&h.path()).unwrap();
    assert_nothing_lost(&db);
    let turns = db.turns("t1").unwrap();
    let [turn] = &turns[..] else { panic!("{turns:?}") };
    assert_eq!((turn.asked_at, turn.point.as_str(), turn.aside.as_str()), (0, "", ""));
    assert!(db.task("t1").unwrap().forks_at.is_empty());
    assert!(db.rewinds("t1").unwrap().is_empty());
}

#[test]
fn what_worked_in_a_copy_goes_on_in_its_project() {
    let h = History::version_1(1);
    drop(h.open(&MIGRATIONS[..17]).unwrap());
    let c = Connection::open(h.path()).unwrap();
    c.execute_batch(
        "update turns set point = 'abc', base = 'abc';
         insert into rewinds (id, task, place, point, goes_to, base, session, session_started, forks_at, created_at, is_done)
           values ('w1', 't1', '', 'abc', 'abc', 'abc', 's1', 1, '', 1, 1), ('w2', 't1', '', 'abc', 'abc', 'abc', 's1', 1, '', 1, 0);
         insert into checks (project, list) values
           ('p1', '[{\"name\":\"Ready\",\"command\":\"npm ci\",\"when\":\"once\"},{\"name\":\"Tests\",\"command\":\"npm test\",\"when\":\"always\"}]');",
    )
    .unwrap();
    for (n, status) in ["done", "cancelled", "review", "permission"].iter().enumerate() {
        let sql = "insert into tasks (id, project, title, status, branch, folder, base, session, model, effort, permissions, files, created_at, since)
             values (?1, 'p1', 'x', ?2, 'lacrax/x', 'C:/w', 'abc', 's', '', '', 'default', 3, 1, 1)";
        c.execute(sql, [&format!("n{n}"), *status]).unwrap();
    }
    drop(c);
    let db = Db::open(&h.path()).unwrap();
    let of = |id: &str| db.task(id).unwrap();
    // Nobody asks the person to look again at what they had closed.
    assert_eq!(
        [of("n0"), of("n1"), of("n2")].map(|t| (t.status, t.is_seen, t.files)),
        [(Status::Idle, true, 0), (Status::Idle, true, 0), (Status::Idle, true, 0),]
    );
    assert_eq!(of("n3").status, Status::Permission, "its agent goes on where it was");
    // With the files of the copy, the folder of the person would not be theirs any more.
    let turn = &db.turns("t1").unwrap()[0];
    assert_eq!((turn.point.as_str(), turn.base.as_str(), turn.own.len()), ("", "", 0));
    assert_eq!(db.rewinds("t1").unwrap()[0].point, "");
    assert!(db.halfway().unwrap().is_empty());
    // Their folder is ready already, and installing again would undo it.
    let commands: Vec<_> = db.checks("p1").unwrap().list.into_iter().map(|c| c.command).collect();
    assert_eq!(commands, ["npm test"]);
}

#[test]
fn what_worked_in_the_folder_before_has_no_copy_and_can_have_one() {
    let h = History::version_1(1);
    drop(h.open(&MIGRATIONS[..18]).unwrap());
    let c = Connection::open(h.path()).unwrap();
    c.execute_batch(
        "update turns set point = 'abc', base = 'abc';
         insert into rewinds (id, task, place, point, goes_to, base, session, session_started, forks_at, created_at, is_done)
           values ('w1', 't1', '', 'abc', 'def', 'abc', 's1', 1, '', 1, 1), ('w2', 't1', '', 'abc', 'def', 'abc', 's1', 1, '', 1, 0);",
    )
    .unwrap();
    drop(c);
    let db = Db::open(&h.path()).unwrap();
    assert_nothing_lost(&db);
    let turn = &db.turns("t1").unwrap()[0];
    assert_eq!((turn.point.as_str(), turn.copy.as_str(), turn.clash.len()), ("abc", "", 0));
    // One that was halfway when it was updated goes back in the folder, as it began.
    let (whole, halfway) = (db.rewinds("t1").unwrap(), db.halfway().unwrap());
    assert_eq!((whole[0].id.as_str(), halfway[0].id.as_str()), ("w1", "w2"));
    assert_eq!((&whole[0].apart, &halfway[0].apart), (&None, &None));
    assert!(db.copies().unwrap().is_empty() && db.halfway_arrivals().unwrap().is_empty());
    let copy = TaskCopy { task: "t1".into(), base: "abc".into(), ..Default::default() };
    db.keep_copy(&copy).unwrap();
    assert_eq!(db.copy_of("t1").unwrap().unwrap().base, "abc");
}

#[test]
fn a_conversation_of_before_is_summed_up_where_its_ai_does_it() {
    let h = History::version_1(1);
    drop(h.open(&MIGRATIONS[..16]).unwrap());
    let db = Db::open(&h.path()).unwrap();
    assert_nothing_lost(&db);
    let t = db.task("t1").unwrap();
    assert_eq!((t.compact_at, t.compacts_next, t.is_compacting), (0, false, false));
    assert_eq!(db.settings().compact_at, 0);
    assert!(db.compactions("t1").unwrap().is_empty());
}

#[test]
fn each_turn_of_before_is_of_the_ai_that_had_its_task() {
    let h = History::version_1(1);
    let before = h.open(&MIGRATIONS[..19]).unwrap();
    before.0.execute("update tasks set ai = 'codex', model = 'gpt', effort = 'low'", []).unwrap();
    let summed = "insert into compactions (id, task, place, asked_at) values ('c', 't1', 'r1', 1)";
    before.0.execute(summed, []).unwrap();
    drop(before);
    let db = h.open(MIGRATIONS).unwrap();
    let turn = db.last_turn("t1").unwrap().unwrap();
    let how = (turn.ai, turn.model.as_str(), turn.effort.as_str(), turn.rests);
    assert_eq!(how, (Ai::CODEX, "gpt", "low", 0));
    assert_eq!(db.ai_of("r1").unwrap(), Some(Ai::CODEX));
    assert_eq!(db.ai_of("c").unwrap(), Some(Ai::CODEX), "what summed it up, too");
    assert!(db.running().unwrap().is_empty());
}

#[test]
fn a_title_of_before_is_not_asked_for_again() {
    let h = History::version_1(1);
    drop(h.open(&MIGRATIONS[..20]).unwrap());
    let db = h.open(MIGRATIONS).unwrap();
    assert_nothing_lost(&db);
    assert!(!db.wants_title("t1").unwrap());
    assert!(!db.name_task("t1", "Another one", false).unwrap());
}

#[test]
fn each_step_runs_once_and_leaves_a_copy_of_before() {
    let h = History::version_1(1);
    // While someone else has it open, the latest change stays in the "-wal" file.
    let other = Connection::open(h.path()).unwrap();
    other.execute("insert into allowed values ('p1', 'recent')", []).unwrap();
    for _ in 0..2 {
        let db = h.open(&[MIGRATIONS[0], ADD_NOTE]).unwrap();
        assert_eq!((version(&db.0), has_note(&db.0)), (2, true));
        assert_nothing_lost(&db);
    }
    drop(other);
    assert_eq!(h.files(), ["lacrax.db", "lacrax.v1.db"]);
    let copy = Db(Connection::open(h.0.join("lacrax.v1.db")).unwrap());
    assert_eq!((version(&copy.0), has_note(&copy.0)), (1, false));
    assert_eq!(copy.allowed().unwrap().len(), 2, "the copy missed the latest change");
    assert_nothing_lost(&copy);
}

#[test]
fn a_step_that_fails_leaves_the_history_as_it_was() {
    let h = History::version_1(1);
    let x = h.open(&[MIGRATIONS[0], ADD_NOTE, "alter table nowhere add column x;"]).err();
    assert_eq!(x.unwrap().reason, Reason::HistoryMigration);
    let db = h.open(&[MIGRATIONS[0]]).unwrap();
    assert_eq!((version(&db.0), has_note(&db.0)), (1, false));
    assert_nothing_lost(&db);
}

#[test]
fn without_a_copy_nothing_is_migrated() {
    let h = History::version_1(1);
    fs::create_dir(h.0.join("lacrax.v1.db")).unwrap();
    let x = h.open(&[MIGRATIONS[0], ADD_NOTE]).err();
    assert_eq!(x.unwrap().reason, Reason::HistoryBackup);
    let c = Connection::open(h.path()).unwrap();
    assert_eq!((version(&c), has_note(&c)), (1, false));
}

#[test]
fn a_newer_history_is_refused_untouched() {
    let h = History::version_1(MIGRATIONS.len() as u32 + 1);
    let before = fs::read(h.path()).unwrap();
    let x = Db::open(&h.path()).err();
    assert_eq!(x.unwrap().reason, Reason::HistoryNewer);
    assert_eq!(h.files(), ["lacrax.db"]);
    assert!(fs::read(h.path()).unwrap() == before, "the file changed");
}

#[test]
fn a_step_can_rebuild_a_table_that_others_point_to() {
    let rebuild = "create table new_projects (id text primary key, name text not null, path text not null unique, color text);
         insert into new_projects select id, name, path, null from projects;
         drop table projects;
         alter table new_projects rename to projects;";
    let h = History::version_1(1);
    let db = h.open(&[MIGRATIONS[0], rebuild]).unwrap();
    assert_nothing_lost(&db);
    let loose = db.change("insert into allowed values ('missing', 'ls')", []);
    assert!(loose.is_err(), "references are checked again");
    drop(db);

    let h = History::version_1(1);
    assert!(h.open(&[MIGRATIONS[0], "delete from projects;"]).is_err(), "left loose tasks");
    assert_nothing_lost(&h.open(&[MIGRATIONS[0]]).unwrap());
}

#[test]
fn a_damaged_history_says_so_and_where_it_is() {
    let h = History::empty();
    fs::write(h.path(), "not a database, just some text that is long enough").unwrap();
    let x = Db::open(&h.path()).err().unwrap();
    assert!(x.reason == Reason::HistoryDamaged && x.detail.contains("lacrax.db"), "{x:?}");

    let x = Db::open(&h.0).err().unwrap();
    assert_eq!(x.reason, Reason::HistoryUnreadable);
}
