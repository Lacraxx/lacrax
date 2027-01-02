//! `lacrax voice <folder>`: hears one dictation after another, until nobody speaks to it.

use super::{
    files::{Place, Speed},
    text::{marked, named, tidy},
};
use crate::common::{Res, as_list, as_text};
use base64::{Engine as _, prelude::BASE64_STANDARD};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    io::{BufRead, stdin},
    sync::mpsc::{self, Receiver},
    thread,
    time::Instant,
};

/// Of one second.
pub(super) const SAMPLES: usize = 16_000;
/// Reading it all again fixes the names, but nobody waits longer than this for it.
const LONGEST_READ: f32 = 1.5;

/// In thousandths: how often it writes, and how much it waits to hear before that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pace {
    pub step: i32,
    pub ahead: i32,
}

/// The model was taught with these: it runs with others, and understands less.
const PACES: [Pace; 3] = [
    Pace { step: 160, ahead: 560 },
    Pace { step: 560, ahead: 560 },
    Pace { step: 1040, ahead: 1040 },
];

/// The quickest that this computer keeps up with, with room to spare. `took`: what one step does.
fn pace_for(took: f32) -> Pace {
    let keeps_up = |p: &&Pace| took < p.step as f32 / 1000.0 * 0.6;
    *PACES.iter().find(keeps_up).unwrap_or(&PACES[2])
}

/// How long each step took in a dictation, in seconds. One word is too little to know it by.
fn step_took(worked: f32, long: f32, step: i32) -> Option<f32> {
    (long > 5.0).then(|| worked * step as f32 / 1000.0 / long)
}

/// Who writes down what is heard. What it is sure of never changes; the rest still can.
pub(super) trait Writer {
    fn begin(&mut self, language: &str, pace: Pace) -> Res<()>;
    fn feed(&mut self, samples: &[f32]) -> Res<(String, String)>;
    fn end(&mut self) -> Res<String>;
    fn forget(&mut self);
    /// All of it at once, knowing how these words are written.
    fn read(&mut self, samples: &[f32], language: &str, words: &[String]) -> Res<String>;
}

/// What is known of how quick it goes after one more dictation. `now`: how long its steps took.
fn followed(known: Speed, now: f32) -> Speed {
    let is_slow = pace_for(now).step > pace_for(known.took).step;
    match known.slow {
        // Something else may have been using the computer. Twice in a row, it is how it is now.
        None if is_slow => Speed { slow: Some(now), ..known },
        Some(before) if is_slow => Speed { took: now.min(before), slow: None },
        _ => Speed { took: f32::midpoint(known.took, now), slow: None },
    }
}

/// How quick it goes here, as it was found out the first time.
struct Known<'a> {
    speed: Option<Speed>,
    keep: &'a dyn Fn(Speed),
}

enum Order {
    /// `turn`: which one it is, for what it says to come back with it.
    Listen {
        turn: u64,
        language: String,
        words: Vec<String>,
    },
    Hear(Vec<f32>),
    Stop,
    Forget,
}

fn order(v: &Value) -> Option<Order> {
    if let Some(told) = v.get("listen") {
        let words = as_list(&told["words"]).map(|w| as_text(w).to_owned()).collect();
        let turn = told["turn"].as_u64().unwrap_or_default();
        return Some(Order::Listen { turn, language: as_text(&told["language"]).into(), words });
    }
    if let Some(heard) = v["hear"].as_str() {
        let bytes = BASE64_STANDARD.decode(heard).ok()?;
        let samples = bytes.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b));
        return Some(Order::Hear(samples.collect()));
    }
    match () {
        () if v["stop"] == true => Some(Order::Stop),
        () if v["forget"] == true => Some(Order::Forget),
        () => None,
    }
}

/// Entry point. Without its input it leaves on its own, as when Lacrax closes.
pub(super) fn run(place: &Place, is_plain: bool) {
    let (tell, orders) = mpsc::channel();
    thread::spawn(move || {
        for line in stdin().lock().lines().map_while(Result::ok) {
            let told = serde_json::from_str(&line).ok().as_ref().and_then(order);
            if told.is_some_and(|o| tell.send(o).is_err()) {
                break;
            }
        }
        // Right now: while the engine opens it would not know for many seconds.
        std::process::exit(0);
    });
    let known = Known { speed: place.speed(), keep: &|speed| place.keep_speed(speed) };
    let ended = open(place, is_plain).and_then(|mut w| serve(&mut *w, &orders, &say, known));
    if let Err(problem) = ended {
        say(&json!({"failed": problem}));
        std::process::exit(1);
    }
}

fn say(v: &Value) {
    println!("{v}");
}

