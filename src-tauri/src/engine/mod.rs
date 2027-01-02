//! Creates tasks, watches their processes and decides their status. Knows nothing of the window.

use crate::{
    ai::{self, Ai, Attached, Run, permissions},
    common::{Log, Problem, Reason, Res, lock},
    db::{Agent, Db, Decision, Key, Project, SavedTask, Settings, Status, Task, Turn},
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
};

mod accounts;
mod agents;
mod arrivals;
mod asked;
mod attached;
mod chats;
mod checks;
mod compact;
mod context;
mod conversation;
mod copies;
mod folder;
mod github;
mod handover;
mod helper;
mod left;
mod programs;
mod projects;
mod review;
mod rewind;
mod said;
mod turns;
mod unkept;
mod watch;
mod words;

pub use crate::db::{Review, SpentLimit};
pub use accounts::AiAccount;
pub use agents::{AgentPage, FileEdit, Made, NewAgent, Stage, Suggestion, Talk};
pub use attached::{Looked, look_at};
pub use checks::{CheckRow, KnownCheck, Looking, ProjectChecks, TaskChecks, run_checks};
use conversation::Readers;
pub use github::ProjectRepo;
pub use projects::ProjectPage;
pub use review::{Delivery, PlacedComment, TaskReview};
pub use rewind::RewindCheck;
pub use said::Said;
pub use words::ToAvoid;

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The task list or something in it changed.
    Tasks,
    /// There is something new in this conversation: of a task, or of an agent being built.
    Conversation(String),
    /// How this project is checked, or how the work of this task came out.
    Checks(String),
    /// Whose account an AI works with, or what is left of its plan.
    Account,
    Notice(Notice),
    /// What this task asked for no longer waits: a notice of it would be old.
    Settled(String),
    /// Something failed behind the window, where nobody was waiting for an answer.
    Trouble(Problem),
}

/// Something the person should know, for the window to put in words.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Notice {
    pub task: String,
    pub title: String,
    /// The name of its project.
    pub project: String,
    pub ai: Ai,
    pub status: Status,
    #[cfg_attr(test, ts(type = "Decision | null"))]
    pub decision: Option<Decision>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ImageAttachment {
    pub mime: String,
    pub data: String,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default)]
pub struct Prompt {
    pub text: String,
    pub images: Vec<ImageAttachment>,
    /// Files and folders of the person. Only their paths count.
    pub attached: Vec<Attached>,
    /// Those of its comments that go with it, by their id. A new task has none.
    pub comments: Vec<String>,
    /// Nothing: whoever does it now. Another one reads first all that was said.
    #[cfg_attr(test, ts(type = "Ai"))]
    pub ai: Option<Ai>,
    /// Only for a new task: who does it, if it is not the AI as it comes.
    pub agent: String,
    pub model: String,
    pub effort: String,
    pub permissions: String,
}

impl Prompt {
    /// What the person wrote. With nothing in it, there is nothing to ask for.
    fn words(&self) -> Res<&str> {
        let text = self.text.trim();
        if text.is_empty() { Err(Reason::PromptEmpty.into()) } else { Ok(text) }
    }
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct AppState {
    pub projects: Vec<Project>,
    pub tasks: Vec<Task>,
    pub agents: Vec<Agent>,
    /// What the person keeps to ask for it again.
    pub saved: Vec<SavedTask>,
    pub settings: Settings,
    pub allowed: Vec<crate::db::AllowedCommand>,
    pub accounts: Vec<AiAccount>,
    /// What this version brings, until the person has seen it.
    pub news: Option<News>,
    /// The task that was open when an update closed the window.
    pub reopen: Option<String>,
    pub version: &'static str,
}

/// What a version brings: for the first time it opens.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct News {
    pub version: String,
    /// The Highlights of its release, in English.
    pub notes: String,
}

impl News {
    /// Only for the version that is running: the installer may have failed.
    pub fn of(self, running: &str) -> Option<Self> {
        (self.version == running).then_some(self)
    }
}

