use super::*;
use std::cell::RefCell;

/// Writes a letter for each sample, and is not sure of the last one.
#[derive(Default)]
struct Fake {
    heard: String,
    asked: Vec<String>,
    reads: Option<String>,
}

impl Writer for Fake {
    fn begin(&mut self, language: &str, pace: Pace) -> Res<()> {
        self.heard.clear();
        self.asked.push(format!("begin {language} {}", pace.step));
        Ok(())
    }
    fn feed(&mut self, samples: &[f32]) -> Res<(String, String)> {
        self.asked.push(format!("feed {}", samples.len()));
        self.heard.extend(samples.iter().map(|s| *s as u8 as char));
        let cut = self.heard.len().saturating_sub(1);
        Ok((self.heard[..cut].into(), self.heard[cut..].into()))
    }
    fn end(&mut self) -> Res<String> {
        Ok(self.heard.clone())
    }
    fn forget(&mut self) {
        self.asked.push("forget".into());
    }
    fn read(&mut self, samples: &[f32], _: &str, words: &[String]) -> Res<String> {
        if samples.len() < SAMPLES {
            self.asked.push(format!("read {} {}", samples.len(), words.join(",")));
        }
        Ok(self.reads.clone().unwrap_or_default())
    }
}

fn hear(text: &str) -> Order {
    Order::Hear(text.bytes().map(f32::from).collect())
}
fn listen() -> Order {
    Order::Listen { turn: 7, language: "es".into(), words: vec!["Lacrax".into()] }
}

fn told(w: &mut Fake, all: Vec<Order>) -> Vec<Value> {
    let (tell, orders) = mpsc::channel();
    all.into_iter().for_each(|o| tell.send(o).unwrap());
    drop(tell);
    let said = RefCell::new(Vec::new());
    let known = Known { speed: Some(Speed { took: 0.01, slow: None }), keep: &|_| () };
    serve(w, &orders, &|v| said.borrow_mut().push(v.clone()), known).unwrap();
    let mut said = said.into_inner();
    // All of it says which one it is of.
    let of = said.iter_mut().map(|v| v.as_object_mut().unwrap().remove("of"));
    assert!(of.into_iter().all(|of| of == Some(json!(7))));
    said
}

#[test]
fn it_goes_as_quickly_as_the_computer_keeps_up_with() {
    let step = |took| pace_for(took).step;
    // A graphics card, the one inside of a laptop, only the processor, and an old one.
    assert_eq!([0.036, 0.15, 0.24, 0.9].map(step), [160, 560, 560, 1040]);
}

#[test]
fn what_is_heard_is_told_as_it_comes_and_read_again_at_the_end() {
    let mut w = Fake { reads: Some("Hola,Lacrax".into()), ..Default::default() };
    let said = told(&mut w, vec![listen(), hear("ho"), hear("la"), Order::Stop]);
    // What came while it was busy went together.
    assert_eq!(
        said,
        [json!({"heard": {"sure": "hol", "unsure": "a"}}), json!({"said": "Hola, Lacrax"}),]
    );
    assert_eq!(w.asked, ["begin es 160", "feed 4", "read 4 Lacrax"]);
}

#[test]
fn a_mark_that_was_seen_is_still_there_once_it_is_read_again() {
    let mut w = Fake { reads: Some("hola lacrax que tal".into()), ..Default::default() };
    let said = told(&mut w, vec![listen(), hear("Hola lacras. Que tal?"), Order::Stop]);
    assert_eq!(said.last(), Some(&json!({"said": "Hola Lacrax. Que tal?"})));
}

#[test]
fn if_reading_it_again_gives_nothing_what_was_heard_stays() {
    let mut w = Fake::default();
    let said = told(&mut w, vec![listen(), hear("hola"), Order::Stop]);
    assert_eq!(said.last(), Some(&json!({"said": "hola"})));
    // With nothing heard there is nothing to read.
    let mut w = Fake::default();
    assert_eq!(told(&mut w, vec![listen(), Order::Stop]), [json!({"said": ""})]);
    assert!(!w.asked.iter().any(|a| a.starts_with("read")));
}