#[cfg(windows)]
fn open(place: &Place, is_plain: bool) -> Res<Box<dyn Writer>> {
    let half = thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(2, 6);
    let library =
        super::library::Library::open(&place.engine(), &place.model(), is_plain, half as i32)?;
    Ok(Box::new(library))
}

#[cfg(not(windows))]
fn open(_: &Place, _: bool) -> Res<Box<dyn Writer>> {
    Err(crate::common::Reason::VoiceFailed.into())
}

/// What was asked and nobody has got to yet. What came while it was busy goes together.
struct Orders<'a> {
    from: &'a Receiver<Order>,
    left: VecDeque<Order>,
}

impl Orders<'_> {
    /// Nothing: nobody will ask for anything else.
    fn next(&mut self) -> Option<Order> {
        if self.left.is_empty() {
            self.left.push_back(self.from.recv().ok()?);
        }
        self.left.extend(self.from.try_iter());
        let mut heard = Vec::new();
        while let Some(Order::Hear(_)) = self.left.front() {
            let Some(Order::Hear(more)) = self.left.pop_front() else { break };
            heard.extend(more);
        }
        if heard.is_empty() { self.left.pop_front() } else { Some(Order::Hear(heard)) }
    }
}

/// Once for each computer, and it can take many seconds: a graphics card gets its programs ready.
fn try_out(w: &mut dyn Writer) -> Res<f32> {
    let quiet = vec![0.0; SAMPLES * 12];
    // As long as what it looks at each time that it writes.
    let step = &quiet[..SAMPLES * 6];
    w.read(step, "en", &[])?;
    let began = Instant::now();
    w.read(step, "en", &[])?;
    let took = began.elapsed().as_secs_f32();
    // All that a dictation does, so that the first one of the person does not wait for it.
    w.read(&quiet, "en", &["Lacrax".into()])?;
    w.begin("en", pace_for(took))?;
    w.feed(&quiet[..SAMPLES * 2])?;
    w.end()?;
    Ok(took)
}

fn serve(
    w: &mut dyn Writer,
    from: &Receiver<Order>,
    say: &dyn Fn(&Value),
    known: Known,
) -> Res<()> {
    let mut speed = match known.speed {
        Some(speed) => speed,
        None => Speed { took: try_out(w)?, slow: None },
    };
    if known.speed.is_none() {
        (known.keep)(speed);
    }
    let mut orders = Orders { from, left: VecDeque::new() };
    while let Some(order) = orders.next() {
        // Anything else is of a dictation that is over.
        if let Order::Listen { turn, language, words } = order {
            let say = |mut v: Value| {
                v["of"] = json!(turn);
                say(&v);
            };
            let now = dictation(w, &mut orders, &say, speed.took, (&language, &words))?;
            if let Some(now) = now {
                speed = followed(speed, now);
                (known.keep)(speed);
            }
        }
    }
    Ok(())
}

/// Until the person stops, or changes their mind. It says how long each step took.
fn dictation(
    w: &mut dyn Writer,
    orders: &mut Orders,
    say: &dyn Fn(Value),
    took: f32,
    (language, words): (&str, &[String]),
) -> Res<Option<f32>> {
    let pace = pace_for(took);
    w.begin(language, pace)?;
    let mut all: Vec<f32> = Vec::new();
    let mut worked = 0.0;
    let mut last = (String::new(), String::new());
    while let Some(order) = orders.next() {
        match order {
            Order::Hear(samples) => {
                let began = Instant::now();
                let now = w.feed(&samples)?;
                worked += began.elapsed().as_secs_f32();
                all.extend(samples);
                if now != last {
                    let (sure, unsure) = tidy(&now.0, &now.1);
                    let (sure, unsure) = (named(&sure, words), named(&unsure, words));
                    say(json!({"heard": {"sure": sure, "unsure": unsure}}));
                    last = now;
                }
            }
            Order::Stop => {
                let live = w.end()?;
                let long = all.len() as f32 / SAMPLES as f32;
                // Read whole it knows the names, but a long one would keep the person waiting.
                let is_short = long / 6.0 * took <= LONGEST_READ && !live.trim().is_empty();
                let read = is_short.then(|| w.read(&all, language, words)).transpose()?;
                let live = tidy(&live, "").0;
                let read = read.filter(|t| !t.trim().is_empty());
                let text = read.map_or_else(|| live.clone(), |t| marked(&tidy(&t, "").0, &live));
                say(json!({"said": named(text.trim(), words)}));
                return Ok(step_took(worked, long, pace.step));
            }
            Order::Forget => break,
            // Another one began, and nobody waits for this one.
            listen @ Order::Listen { .. } => {
                orders.left.push_front(listen);
                break;
            }
        }
    }
    w.forget();
    Ok(None)
}

#[cfg(test)]
mod tests;