/// What is left in the file that ends a turn when it was the person who ended it.
const STOPPED: &str = "stopped";

pub struct Engine {
    home: PathBuf,
    program: PathBuf,
    db: Mutex<Db>,
    log: Log,
    reopen: Option<String>,
    readers: Mutex<Readers>,
    /// Whatever changes a task holds it, and reads the task after taking it: never before.
    step: Mutex<()>,
    /// No task begins in a project that goes away meanwhile. Taken before the other two.
    creating: Mutex<()>,
    /// The files where the tasks work: taken before `step`, never after.
    folders: Mutex<()>,
    /// Which tasks cannot work in a copy. Taken for a moment, with nothing else inside.
    copying: Mutex<copies::Copying>,
    /// Who writes something for the person right now. Taken after `step`.
    writing: words::Writing,
    /// What winget is bringing, by its name there, each with its pid and when it began.
    installing: Mutex<Vec<(&'static str, u32, u64)>>,
    /// The windows where the person signs in to an account, each with its pid and when it began.
    signing: Mutex<Vec<(Ai, u32, u64)>>,
    /// Lacrax is closing for good: nothing else starts, and nobody is told.
    leaving: AtomicBool,
    notify: Box<dyn Fn(Event) + Send + Sync>,
}

impl Engine {
    pub fn new(
        home: PathBuf,
        program: PathBuf,
        notify: impl Fn(Event) + Send + Sync + 'static,
    ) -> Res<Self> {
        fs::create_dir_all(&home)
            .map_err(|e| Reason::HomeUnavailable.with(format!("{}: {e}", home.display())))?;
        let db = Db::open(&home.join("lacrax.db"))?;
        words::forget_old(&home);
        let in_use = helper::helpers_in_use(&home, &db);
        let program =
            helper::permission_helper(&home, &program, in_use.as_deref()).unwrap_or(program);
        // Only this once: the next time it opens on what waits for the person.
        let reopen = db.data(Key::Reopen);
        db.set_data(Key::Reopen, &())?;
        let engine = Self {
            reopen,
            log: Log::new(&home),
            home,
            program,
            db: Mutex::new(db),
            readers: Mutex::default(),
            step: Mutex::default(),
            creating: Mutex::default(),
            folders: Mutex::default(),
            copying: Mutex::default(),
            writing: Mutex::default(),
            installing: Mutex::default(),
            signing: Mutex::default(),
            leaving: AtomicBool::default(),
            notify: Box::new(notify),
        };
        engine.know_gits()?;
        engine.know_copies()?;
        // Before anybody looks at those folders.
        let halfway = engine.db().halfway_arrivals()?;
        for a in &halfway {
            engine.guard("putting files back", || engine.undo_arrival(a));
        }
        Ok(engine)
    }

    pub fn db(&self) -> MutexGuard<'_, Db> {
        lock(&self.db)
    }

    fn run(&self, turn: &str) -> Run {
        Run::of(&self.home, turn)
    }

    pub fn load_state(&self) -> Res<AppState> {
        let mut tasks = self.db().tasks()?;
        let behind: Vec<_> = tasks.iter().map(|t| self.behind(t, &tasks)).collect();
        let running = self.db().running()?;
        let before = self.db().before()?;
        for (t, behind) in tasks.iter_mut().zip(behind) {
            t.behind = behind;
            t.running = running.iter().filter(|r| r.task == t.id).cloned().collect();
            let own = before.iter().filter(|(task, _)| *task == t.id);
            t.before = own.map(|(_, choice)| choice.clone()).collect();
            t.is_apart = self.is_in_copy(t) && !t.status.is_open();
            if let Some(Decision::Permission(asked)) = &t.decision {
                t.wants = asked.chore();
            }
        }
        for t in tasks.iter_mut().filter(|t| t.status == Status::Running) {
            t.doing = self.doing(&t.id);
        }
        let db = self.db();
        let (projects, mut saved) = (db.projects()?, db.saved_tasks()?);
        // What is of a project that the person took out waits, out of sight, for it to come back.
        let is_here = |id: &str| id.is_empty() || projects.iter().any(|p| p.id == id);
        tasks.retain(|t| is_here(&t.project));
        saved.retain(|s| is_here(&s.project));
        Ok(AppState {
            projects,
            tasks,
            agents: db.agents()?,
            saved,
            settings: db.settings(),
            allowed: db.allowed()?,
            accounts: db
                .everyone()
                .into_iter()
                .map(|(ai, name)| AiAccount {
                    ai,
                    name,
                    account: db.data(Key::Account(ai)),
                    limits: db.data(Key::Limits(ai)).unwrap_or_default(),
                })
                .collect(),
            news: db.data::<News>(Key::News).and_then(|n| n.of(env!("CARGO_PKG_VERSION"))),
            reopen: self.reopen.clone(),
            version: env!("CARGO_PKG_VERSION"),
        })
    }

