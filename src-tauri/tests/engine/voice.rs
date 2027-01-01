use super::*;
use lacrax_lib::voice::{Heard, News, Voice, VoiceStage};
use std::sync::{
    Arc, Mutex,
    mpsc::{Sender, channel},
};

struct Room {
    voice: Arc<Voice>,
    news: Arc<Mutex<Vec<News>>>,
    folder: TempFolder,
}

/// With its files there, or without them, and somebody false who hears.
fn room(is_ready: bool) -> Room {
    let folder =
        TempFolder(std::env::temp_dir().join(format!("lacrax-voice-{}", uuid::Uuid::new_v4())));
    fs::create_dir_all(folder.join("engine")).unwrap();
    if is_ready {
        fs::write(folder.join("model.gguf"), "").unwrap();
    }
    let news = Arc::new(Mutex::new(Vec::new()));
    let told = news.clone();
    let voice = Voice::new(
        env!("CARGO_BIN_EXE_fake-claude").into(),
        &folder,
        Some(folder.to_path_buf()),
        move |n| told.lock().unwrap().push(n),
    );
    Room { voice, news, folder }
}

/// One where it is on its way until the test says that it came, or that it could not.
fn far_room() -> (Room, Sender<bool>) {
    let folder =
        TempFolder(std::env::temp_dir().join(format!("lacrax-voice-{}", uuid::Uuid::new_v4())));
    fs::create_dir_all(&*folder).unwrap();
    let news = Arc::new(Mutex::new(Vec::new()));
    let told = news.clone();
    let (comes, came) = channel();
    let (came, place) = (Mutex::new(came), folder.to_path_buf());
    let bring = move |_: &dyn Fn() -> bool| {
        if !came.lock().unwrap().recv().unwrap_or(false) {
            return Err(Reason::VoiceNotBrought.into());
        }
        fs::create_dir_all(place.join("engine")).unwrap();
        fs::write(place.join("speed"), "0.01").unwrap();
        fs::write(place.join("model.gguf"), "").unwrap();
        Ok(())
    };
    let program = env!("CARGO_BIN_EXE_fake-claude").into();
    let tell = move |n| told.lock().unwrap().push(n);
    let voice = Voice::brought_by(program, &folder, Some(Box::new(bring)), tell);
    (Room { voice, news, folder }, comes)
}

impl Room {
    fn say(&self, text: &str) {
        self.voice.hear(text.as_bytes());
    }
    fn heard(&self) -> Vec<Heard> {
        let all = self.news.lock().unwrap();
        all.iter()
            .filter_map(|n| if let News::Heard(h) = n { Some(h.clone()) } else { None })
            .collect()
    }
    /// Until it has written this much.
    fn until(&self, text: &str) {
        for _ in 0..200 {
            if self.heard().last().is_some_and(|h| h.sure.clone() + &h.unsure == text) {
                return;
            }
            sleep(Duration::from_millis(50));
        }
        panic!("it never wrote {text:?}, but {:?}", self.heard());
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        self.voice.leave();
    }
}

#[test]
fn what_is_said_is_told_as_it_comes_and_whole_at_the_end() {
    let r = room(true);
    assert_eq!(r.voice.info().stage, VoiceStage::Ready);
    r.voice.prepare().unwrap();
    r.voice.listen("es", &["tienda".into()]).unwrap();
    r.say("haz commit ");
    r.say("y push");
    r.until("haz commit y push");
    let last = r.heard().pop().unwrap();
    assert_eq!((last.sure.as_str(), last.unsure.as_str()), ("haz commit y ", "push"));
    // It knows how the names of the person are written, and its language.
    assert_eq!(r.voice.stop().unwrap(), "haz commit y push [es, tienda]");

    // The same one hears the next, from nothing.
    r.voice.listen("en", &[]).unwrap();
    r.say("hello");
    assert_eq!(r.voice.stop().unwrap(), "hello [en, Lacrax]");
    assert!(!r.folder.join("plain").exists());
}

#[test]
fn if_it_falls_another_goes_on_with_all_that_was_said() {
    let r = room(true);
    r.voice.listen("es", &[]).unwrap();
    r.say("esto ");
    r.until("esto ");
    r.say("falls ");
    r.say("y sigue");
    r.until("esto falls y sigue");
    assert_eq!(r.voice.stop().unwrap(), "esto falls y sigue [es, Lacrax]");
    // From then on it does without the graphics card, also the next time that Lacrax opens.
    assert!(r.folder.join("plain").exists());
    assert_eq!(r.voice.info().error, None);
}

