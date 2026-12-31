//! What the person says, written down on this computer: none of it ever leaves it.

mod files;
mod hearing;
#[cfg(windows)]
mod library;
mod text;

use crate::{
    ai::pipe::{Input, Pipe},
    common::{Problem, Reason, Res, lock, no_window},
};
use base64::{Engine as _, prelude::BASE64_STANDARD};
use files::Place;
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    env,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};

/// For what is left to write once the person stops.
const PATIENCE: Duration = Duration::from_secs(20);
/// It takes from 200 MB to 1 GB: with nobody speaking for this long, it goes.
const IDLE: Duration = Duration::from_secs(300);
/// Got ready, and then nobody spoke.
const UNUSED: Duration = Duration::from_secs(45);
/// What an installer can keep somebody waiting. With a common connection it takes one minute.
const LONGEST: Duration = Duration::from_secs(240);
/// How the words of any project are written, whatever language the person speaks.
const KNOWN: &str = "Lacrax Claude Codex TypeScript JavaScript React commit push pull request merge branch develop main backend frontend endpoint hook build deploy token prompt bug test script login dashboard GitHub README API JSON CSS HTML SQL npm";

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum VoiceStage {
    /// This system has none.
    None,
    Missing,
    Coming,
    Ready,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct VoiceInfo {
    pub stage: VoiceStage,
    /// From 0 to 1, how much of it is here.
    pub share: f64,
    /// Why it could not come, or why it stopped hearing.
    pub error: Option<Problem>,
}

/// So far. What it is not sure of can still change.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Heard {
    pub sure: String,
    pub unsure: String,
}

pub enum News {
    Info(VoiceInfo),
    Heard(Heard),
}

/// One dictation. All of it is kept until it ends: if the one that hears falls, another goes on.
struct Talk {
    turn: u64,
    asked: Value,
    heard: Vec<Value>,
    is_ending: bool,
    has_fallen: bool,
    answer: Sender<Res<String>>,
}

#[derive(Default)]
struct Now {
    ear: Option<(u64, Input)>,
    ears: u64,
    turns: u64,
    talk: Option<Talk>,
    answer: Option<Receiver<Res<String>>>,
    used_at: Option<Instant>,
    has_heard: bool,
}

impl Now {
    fn say(&self, v: &Value) {
        if let Some((_, input)) = &self.ear {
            input.say(v);
        }
    }
}

pub struct Voice {
    /// This same one, that hears apart: if the engine breaks, Lacrax goes on.
    program: PathBuf,
    place: Place,
    /// It is not of somebody who put it there by hand.
    is_brought: bool,
    tell: Box<dyn Fn(News) + Send + Sync>,
    /// Why the last time it could not.
    error: Mutex<Option<Problem>>,
    is_coming: AtomicBool,
    is_leaving: AtomicBool,
    /// How many programs hear, or have not left yet.
    open: AtomicUsize,
    now: Mutex<Now>,
}

impl Voice {
    /// `own`: a folder that already has it. Then nothing is ever brought.
    pub fn new(
        program: PathBuf,
        home: &Path,
        own: Option<PathBuf>,
        tell: impl Fn(News) + Send + Sync + 'static,
    ) -> Arc<Self> {
        let is_brought = own.is_none() && cfg!(all(windows, target_arch = "x86_64"));
        let place = own
            .map_or_else(|| Place::in_home(home), |p| Place::at(&p.to_string_lossy().into_owned()));
        Arc::new(Self {
            program,
            place,
            is_brought,
            tell: Box::new(tell),
            error: Mutex::default(),
            is_coming: AtomicBool::default(),
            is_leaving: AtomicBool::default(),
            open: AtomicUsize::default(),
            now: Mutex::default(),
        })
    }

    pub fn info(&self) -> VoiceInfo {
        let stage = match () {
            () if self.place.is_ready() => VoiceStage::Ready,
            () if self.is_coming.load(SeqCst) => VoiceStage::Coming,
            () if self.is_brought => VoiceStage::Missing,
            () => VoiceStage::None,
        };
        let share = if stage == VoiceStage::Ready { 1.0 } else { self.place.share() };
        VoiceInfo { stage, share, error: lock(&self.error).clone() }
    }

    fn tell_info(&self) {
        (self.tell)(News::Info(self.info()));
    }

    /// The installer brings it. If it could not, it comes by itself, and nobody has to wait for it.
    pub fn get_ready(self: &Arc<Self>) {
        // Lacrax was about to close for a new version, and that could not be put in.
        self.is_leaving.store(false, SeqCst);
        self.try_it_out();
        if !self.is_brought || self.place.is_ready() || self.is_coming.swap(true, SeqCst) {
            return;
        }
        let voice = self.clone();
        thread::spawn(move || {
            *lock(&voice.error) = None;
            let came = voice.bring(&|_| ());
            voice.is_coming.store(false, SeqCst);
            *lock(&voice.error) = came.err();
            voice.tell_info();
            voice.try_it_out();
        });
    }