    pub fn answer(
        &self,
        id: &str,
        request: &str,
        allow: bool,
        message: Option<&str>,
        always: bool,
    ) -> Res<()> {
        let _step = self.lock_step();
        let t = self.db().task(id)?;
        let asked = match &t.decision {
            Some(Decision::Permission(asked))
                if t.status == Status::Permission && asked.id == request =>
            {
                asked
            }
            _ => return Err(Reason::RequestGone.into()),
        };
        let turn = self.last_turn(id)?;
        // Only where it could be said: neither a plan nor what always asks changes how it goes on.
        let always = allow && always && !asked.once;
        if always {
            // First: if Lacrax closes in between, it never works more alone than its task says.
            self.db().set_permissions(id, permissions::AUTO)?;
        }
        let answered = permissions::answer(&self.run(&turn.id), request, allow, message, always);
        if always && answered.is_err() {
            self.db().set_permissions(id, &t.permissions)?;
        }
        answered?;
        if always {
            self.guard("the mode of what waits", || self.leave_waiting_alone(&self.run(&turn.id)));
        }
        self.db().set_status(id, Status::Running, None)?;
        self.tasks_changed();
        self.settled(id);
        Ok(())
    }

    /// The person has it in front: what it ended with is no longer news.
    pub fn see(&self, id: &str) -> Res<()> {
        let is_new = self.db().see(id)?;
        if is_new {
            self.tasks_changed();
        }
        Ok(())
    }

    pub fn stop(&self, id: &str) -> Res<()> {
        {
            let _step = self.lock_step();
            if !self.cut(id)? {
                return self.stop_now(id);
            }
        }
        self.end_in_copy(id)
    }

    /// Only the agent of one that works in a copy: what it did still has to get to the folder.
    fn cut(&self, id: &str) -> Res<bool> {
        let t = self.db().task(id)?;
        if !self.is_in_copy(&t) || !t.status.is_open() || t.status == Status::Queued {
            return Ok(false);
        }
        let turn = self.last_turn(id)?;
        ai::stop(turn.pid, turn.started_at);
        fs::write(self.run(&turn.id).done(), STOPPED).map_err(|e| Reason::FileNotSaved.with(e))?;
        Ok(true)
    }

    /// The agents that are alive: at work, or waiting for a permission.
    pub fn active(&self) -> usize {
        let db = self.db();
        let open = db.open_tasks().unwrap_or_default();
        let building = db.open_agent_turns().map_or(0, |all| all.len());
        let summing = db.open_compactions().map_or(0, |all| all.len());
        open.iter().filter(|t| t.status != Status::Queued).count() + building + summing
    }