#[test]
fn if_it_also_falls_without_the_card_the_person_is_told() {
    let r = room(true);
    r.voice.listen("es", &[]).unwrap();
    r.say("breaks");
    let why = r.voice.stop().unwrap_err();
    assert_eq!(why.reason, Reason::VoiceFailed);
    let told =
        || r.news.lock().unwrap().iter().any(|n| matches!(n, News::Info(i) if i.error.is_some()));
    assert!((0..100).any(|_| told() || {
        sleep(Duration::from_millis(20));
        false
    }));
    // Trying again begins from nothing.
    r.voice.listen("es", &[]).unwrap();
    r.say("ya");
    assert_eq!(r.voice.stop().unwrap(), "ya [es, Lacrax]");
}

#[test]
fn one_that_is_left_is_not_told_any_more() {
    let r = room(true);
    r.voice.listen("es", &[]).unwrap();
    r.say("no era");
    r.until("no era");
    // Still on their way when the person begins again.
    (0..200).for_each(|_| r.say(" esto"));
    r.voice.forget();
    r.say(" ni esto");
    r.voice.listen("es", &[]).unwrap();
    let many = r.heard().len();
    r.say("sí");
    r.until("sí");
    assert_eq!(r.heard().len(), many + 1);
    r.voice.forget();
    assert!(r.voice.stop().is_err(), "nobody is speaking");
}

#[test]
fn without_its_files_it_says_so_and_brings_nothing_of_its_own() {
    let r = room(false);
    assert_eq!(r.voice.info().stage, VoiceStage::None);
    r.voice.get_ready();
    assert_eq!(r.voice.info().stage, VoiceStage::None);
    assert_eq!(r.voice.listen("es", &[]).unwrap_err().reason, Reason::VoiceNotBrought);
    assert_eq!(r.voice.prepare().unwrap_err().reason, Reason::VoiceNotBrought);
}

#[test]
fn what_is_said_before_the_voice_is_here_is_written_when_it_comes() {
    let (r, comes) = far_room();
    r.voice.listen("es", &[]).unwrap();
    assert_eq!(r.voice.info().stage, VoiceStage::Coming);
    r.say("haz commit ");
    // Going where they write, with it still on its way, opens nothing.
    assert!(r.voice.prepare().is_err());
    comes.send(true).unwrap();
    r.until("haz commit ");
    r.say("y push");
    assert_eq!(r.voice.stop().unwrap(), "haz commit y push [es, Lacrax]");
}

#[test]
fn whoever_stops_before_the_voice_is_here_still_gets_what_they_said() {
    let (r, comes) = far_room();
    r.voice.listen("es", &[]).unwrap();
    r.say("una cosa");
    std::thread::scope(|s| {
        let said = s.spawn(|| r.voice.stop());
        sleep(Duration::from_millis(700));
        assert!(!said.is_finished(), "it is still on its way");
        comes.send(true).unwrap();
        assert_eq!(said.join().unwrap().unwrap(), "una cosa [es, Lacrax]");
    });
    // One that the person left meanwhile is of nobody.
    r.voice.listen("es", &[]).unwrap();
    r.say("otra");
    assert_eq!(r.voice.stop().unwrap(), "otra [es, Lacrax]");
}

#[test]
fn if_the_voice_cannot_come_whoever_was_speaking_is_told_why() {
    let (r, comes) = far_room();
    r.voice.listen("es", &[]).unwrap();
    r.say("una cosa");
    comes.send(false).unwrap();
    assert_eq!(r.voice.stop().unwrap_err().reason, Reason::VoiceNotBrought);
    // Speaking again asks for it again.
    r.voice.listen("es", &[]).unwrap();
    r.say("ahora");
    comes.send(true).unwrap();
    assert_eq!(r.voice.stop().unwrap(), "ahora [es, Lacrax]");
}

#[test]
fn before_lacrax_closes_the_one_that_hears_is_gone() {
    let r = room(true);
    r.voice.listen("es", &[]).unwrap();
    r.say("hola");
    r.until("hola");
    // An installer cannot write over the program while it is open.
    r.voice.leave();
    assert!(r.folder.join("left").exists());
}

#[test]
fn one_begun_while_another_is_read_again_goes_on() {
    let r = room(true);
    r.voice.listen("es", &[]).unwrap();
    r.say("slow");
    r.until("slow");
    std::thread::scope(|s| {
        let first = s.spawn(|| r.voice.stop());
        sleep(Duration::from_millis(200));
        r.voice.listen("es", &[]).unwrap();
        r.say("sí");
        let _ = first.join().unwrap();
    });
    r.say(" sigo");
    assert_eq!(r.voice.stop().unwrap(), "sí sigo [es, Lacrax]");
}

#[test]
fn if_the_card_falls_with_nobody_speaking_it_is_ready_without_it() {
    let r = room(true);
    fs::write(r.folder.join("bad-card"), "").unwrap();
    r.voice.get_ready();
    let is_open = || r.folder.join("opened-plain").exists();
    assert!((0..100).any(|_| is_open() || {
        sleep(Duration::from_millis(50));
        false
    }));
}