    /// The first time that it opens on a computer takes long, and nobody has to see it.
    fn try_it_out(self: &Arc<Self>) {
        if self.place.is_ready() && self.place.speed().is_none() {
            let _ = self.prepare();
        }
    }

    fn bring(&self, told: &dyn Fn(f64)) -> Res<()> {
        let last = Mutex::new(-1);
        self.place.bring(&|| {
            let share = self.place.share();
            let percent = (share * 100.0) as i32;
            if std::mem::replace(&mut *lock(&last), percent) != percent {
                told(share);
                self.tell_info();
            }
            !self.is_leaving.load(SeqCst)
        })
    }

    /// Before Lacrax closes: what is on its way is left as it is, and goes on the next time.
    pub fn leave(&self) {
        self.is_leaving.store(true, SeqCst);
        if let Some((_, input)) = lock(&self.now).ear.take() {
            input.close();
        }
        let is_busy = || self.is_coming.load(SeqCst) || self.open.load(SeqCst) > 0;
        for _ in 0..40 {
            if !is_busy() {
                return;
            }
            thread::sleep(Duration::from_millis(50));
        }
    }

    /// Opening takes a second or two: the person is about to speak.
    pub fn prepare(self: &Arc<Self>) -> Res<()> {
        if !self.place.is_ready() {
            return Err(Reason::VoiceNotBrought.into());
        }
        self.open(&mut lock(&self.now))
    }

    fn open(self: &Arc<Self>, now: &mut Now) -> Res<()> {
        now.used_at = Some(Instant::now());
        if now.ear.is_some() {
            return Ok(());
        }
        let is_plain = self.place.is_plain();
        let mut c = Command::new(&self.program);
        c.arg("voice").arg(self.place.folder()).args(is_plain.then_some("plain"));
        let pipe = Pipe::open(no_window(&mut c), Stdio::null())
            .map_err(|e| Reason::VoiceFailed.with(e))?;
        now.ears += 1;
        let id = now.ears;
        now.ear = Some((id, pipe.input.clone()));
        now.has_heard = false;
        self.open.fetch_add(1, SeqCst);
        let voice = self.clone();
        thread::spawn(move || voice.follow(id, pipe, is_plain));
        let voice = self.clone();
        thread::spawn(move || voice.let_go_of(id));
        Ok(())
    }

    /// `names`: of what the person works with, for them to be written as they are.
    pub fn listen(self: &Arc<Self>, language: &str, names: &[String]) -> Res<()> {
        if !self.place.is_ready() {
            return Err(Reason::VoiceNotBrought.into());
        }
        *lock(&self.error) = None;
        let mut now = lock(&self.now);
        self.open(&mut now)?;
        let known = names.iter().map(String::as_str).chain(KNOWN.split(' '));
        let words: Vec<_> = known.filter(|w| !w.trim().is_empty()).collect();
        now.turns += 1;
        let turn = now.turns;
        let asked = json!({"listen": {"turn": turn, "language": language, "words": words}});
        now.say(&asked);
        let (answer, answered) = mpsc::channel();
        now.answer = Some(answered);
        let heard = Vec::new();
        now.talk = Some(Talk { turn, asked, heard, is_ending: false, has_fallen: false, answer });
        now.has_heard = true;
        Ok(())
    }

    /// What the microphone took: numbers of 32 bits, 16.000 for each second.
    pub fn hear(&self, samples: &[u8]) {
        let v = json!({"hear": BASE64_STANDARD.encode(samples)});
        let mut now = lock(&self.now);
        if now.talk.is_some() {
            now.say(&v);
        }
        if let Some(talk) = &mut now.talk {
            talk.heard.push(v);
        }
    }

    /// All that was said, once the last of it is written.
    pub fn stop(&self) -> Res<String> {
        let (answer, turn) = {
            let mut now = lock(&self.now);
            if let Some(talk) = &mut now.talk {
                talk.is_ending = true;
            }
            now.say(&json!({"stop": true}));
            (now.answer.take().ok_or(Reason::VoiceFailed)?, now.turns)
        };
        let said = answer.recv_timeout(PATIENCE);
        let mut now = lock(&self.now);
        now.used_at = Some(Instant::now());
        // Another one may have begun meanwhile, and it goes on.
        if now.turns == turn {
            now.talk = None;
        }
        said.unwrap_or_else(|e| Err(Reason::VoiceFailed.with(e)))
    }

    /// The person changed their mind.
    pub fn forget(&self) {
        let mut now = lock(&self.now);
        now.say(&json!({"forget": true}));
        (now.talk, now.answer, now.used_at) = (None, None, Some(Instant::now()));
    }