    /// Before Lacrax closes for good: no agent goes on where nobody would see it.
    pub fn stop_all(&self) {
        let step = self.lock_step();
        // Each one that stops leaves room, and a task that waits its turn would take it.
        self.leaving.store(true, Ordering::Relaxed);
        let mut in_copies = Vec::new();
        self.guard("stopping everything", || {
            let open = self.db().open_tasks()?;
            for t in open.iter().filter(|t| t.status != Status::Queued) {
                self.guard(&format!("task {}", t.id), || {
                    if self.cut(&t.id)? {
                        in_copies.push(t.id.clone());
                        return Ok(());
                    }
                    // One that has just ended keeps its ending. If it cannot be read, it stops too.
                    let read = self.check(t);
                    self.stop_now(&t.id).and(read)
                });
            }
            Ok(())
        });
        // Each one apart: if one cannot be written down, the rest stop all the same.
        self.guard("stopping who sums up", || self.stop_all_compacting());
        self.guard("stopping what they left running", || self.stop_all_running());
        self.guard("stopping who builds agents", || self.stop_builders());
        self.guard("stopping the checks", || self.stop_all_checks());
        self.guard("stopping who proposes checks", || self.stop_all_proposing());
        self.stop_all_words();
        drop(step);
        // What they did gets to the folder now, and not the next time that Lacrax opens.
        for id in &in_copies {
            self.guard(&format!("the work of {id}"), || self.end_in_copy(id));
        }
    }

    /// When and what, the oldest first: never the detail, which can name what is private.
    pub fn last_problems(&self, most: usize) -> Vec<String> {
        self.log.last(most)
    }

    fn tasks_changed(&self) {
        (self.notify)(Event::Tasks);
    }

    fn conversation_changed(&self, id: &str) {
        (self.notify)(Event::Conversation(id.into()));
    }

    fn account_changed(&self) {
        (self.notify)(Event::Account);
    }

    fn settled(&self, task: &str) {
        (self.notify)(Event::Settled(task.into()));
    }

    fn is_leaving(&self) -> bool {
        self.leaving.load(Ordering::Relaxed)
    }

    fn stop_now(&self, id: &str) -> Res<()> {
        self.stop_compacting(id)?;
        let t = self.db().task(id)?;
        if !t.status.is_open() {
            // It may stay for what it left running, which goes on.
            return self.leave_all(|x| x.id == t.id);
        }
        let turn = self.last_turn(id)?;
        ai::stop(turn.pid, turn.started_at);
        let stopped = Decision::Problem(Reason::StoppedByPerson.into());
        self.finish_turn(&t, &turn, Status::Stopped, stopped)?;
        // Nothing else says it, for whoever goes back to this turn.
        let _ = fs::write(self.run(&turn.id).done(), STOPPED);
        Ok(())
    }

    fn last_turn(&self, task: &str) -> Res<Turn> {
        self.db().last_turn(task)?.ok_or(Reason::TaskEmpty.into())
    }

    /// Nobody waits for the answer of what runs here: a failure is written down and shown.
    fn guard(&self, what: &str, f: impl FnOnce() -> Res<()>) {
        // One task that breaks leaves the others, and the watcher, as they were.
        let problem = match catch_unwind(AssertUnwindSafe(f)) {
            Ok(Ok(())) => return,
            Ok(Err(problem)) => problem,
            Err(panic) => {
                let text = panic.downcast_ref::<String>().map(String::as_str);
                let text = text.or(panic.downcast_ref::<&str>().copied());
                Reason::Unexpected.with(text.unwrap_or_default())
            }
        };
        if self.log.write(&format!("{what}: {:?}, {}", problem.reason, problem.detail)) {
            (self.notify)(Event::Trouble(problem));
        }
    }

    fn lock_step(&self) -> MutexGuard<'_, ()> {
        lock(&self.step)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::TestFolder;

    #[test]
    fn after_an_update_the_open_task_comes_back_only_once() {
        let home = TestFolder::new();
        let open = || Engine::new(home.to_path_buf(), "no-program".into(), |_| {}).unwrap();
        open().db().set_data(Key::Reopen, &"a-task").unwrap();
        let reopened = || open().load_state().unwrap().reopen;
        assert_eq!(reopened().as_deref(), Some("a-task"));
        assert_eq!(reopened(), None);
    }

    #[test]
    fn the_news_are_only_those_of_the_version_that_runs() {
        let news = News { version: "0.2.0".into(), notes: "New".into() };
        assert_eq!(news.clone().of("0.2.0"), Some(news.clone()));
        assert_eq!(news.of("0.1.0"), None, "it was not installed in the end");
    }
}