#[test]
fn one_that_is_left_says_nothing_else_and_the_next_begins_from_nothing() {
    let mut w = Fake::default();
    let all = vec![hear("late"), listen(), hear("a"), Order::Forget, listen(), hear("b"), listen()];
    let said = told(&mut w, all);
    let heard: Vec<_> = said.iter().map(|v| v["heard"]["unsure"].clone()).collect();
    assert_eq!(heard, ["a", "b"]);
    assert_eq!(w.asked.iter().filter(|a| *a == "forget").count(), 3);
}

#[test]
fn how_quick_a_computer_is_is_found_out_once_and_followed_from_then_on() {
    let at = |took| Some(Speed { took, slow: None });
    let run = |speed, all: Vec<Order>, w: &mut dyn Writer| {
        let (tell, orders) = mpsc::channel();
        all.into_iter().for_each(|o| tell.send(o).unwrap());
        drop(tell);
        let kept = RefCell::new(Vec::new());
        let known = Known { speed, keep: &|speed| kept.borrow_mut().push(speed) };
        serve(w, &orders, &|_| (), known).unwrap();
        kept.into_inner()
    };
    let mut w = Fake::default();
    assert_eq!(run(None, vec![], &mut w).len(), 1);
    // Trying it out goes through all that a dictation does.
    assert!(w.asked.iter().any(|a| a.starts_with("begin")));
    assert!(run(at(0.01), vec![], &mut Fake::default()).is_empty());

    // One that was slow while something else used the computer is not slow for ever.
    let long = || vec![listen(), Order::Hear(vec![97.0; SAMPLES * 6]), Order::Stop];
    let kept = run(
        at(0.4),
        [long(), long(), long()].into_iter().flatten().collect(),
        &mut Fake::default(),
    );
    let steps: Vec<_> = kept.iter().map(|s| pace_for(s.took).step).collect();
    assert_eq!(steps, [560, 560, 160]);
    // And one that falls behind goes slower. One word is too little to know it by.
    assert_eq!(step_took(6.0, 6.0, 160), Some(0.16));
    assert_eq!(step_took(2.0, 1.0, 160), None);
}

#[test]
fn one_slow_dictation_does_not_make_the_next_one_go_in_blocks() {
    let steps = |all: &[f32]| {
        let mut speed = Speed { took: 0.06, slow: None };
        let mut step = |now: &f32| {
            speed = followed(speed, *now);
            pace_for(speed.took).step
        };
        all.iter().map(&mut step).collect::<Vec<_>>()
    };
    // What the first one took with a graphics card that had nothing ready.
    assert_eq!(steps(&[0.21, 0.06, 0.07]), [160, 160, 160]);
    // Each of them alone is chance.
    assert_eq!(steps(&[0.21, 0.06, 0.21, 0.06]), [160; 4]);
    // Twice in a row it is how the computer is now, and it comes back when it can.
    assert_eq!(steps(&[0.21, 0.2, 0.06, 0.06, 0.06]), [160, 560, 560, 160, 160]);
}

#[test]
fn an_order_is_read_as_it_was_sent() {
    let bytes: Vec<u8> = [0.5_f32, -1.0].iter().flat_map(|s| s.to_le_bytes()).collect();
    let sent = json!({"hear": BASE64_STANDARD.encode(bytes)});
    assert!(matches!(order(&sent), Some(Order::Hear(s)) if s == [0.5, -1.0]));
    let sent = json!({"listen": {"language": "es", "words": ["push"]}});
    assert!(matches!(order(&sent), Some(Order::Listen { words, .. }) if words == ["push"]));
    assert!(matches!(order(&json!({"stop": true})), Some(Order::Stop)));
    assert!(order(&json!({"else": 1})).is_none());
}