    /// What it says until it leaves, and what to do if nobody told it to.
    fn follow(self: Arc<Self>, id: u64, mut pipe: Pipe, is_plain: bool) {
        let mut why = Problem::from(Reason::VoiceFailed);
        while let Some(v) = pipe.next() {
            if let Some(failed) = v.get("failed") {
                why = serde_json::from_value(failed.clone()).unwrap_or(why);
                continue;
            }
            let mut now = lock(&self.now);
            // Late, and of one that was left.
            if now.talk.as_ref().is_none_or(|talk| v["of"] != talk.turn) {
                continue;
            }
            if let Some(said) = v["said"].as_str() {
                if let Some(talk) = now.talk.take() {
                    let _ = talk.answer.send(Ok(said.into()));
                }
            } else {
                drop(now);
                let part = |name: &str| v["heard"][name].as_str().unwrap_or_default().to_owned();
                (self.tell)(News::Heard(Heard { sure: part("sure"), unsure: part("unsure") }));
            }
        }
        pipe.let_go();
        self.open.fetch_sub(1, SeqCst);
        let mut now = lock(&self.now);
        if now.ear.as_ref().is_none_or(|(own, _)| *own != id) {
            return;
        }
        now.ear = None;
        // Most of what makes it fall is a graphics card that does not get on with it.
        if !is_plain {
            self.place.go_plain();
        }
        let Some(mut talk) = now.talk.take() else {
            drop(now);
            // For the person not to wait for it the first time that they speak.
            if !is_plain {
                self.try_it_out();
            }
            return;
        };
        if !talk.has_fallen && !is_plain && self.open(&mut now).is_ok() {
            talk.has_fallen = true;
            now.say(&talk.asked);
            talk.heard.iter().for_each(|v| now.say(v));
            if talk.is_ending {
                now.say(&json!({"stop": true}));
            }
            now.talk = Some(talk);
            return;
        }
        drop(now);
        *lock(&self.error) = Some(why.clone());
        let _ = talk.answer.send(Err(why));
        self.tell_info();
    }

    /// Without its input it leaves on its own.
    fn let_go_of(&self, id: u64) {
        loop {
            thread::sleep(Duration::from_secs(15));
            let mut now = lock(&self.now);
            if now.ear.as_ref().is_none_or(|(own, _)| *own != id) {
                return;
            }
            // While it is tried out nobody speaks, and an old computer takes its time.
            let is_unused = !now.has_heard && self.place.speed().is_some();
            let patience = if is_unused { UNUSED } else { IDLE };
            let is_idle = now.used_at.is_some_and(|at| at.elapsed() > patience);
            if now.talk.is_none() && is_idle {
                if let Some((_, input)) = now.ear.take() {
                    input.close();
                }
                return;
            }
        }
    }
}

/// `lacrax voice <folder>` hears. For the installer, `lacrax voice bring <its line> <words>`.
pub fn run(told: &[String]) {
    let home = env::var_os("LACRAX_HOME").map(PathBuf::from);
    match told {
        [what, line, words] if what == "bring" => {
            if let Some(home) = home.or_else(|| Some(env::home_dir()?.join(".lacrax"))) {
                let line = line.parse().unwrap_or_default();
                bring_while_installing(&Place::in_home(&home), &|percent| {
                    tell_installer(line, &format!("{words}: {percent} %"));
                });
            }
        }
        [folder, how @ ..] => {
            hearing::run(&Place::at(folder), how.first().is_some_and(|h| h == "plain"));
        }
        [] => {}
    }
}

/// It says how it goes, and nobody waits for ever: what is left comes with Lacrax open.
fn bring_while_installing(place: &Place, tell: &dyn Fn(i32)) {
    let began = Instant::now();
    let last = Mutex::new(-1);
    let _ = place.bring(&|| {
        let percent = (place.share() * 100.0) as i32;
        if std::mem::replace(&mut *lock(&last), percent) != percent {
            tell(percent);
        }
        began.elapsed() < LONGEST
    });
}

/// `line`: the one where the installer says what it is doing, by the number of its window.
#[cfg(windows)]
fn tell_installer(line: isize, text: &str) {
    use windows::Win32::{
        Foundation::{HWND, LPARAM},
        UI::WindowsAndMessaging::{SendMessageW, WM_SETTEXT},
    };
    let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let line = HWND(line as *mut _);
    // SAFETY: Windows takes the text there itself, and it stays here until it has been read.
    unsafe { SendMessageW(line, WM_SETTEXT, None, Some(LPARAM(text.as_ptr() as isize))) };
}

#[cfg(not(windows))]
fn tell_installer(_: isize, _: &str) {}
